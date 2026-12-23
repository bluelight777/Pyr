//! Link previews: a page linked in chat shows as a card under its message, from the page's own
//! OpenGraph and Twitter tags (title, a few lines, picture, color). YouTube, GIFs and invites have
//! cards of their own (Pyr's) and are left to them.
//!
//! The page is asked from this PC, only for messages on the screen or about to be, a few at a
//! time, each once. Anyone can post a link, so nothing on this PC or its network is ever asked (see
//! `Outside`), and what's read is capped. Settings > Appearance > Links turns it off.

use std::collections::HashMap;
use std::io::Read;
use std::net::IpAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use eframe::egui;
use parking_lot::Mutex;
use pyr_engine::files::{Keeper, Kept};
use ureq::ResponseExt;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};
use url::Url;

const PER_MESSAGE: usize = 3;
const AT_ONCE: usize = 4;
const KEEP: usize = 300;
/// How much of a page is read (some put their tags far down), and the biggest picture taken.
const MAX_PAGE: u64 = 1 << 20;
const MAX_PICTURE: u64 = 8 << 20;
/// How long after a site couldn't be reached it's asked again.
const AGAIN: Duration = Duration::from_secs(120);
/// Says who's asking. The end of it is for sites (X is one) that only give their tags to the
/// preview fetchers they know.
const AGENT: &str = concat!("Mozilla/5.0 (compatible; Pyr/", env!("CARGO_PKG_VERSION"), "; link preview; like Discordbot/2.0)");

/// The links in a message to show a card for, each once: what chat shows as a link (not in `code`,
/// not <like this>, which is how people say "no preview") and nothing else has a card for.
pub fn links_in(text: &str) -> Vec<String> {
    use crate::markdown::Block;
    let mut out: Vec<String> = Vec::new();
    if !text.contains("http") {
        return out;
    }
    for block in crate::markdown::blocks(text) {
        let (Block::Text(t) | Block::Quote(t)) = block else { continue };
        let mut code = false;
        // (Where a word starts, and whether a `code` is open there.)
        for word in t.split_whitespace() {
            let ticks = word.matches('`').count();
            let w = word.trim_start_matches('(').trim_end_matches(['.', ',', ')', '!', '?', ':', ';']);
            if !code && ticks == 0 && wants_card(w) && !out.iter().any(|o| o == w) {
                out.push(w.to_string());
                if out.len() == PER_MESSAGE {
                    return out;
                }
            }
            code ^= ticks % 2 == 1;
        }
    }
    out
}

fn wants_card(w: &str) -> bool {
    if !(w.starts_with("https://") || w.starts_with("http://")) || w.len() > 2000 {
        return false;
    }
    let Ok(u) = Url::parse(w) else { return false };
    let host = u.host_str().unwrap_or("");
    let pyrs = host == "pyr.gg" || host.ends_with(".pyr.gg");
    u.username().is_empty()
        && host.contains('.')
        && !pyrs
        && crate::youtube::video_id(w).is_none()
        && crate::giphy::gif_links(w).is_empty()
        && crate::invites::links_in(w).is_empty()
        && crate::play_invites::links_in(w).is_empty()
}

/// Whether `ip` is somewhere out on the internet: not this PC, not the network it's on.
fn outside(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let [a, b, c, _] = v.octets();
            !(v.is_private()
                || v.is_loopback()
                || v.is_link_local()
                || v.is_documentation()
                || a == 0
                || a >= 224
                || (a == 100 && (64..128).contains(&b))
                || (a == 192 && b == 0 && c == 0)
                || (a == 198 && (b == 18 || b == 19)))
        }
        IpAddr::V6(v) => {
            let s = v.segments();
            match v.to_ipv4_mapped() {
                Some(v4) => outside(IpAddr::V4(v4)),
                // (Global addresses are 2000::/3; 2002 and 2001:0 wrap an IPv4 one.)
                None => s[0] & 0xe000 == 0x2000 && s[0] != 0x2002 && !(s[0] == 0x2001 && (s[1] == 0 || s[1] == 0xdb8)),
            }
        }
    }
}

/// Looks names up as usual, and answers only with addresses out on the internet. It's asked for
/// every hop, so a page can't send Pyr on to the router either.
#[derive(Debug)]
struct Outside(DefaultResolver);

impl Resolver for Outside {
    fn resolve(&self, uri: &ureq::http::Uri, config: &ureq::config::Config, timeout: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let found = self.0.resolve(uri, config, timeout)?;
        let mut ok = self.empty();
        for a in found.iter().filter(|a| outside(a.ip())) {
            ok.push(*a);
        }
        if ok.is_empty() { Err(ureq::Error::HostNotFound) } else { Ok(ok) }
    }
}

fn agent() -> ureq::Agent {
    // (No proxy: it would do the looking up, past `Outside`.)
    let cfg = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .http_status_as_error(false)
        .max_redirects(6)
        .proxy(None)
        .user_agent(AGENT)
        .build();
    ureq::Agent::with_parts(cfg, DefaultConnector::default(), Outside(DefaultResolver::default()))
}

/// What a page says about itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub site: String,
    pub title: String,
    pub about: String,
    /// Its picture's address.
    picture: Option<String>,
    /// It asks for the picture big, under the words (else it's a small one beside them).
    big: bool,
    pub video: bool,
    pub color: Option<[u8; 3]>,
}

/// `&amp;` and the like, as the characters they stand for.
fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let known = rest[1..].find(';').filter(|n| *n <= 10).and_then(|n| {
            let name = &rest[1..1 + n];
            let c = if let Some(num) = name.strip_prefix('#') {
                let code = match num.strip_prefix(['x', 'X']) {
                    Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                    None => num.parse().ok()?,
                };
                char::from_u32(code)?
            } else {
                match name {
                    "amp" => '&',
                    "lt" => '<',
                    "gt" => '>',
                    "quot" => '"',
                    "apos" => '\'',
                    "nbsp" => ' ',
                    "ndash" => '–',
                    "mdash" => '—',
                    "hellip" => '…',
                    "lsquo" => '‘',
                    "rsquo" => '’',
                    "ldquo" => '“',
                    "rdquo" => '”',
                    "middot" => '·',
                    "bull" => '•',
                    "copy" => '©',
                    "reg" => '®',
                    "trade" => '™',
                    _ => return None,
                }
            };
            Some((c, n + 2))
        });
        match known {
            Some((c, n)) => {
                out.push(c);
                rest = &rest[n..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Text from a page as it may be shown: on one line, no control characters or ones that turn the
/// writing around, `max` characters at most.
fn clean(s: &str, max: usize) -> String {
    let t: String = unescape(s)
        .chars()
        .filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}') || *c == '\u{200d}')
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() <= max { t } else { t.chars().take(max - 1).collect::<String>().trim_end().to_string() + "…" }
}

/// A tag's attributes, from just after its name, and where the tag ends.
fn attributes(s: &str) -> (Vec<(String, &str)>, usize) {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() && b[i] != b'>' {
        if b[i].is_ascii_whitespace() || b[i] == b'/' || b[i] == b'=' {
            i += 1;
            continue;
        }
        let from = i;
        while i < b.len() && !b[i].is_ascii_whitespace() && !matches!(b[i], b'=' | b'>' | b'/') {
            i += 1;
        }
        let name = s[from..i].to_ascii_lowercase();
        let mut j = i;
        while j < b.len() && b[j].is_ascii_whitespace() {
            j += 1;
        }
        if j >= b.len() || b[j] != b'=' {
            out.push((name, ""));
            continue;
        }
        j += 1;
        while j < b.len() && b[j].is_ascii_whitespace() {
            j += 1;
        }
        let quote = b.get(j).copied().filter(|q| matches!(q, b'"' | b'\''));
        let start = if quote.is_some() { j + 1 } else { j };
        let mut end = start;
        while end < b.len() && quote.map_or(!b[end].is_ascii_whitespace() && b[end] != b'>', |q| b[end] != q) {
            end += 1;
        }
        out.push((name, &s[start..end]));
        i = end + usize::from(quote.is_some());
    }
    (out, i.min(b.len()))
}

/// `#rgb`, `#rrggbb` or `rgb(r, g, b)`.
fn color(s: &str) -> Option<[u8; 3]> {
    let s = s.trim().to_ascii_lowercase();
    if let Some(h) = s.strip_prefix('#').filter(|h| h.is_ascii()) {
        let n = |i: usize, w: usize| u8::from_str_radix(&h[i * w..(i + 1) * w], 16).ok().map(|v| if w == 1 { v * 17 } else { v });
        return match h.len() {
            3 => Some([n(0, 1)?, n(1, 1)?, n(2, 1)?]),
            6 | 8 => Some([n(0, 2)?, n(1, 2)?, n(2, 2)?]),
            _ => None,
        };
    }
    let mut p = s.strip_prefix("rgb(")?.strip_suffix(')')?.split(',').map(|v| v.trim().parse::<u8>().ok());
    Some([p.next()??, p.next()??, p.next()??])
}

/// Reads a page's tags. `None`: it doesn't say enough about itself for a card.
pub fn read(html: &str, at: &Url) -> Option<Page> {
    let mut tags: HashMap<String, &str> = HashMap::new();
    let mut title = "";
    let mut i = 0;
    while let Some(n) = html[i..].find('<') {
        i += n + 1;
        let rest = &html[i..];
        let starts = |t: &str| rest.get(..t.len()).is_some_and(|h| h.eq_ignore_ascii_case(t));
        if starts("!--") {
            i += rest.find("-->").unwrap_or(rest.len());
        } else if starts("script") || starts("style") {
            // (Their insides aren't tags, whatever they look like.)
            let end = if starts("style") { "</style" } else { "</script" };
            let low = rest.as_bytes().windows(end.len()).position(|w| w.eq_ignore_ascii_case(end.as_bytes()));
            i += low.unwrap_or(rest.len());
        } else if starts("title") && title.is_empty() {
            let from = rest.find('>').map_or(rest.len(), |n| n + 1);
            let len = rest[from..].find('<').unwrap_or(rest.len() - from);
            title = &rest[from..from + len];
            i += from + len;
        } else if starts("meta") && rest.as_bytes().get(4).is_some_and(|b| b.is_ascii_whitespace() || *b == b'/') {
            let (attrs, end) = attributes(&rest[4..]);
            i += 4 + end;
            let get = |k: &str| attrs.iter().find(|(n, _)| n == k).map(|(_, v)| *v);
            let Some(v) = get("content").filter(|v| !v.trim().is_empty()) else { continue };
            // (Some sites write og: tags with name=, and twitter: ones with property=. The first
            // of each counts.)
            for k in [get("property"), get("name")].into_iter().flatten() {
                tags.entry(k.trim().to_ascii_lowercase()).or_insert(v);
            }
        }
    }
    let first = |keys: &[&str]| keys.iter().find_map(|k| tags.get(*k).copied());
    let tagged = first(&["og:title", "twitter:title", "og:description", "twitter:description", "og:image", "twitter:image", "description"]).is_some();
    let title = clean(first(&["og:title", "twitter:title"]).unwrap_or(title), 200);
    if !tagged || title.is_empty() {
        return None;
    }
    let host = at.host_str().unwrap_or("").trim_start_matches("www.").to_string();
    let site = first(&["og:site_name", "application-name"]).map(|s| clean(s, 60)).filter(|s| !s.is_empty()).unwrap_or(host);
    let about = clean(first(&["og:description", "twitter:description", "description"]).unwrap_or(""), 400);
    let picture = first(&["og:image:secure_url", "og:image", "og:image:url", "twitter:image", "twitter:image:src"])
        .and_then(|p| at.join(unescape(p.trim()).as_str()).ok())
        .filter(|u| matches!(u.scheme(), "http" | "https"))
        .map(String::from);
    Some(Page {
        site: if site == "X (formerly Twitter)" { "X".into() } else { site },
        about: if about == title { String::new() } else { about },
        title,
        picture,
        big: first(&["twitter:card"]).is_some_and(|c| matches!(c.trim(), "summary_large_image" | "player")),
        video: first(&["og:video", "og:video:url", "og:video:secure_url", "twitter:player"]).is_some() || first(&["og:type"]).is_some_and(|t| t.starts_with("video")),
        color: first(&["theme-color"]).and_then(color),
    })
}

/// A picture that came, and its size.
#[derive(Clone)]
pub struct Picture {
    file: Kept,
    size: egui::Vec2,
}

#[derive(Clone)]
pub enum Preview {
    Loading,
    Card(Arc<Page>, Option<Picture>),
    /// The link is to a picture itself.
    Picture(Picture),
    /// Nothing to show for it. True: it couldn't be reached, so it's asked again in a while.
    Nothing(bool),
}

#[derive(Clone, Default)]
pub struct Previews {
    map: Arc<Mutex<HashMap<String, (Preview, Instant)>>>,
    running: Arc<AtomicUsize>,
}

/// One less running when it's done, however it ends.
struct Running(Arc<AtomicUsize>);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

impl Previews {
    /// The preview of `url` as far as it's got, asked for the first time it's wanted (unless it's
    /// `far` from the screen).
    fn get(&self, url: &str, far: bool, keeper: impl FnOnce() -> Keeper, ctx: &egui::Context) -> Preview {
        let mut m = self.map.lock();
        if let Some((p, at)) = m.get(url) {
            if far || !matches!(p, Preview::Nothing(true)) || at.elapsed() < AGAIN {
                return p.clone();
            }
        }
        if far || self.running.load(Ordering::Relaxed) >= AT_ONCE {
            return Preview::Loading;
        }
        if m.len() >= KEEP {
            if let Some(old) = m.iter().filter(|(_, (p, _))| !matches!(p, Preview::Loading)).min_by_key(|(_, (_, at))| *at).map(|(k, _)| k.clone()) {
                m.remove(&old);
            }
        }
        m.insert(url.to_string(), (Preview::Loading, Instant::now()));
        drop(m);
        self.running.fetch_add(1, Ordering::Relaxed);
        let running = Running(self.running.clone());
        let (map, url, keeper, ctx) = (self.map.clone(), url.to_string(), keeper(), ctx.clone());
        let _ = std::thread::Builder::new().name("pyr-links".into()).spawn(move || {
            let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| fetch(&url, &keeper))).unwrap_or(Preview::Nothing(false));
            map.lock().insert(url, (got, Instant::now()));
            drop(running);
            ctx.request_repaint();
        });
        Preview::Loading
    }
}

/// At most `max` bytes of an answer (a page is cut there; `whole`: a longer one is no good).
fn body(r: &mut ureq::http::Response<ureq::Body>, max: u64, whole: bool) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let done = r.body_mut().as_reader().take(max + 1).read_to_end(&mut out);
    let long = out.len() as u64 > max;
    if whole && (done.is_err() || long) {
        return None;
    }
    out.truncate(max as usize);
    (!out.is_empty()).then_some(out)
}

fn picture(bytes: Vec<u8>, keeper: &Keeper) -> Option<Picture> {
    let (w, h) = crate::images::dimensions(&bytes)?;
    // (Smaller than this it's a dot that counts visits.)
    (w >= 16 && h >= 16).then(|| Picture { file: keeper.keep(Arc::new(bytes)), size: egui::vec2(w as f32, h as f32) })
}

fn fetch(url: &str, keeper: &Keeper) -> Preview {
    let agent = agent();
    let mut r = match agent.get(url).header("Accept", "text/html,application/xhtml+xml,image/*;q=0.8,*/*;q=0.5").header("Accept-Language", "en-US,en;q=0.8").call() {
        Ok(r) => r,
        Err(e) => {
            tracing::debug!("link preview: {e}");
            return Preview::Nothing(true);
        }
    };
    let status = r.status().as_u16();
    if status != 200 {
        return Preview::Nothing(status == 429 || status >= 500);
    }
    let kind = r.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
    if kind.starts_with("image/") {
        return body(&mut r, MAX_PICTURE, true).and_then(|b| picture(b, keeper)).map_or(Preview::Nothing(false), Preview::Picture);
    }
    if !kind.contains("html") {
        return Preview::Nothing(false);
    }
    // (Where it ended up: its picture's address may be written from there.)
    let at = Url::parse(&r.get_uri().to_string()).or_else(|_| Url::parse(url));
    let (Some(bytes), Ok(at)) = (body(&mut r, MAX_PAGE, false), at) else { return Preview::Nothing(true) };
    let latin = kind.contains("iso-8859-1") || kind.contains("windows-1252");
    let html = if latin { bytes.iter().map(|b| *b as char).collect() } else { String::from_utf8_lossy(&bytes).into_owned() };
    let Some(page) = read(&html, &at) else { return Preview::Nothing(false) };
    let pic = page.picture.as_ref().and_then(|p| {
        let mut r = agent.get(p).header("Accept", "image/webp,image/png,image/jpeg,image/gif;q=0.9").call().ok().filter(|r| r.status().as_u16() == 200)?;
        picture(body(&mut r, MAX_PICTURE, true)?, keeper)
    });
    Preview::Card(Arc::new(page), pic)
}

const CARD_W: f32 = 432.0;
const PAD: f32 = 12.0;
const THUMB: f32 = 76.0;

/// `size` made to fit in `w` by `h`, never bigger than it is.
fn fit(size: egui::Vec2, w: f32, h: f32) -> egui::Vec2 {
    size * (w / size.x).min(h / size.y).min(1.0)
}

impl crate::app::PyrApp {
    /// The cards of the links in a message, under it.
    pub(crate) fn link_cards(&mut self, ui: &mut egui::Ui, text: &str, msg: i64) {
        if !self.ui.link_previews {
            return;
        }
        for (i, url) in links_in(text).into_iter().enumerate() {
            let near = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(CARD_W, 320.0));
            let far = self.ui.load_rect.is_some_and(|r| !r.intersects(near));
            let previews = self.ui.links.clone();
            match previews.get(&url, far, || self.engine.keeper(), ui.ctx()) {
                // (Nothing until all of it's there: the chat moves once, not three times.)
                Preview::Loading | Preview::Nothing(_) => {}
                Preview::Card(page, pic) => self.link_card(ui, &url, &page, pic.as_ref(), (msg, i)),
                Preview::Picture(pic) => {
                    let size = fit(pic.size, ui.available_width().min(CARD_W), 300.0);
                    let (r, resp) = ui.allocate_exact_size(size, egui::Sense::click());
                    self.link_picture(ui, &url, &pic, r);
                    open_on_click(ui, resp, &url);
                    ui.add_space(4.0);
                }
            }
        }
    }

    fn link_picture(&mut self, ui: &egui::Ui, url: &str, pic: &Picture, r: egui::Rect) {
        use crate::theme;
        if !ui.is_rect_visible(r) {
            return;
        }
        let side = crate::images::side_for(pic.size.x.max(pic.size.y) * (r.width() / pic.size.x).max(r.height() / pic.size.y), ui.ctx().pixels_per_point());
        match self.images.get_still(ui.ctx(), &format!("link:{url}"), Some(pic.file.clone()), side).frame(0.0) {
            Some((t, _)) => {
                // Filling its place, cut to its shape from the middle.
                let (have, want) = (pic.size.x / pic.size.y, r.width() / r.height());
                let part = if have > want { egui::vec2(want / have, 1.0) } else { egui::vec2(1.0, have / want) };
                let uv = egui::Rect::from_center_size(egui::pos2(0.5, 0.5), part);
                ui.painter().add(egui::epaint::RectShape::filled(r, theme::r(6), egui::Color32::WHITE).with_texture(t, uv));
            }
            None => {
                ui.painter().rect_filled(r, theme::r(6), theme::ELEV2());
            }
        }
    }

    fn link_card(&mut self, ui: &mut egui::Ui, url: &str, page: &Page, pic: Option<&Picture>, id: (i64, usize)) {
        use crate::theme;
        use egui::{Color32, Rect, Sense, Stroke, pos2, vec2};
        let w = ui.available_width().min(CARD_W);
        let inner = w - 4.0 - PAD * 2.0;
        // Big under the words if the page asks for it (or doesn't say, and it's wide); else small,
        // beside them.
        let big = pic.filter(|p| p.size.x >= 300.0 && p.size.x > p.size.y * 0.8 && (page.big || p.size.x > p.size.y * 1.4));
        let thumb = pic.filter(|_| big.is_none());
        let words = if thumb.is_some() { inner - THUMB - PAD } else { inner };
        let lay = |text: &str, font: egui::FontId, c: Color32, rows: usize| {
            let mut job = egui::text::LayoutJob::simple(text.to_string(), font, c, words);
            job.wrap.max_rows = rows;
            job.wrap.overflow_character = Some('…');
            ui.painter().layout_job(job)
        };
        let site = lay(&page.site, theme::font(12.0), theme::MUTED(), 1);
        let title = lay(&page.title, theme::bold_font(15.0), theme::LINK(), 2);
        let about = (!page.about.is_empty()).then(|| lay(&page.about, theme::font(13.5), theme::BODY(), if big.is_some() { 3 } else { 4 }));
        let mut text_h = site.size().y + 4.0 + title.size().y;
        text_h += about.as_ref().map_or(0.0, |g| 5.0 + g.size().y);
        let shown = big.map(|p| {
            let full = vec2(inner, (inner * p.size.y / p.size.x).min(280.0));
            if p.size.x < inner { fit(p.size, inner, 280.0) } else { full }
        });
        let body_h = if thumb.is_some() { text_h.max(THUMB) } else { text_h };
        let h = PAD + body_h + shown.map_or(0.0, |s| 10.0 + s.y) + PAD;
        let (card, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        ui.add_space(4.0);
        if !ui.is_rect_visible(card) {
            return;
        }
        // The page's own color down the edge, if it stands out from the card at all.
        let edge = page
            .color
            .map(|[r, g, b]| Color32::from_rgb(r, g, b))
            .filter(|c| [(c.r(), theme::ELEV().r()), (c.g(), theme::ELEV().g()), (c.b(), theme::ELEV().b())].iter().map(|(a, b)| a.abs_diff(*b) as u32).sum::<u32>() > 90)
            .unwrap_or_else(theme::EMBER);
        let p = ui.painter_at(card.expand(1.0));
        let round = theme::r(8);
        // (The edge is the card's own shape in its color, of which only 4 shows.)
        p.rect_filled(card, round, theme::ELEV());
        p.with_clip_rect(Rect::from_min_max(card.min, pos2(card.left() + 4.0, card.bottom())).intersect(p.clip_rect())).rect_filled(card, round, edge);
        let x = card.left() + 4.0 + PAD;
        let mut y = card.top() + PAD;
        p.galley(pos2(x, y), site.clone(), theme::MUTED());
        y += site.size().y + 4.0;
        let tr = Rect::from_min_size(pos2(x, y), title.size());
        let resp = ui.interact(tr, ui.id().with(("link-title", id)), Sense::click());
        if resp.hovered() {
            for row in &title.rows {
                let r = row.rect().translate(tr.min.to_vec2());
                p.line_segment([r.left_bottom() - vec2(0.0, 1.5), r.right_bottom() - vec2(0.0, 1.5)], Stroke::new(1.0f32, theme::LINK()));
            }
        }
        open_on_click(ui, resp, url);
        p.galley(tr.min, title, theme::LINK());
        y = tr.bottom();
        if let Some(g) = about {
            p.galley(pos2(x, y + 5.0), g, theme::BODY());
        }
        let spot = match (shown, thumb) {
            (Some(s), _) => Rect::from_min_size(pos2(x, card.top() + PAD + body_h + 10.0), s),
            (None, Some(_)) => Rect::from_min_size(pos2(card.right() - PAD - THUMB, card.top() + PAD), vec2(THUMB, THUMB)),
            _ => return,
        };
        let Some(pic) = pic else { return };
        self.link_picture(ui, url, pic, spot);
        let resp = ui.interact(spot, ui.id().with(("link-picture", id)), Sense::click());
        if page.video {
            let k = if shown.is_some() { 1.0 } else { 0.55 };
            let c = spot.center();
            p.circle_filled(c, 26.0 * k, if resp.hovered() { theme::EMBER() } else { Color32::from_black_alpha(170) });
            let s = 10.0 * k;
            let ink = if resp.hovered() { theme::on_ember() } else { Color32::WHITE };
            p.add(egui::Shape::convex_polygon(vec![c + vec2(-s * 0.6, -s), c + vec2(s * 1.1, 0.0), c + vec2(-s * 0.6, s)], ink, Stroke::NONE));
        }
        open_on_click(ui, resp, url);
    }
}

fn open_on_click(ui: &egui::Ui, resp: egui::Response, url: &str) {
    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(url).clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(html: &str) -> Option<Page> {
        read(html, &Url::parse("https://www.example.com/a/b").unwrap())
    }

    #[test]
    fn links_that_get_a_card() {
        assert_eq!(links_in("see https://x.com/a/status/1, (https://example.com/p?q=1). and https://x.com/a/status/1"), ["https://x.com/a/status/1", "https://example.com/p?q=1"]);
        assert_eq!(links_in("https://a.com https://b.com https://c.com https://d.com").len(), 3);
        for no in [
            "<https://example.com>",
            "`https://example.com`",
            "`a https://example.com b`",
            "```\nhttps://example.com\n```",
            "https://youtu.be/dkvFcYBznPI",
            "https://media.giphy.com/media/abc/giphy.gif",
            "https://pyr.gg/qrslmnov",
            "http://localhost:3000/",
            "https://user@example.com/",
            "example.com",
            "ftp://example.com",
        ] {
            assert!(links_in(no).is_empty(), "{no}");
        }
    }

    #[test]
    fn reads_tags_however_they_are_written() {
        let p = page(
            r##"<!doctype html><!-- <meta property="og:title" content="no"> --><script>var a='<meta property="og:title" content="no">'</script>
            <TITLE>Fallback</TITLE><meta content='Tom &amp; Jerry&#39;s &#x2013; "best"' property=og:title />
            <meta name="og:description" content="Line one
            line two &hellip; a > b"><meta property="og:image" content="/pic.png?a=1&amp;b=2"><meta property="og:image" content="/second.png">
            <meta name="twitter:card" content="summary_large_image"><meta name=theme-color content=#1e2327><meta property="og:site_name" content="">"##,
        )
        .unwrap();
        assert_eq!(p.title, "Tom & Jerry's – \"best\"");
        assert_eq!(p.about, "Line one line two … a > b");
        assert_eq!(p.picture.as_deref(), Some("https://www.example.com/pic.png?a=1&b=2"));
        assert_eq!((p.site.as_str(), p.big, p.video, p.color), ("example.com", true, false, Some([0x1e, 0x23, 0x27])));
    }

    #[test]
    fn a_page_with_nothing_to_say_has_no_card() {
        assert!(page("<title>X</title>").is_none());
        assert!(page("").is_none());
        assert_eq!(page(r#"<title>T</title><meta name="description" content="D">"#).unwrap().title, "T");
        // Cut off anywhere, or full of odd characters, it's read as far as it goes.
        let html = "<title>é</title><meta property='og:title' content='日本語 &bogus; &#xffffffff; &'><meta content=\"";
        for (i, _) in html.char_indices() {
            let _ = page(&html[..i]);
        }
        assert_eq!(page(html).unwrap().title, "日本語 &bogus; &#xffffffff; &");
    }

    #[test]
    fn only_pictures_on_the_web() {
        for bad in ["javascript:alert(1)", "file:///C:/x.png", "data:image/png;base64,AAAA"] {
            assert_eq!(page(&format!("<meta property='og:title' content='T'><meta property='og:image' content='{bad}'>")).unwrap().picture, None);
        }
    }

    #[test]
    fn nothing_on_this_network_is_asked() {
        for ip in ["127.0.0.1", "10.1.2.3", "192.168.1.1", "172.16.0.1", "169.254.169.254", "100.100.1.1", "0.0.0.0", "224.0.0.1", "::1", "fe80::1", "fd00::1", "::ffff:192.168.1.1", "2002:c0a8:0101::1"] {
            assert!(!outside(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["1.1.1.1", "140.82.112.3", "2606:4700::1111"] {
            assert!(outside(ip.parse().unwrap()), "{ip}");
        }
        // Names, plain addresses and odd ways of writing them all go through it.
        for url in ["http://127.0.0.1:9/", "http://2130706433/", "http://[::1]:9/", "http://localhost:9/"] {
            let got = agent().get(url).call();
            // (Windows won't look an odd one up at all, 11001: no such host. No other error will do:
            // it'd mean something was tried.)
            let refused = match &got {
                Err(ureq::Error::HostNotFound) => true,
                Err(ureq::Error::Io(e)) => e.raw_os_error() == Some(11001),
                _ => false,
            };
            assert!(refused, "{url}: {got:?}");
        }
    }

    #[test]
    fn colors() {
        assert_eq!((color("#fff"), color("rgb(1, 2,3)"), color("red"), color("#ééé")), (Some([255; 3]), Some([1, 2, 3]), None, None));
    }
}
