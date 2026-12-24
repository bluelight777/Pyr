//! Link previews: a page linked in chat shows as a card under its message, from the page's own
//! OpenGraph and Twitter tags (title, a few lines, picture, color). YouTube, GIFs and invites have
//! cards of their own (Pyr's) and are left to them. (gorpnostic's, from his pull request.)
//!
//! The page is asked by the Pyr of whoever writes the link, as they write it (see `Maker`), and the card
//! goes inside their message (`pyr_proto::sealed::LinkCard`). Whoever reads it asks nothing of anyone:
//! anyone can post a link, and a site asked by its readers' PCs would learn all their addresses. For
//! the same reason nothing on this PC or its network is ever asked (see `Outside`), and what's read is
//! capped. Settings > Appearance > Links turns it off, both ways.

use std::collections::HashMap;
use std::io::Read;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;
use parking_lot::{Condvar, Mutex};
use pyr_engine::files::FileState;
use pyr_engine::sealed::{Cards, NewCard};
use pyr_engine::state::ServerView;
use pyr_proto::control::Message;
use pyr_proto::sealed::{LinkCard, MAX_CARD_LINK, MAX_LINK_CARDS, SealedFile, one_line};
use ureq::ResponseExt;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};
use url::Url;

/// How many pages are asked at once, and how many cards are kept for the same link written again.
const AT_ONCE: usize = 4;
const KEEP: usize = 24;
/// How long a message waits for its cards, counted from when it's sent.
const WAIT: Duration = Duration::from_millis(2500);
/// How much of a page is read (some put their tags far down), and the biggest picture taken.
const MAX_PAGE: u64 = 1 << 20;
const MAX_PICTURE: u64 = 8 << 20;
/// The most a card's picture weighs as it's sent, and its longer side: twice what it's shown at.
const PICTURE_WEIGHS: u64 = 200 << 10;
const WIDE_SIDE: u32 = 864;
const SMALL_SIDE: u32 = 228;
/// How long a card is good for, and how soon a site that couldn't be reached is asked again.
const GOOD_FOR: Duration = Duration::from_secs(600);
const AGAIN: Duration = Duration::from_secs(20);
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
                if out.len() == MAX_LINK_CARDS {
                    return out;
                }
            }
            code ^= ticks % 2 == 1;
        }
    }
    out
}

fn wants_card(w: &str) -> bool {
    if !(w.starts_with("https://") || w.starts_with("http://")) || w.len() > MAX_CARD_LINK {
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
/// every hop, so a page can't send Pyr on to the router either. (True: anywhere, for trying it with
/// pages on this PC.)
#[derive(Debug)]
struct Outside(DefaultResolver, bool);

impl Resolver for Outside {
    fn resolve(&self, uri: &ureq::http::Uri, config: &ureq::config::Config, timeout: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let found = self.0.resolve(uri, config, timeout)?;
        let mut ok = self.empty();
        for a in found.iter().filter(|a| outside(a.ip()) || self.1) {
            ok.push(*a);
        }
        if ok.is_empty() { Err(ureq::Error::HostNotFound) } else { Ok(ok) }
    }
}

fn agent(anywhere: bool) -> ureq::Agent {
    // (No proxy: it would do the looking up, past `Outside`.)
    let cfg = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        .http_status_as_error(false)
        .max_redirects(6)
        .proxy(None)
        .user_agent(AGENT)
        .build();
    ureq::Agent::with_parts(cfg, DefaultConnector::default(), Outside(DefaultResolver::default(), anywhere))
}

/// What a page says about itself.
#[derive(Clone, Debug, Default, PartialEq)]
struct Page {
    site: String,
    title: String,
    about: String,
    /// Its picture's address.
    picture: Option<String>,
    /// It asks for the picture big, under the words (else it's a small one beside them).
    big: bool,
    video: bool,
    color: Option<[u8; 3]>,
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

/// Text from a page, as a card has it.
fn clean(s: &str, max: usize) -> String {
    one_line(&unescape(s), max)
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
fn read(html: &str, at: &Url) -> Option<Page> {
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

/// The cards of the links I write. A page is asked as soon as its link's written, so its card is
/// mostly there by the time the message goes.
#[derive(Clone)]
pub struct Maker(Arc<Bench>);

struct Bench {
    made: Mutex<HashMap<String, Made>>,
    done: Condvar,
    ask: fn(&str) -> Asked,
}

enum Made {
    Asking,
    Done(Asked, Instant),
}

/// What came of asking for a page.
#[derive(Clone)]
enum Asked {
    Card(NewCard),
    /// It has nothing to show.
    Nothing,
    /// It couldn't be reached.
    Failed,
}

impl Default for Maker {
    fn default() -> Maker {
        Maker::asking(ask)
    }
}

impl Maker {
    fn asking(ask: fn(&str) -> Asked) -> Maker {
        Maker(Arc::new(Bench { made: Mutex::default(), done: Condvar::new(), ask }))
    }

    /// What's in the box now. A link in it is asked for once it's all there: pasted, or with a space
    /// after it.
    pub fn writing(&self, text: &str, pasted: bool) {
        let whole = if pasted { text } else { text.trim_end_matches(|c: char| !c.is_whitespace()) };
        for url in links_in(whole) {
            self.begin(url);
        }
    }

    /// The cards of a message that's going now, ready in `WAIT` at the most, but for links that `have`
    /// theirs. None: there are none to make.
    fn cards(&self, text: &str, have: &[LinkCard]) -> Option<Cards> {
        let mut urls = links_in(text);
        urls.retain(|u| !have.iter().any(|c| c.url == *u));
        if urls.is_empty() {
            return None;
        }
        for url in &urls {
            self.begin(url.clone());
        }
        let (bench, by) = (self.0.clone(), Instant::now() + WAIT);
        Some(Box::new(move || {
            let mut made = bench.made.lock();
            while urls.iter().any(|u| matches!(made.get(u), Some(Made::Asking))) {
                if bench.done.wait_until(&mut made, by).timed_out() {
                    tracing::info!("a message went without waiting any longer for its link's card");
                    break;
                }
            }
            urls.iter().filter_map(|u| if let Some(Made::Done(Asked::Card(c), _)) = made.get(u) { Some(c.clone()) } else { None }).collect()
        }))
    }

    fn begin(&self, url: String) {
        let mut made = self.0.made.lock();
        made.retain(|_, m| match m {
            Made::Asking => true,
            Made::Done(got, at) => at.elapsed() < if matches!(got, Asked::Failed) { AGAIN } else { GOOD_FOR },
        });
        if made.contains_key(&url) || made.values().filter(|m| matches!(m, Made::Asking)).count() >= AT_ONCE {
            return;
        }
        if made.len() >= KEEP {
            let old = made.iter().filter_map(|(k, m)| if let Made::Done(_, at) = m { Some((*at, k.clone())) } else { None }).min();
            if let Some((_, k)) = old {
                made.remove(&k);
            }
        }
        made.insert(url.clone(), Made::Asking);
        drop(made);
        let bench = self.0.clone();
        let here = url.clone();
        let asked = std::thread::Builder::new().name("pyr-links".into()).spawn(move || {
            let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (bench.ask)(&url))).unwrap_or(Asked::Nothing);
            bench.made.lock().insert(url, Made::Done(got, Instant::now()));
            bench.done.notify_all();
        });
        if asked.is_err() {
            self.0.made.lock().remove(&here);
        }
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

/// A picture for a card, made as small as it's shown, and whether it goes wide under the words: if the
/// page asks for it (or doesn't say, and the picture's wide); else it's small, beside them. `alone`: it's
/// the whole card.
fn picture(bytes: &[u8], big: bool, alone: bool) -> Option<(Arc<Vec<u8>>, bool)> {
    let (w, h) = crate::images::dimensions(bytes)?;
    // (Smaller than this it's a dot that counts visits.)
    if w < 16 || h < 16 {
        return None;
    }
    let (fw, fh) = (w as f32, h as f32);
    let wide = alone || fw >= 300.0 && fw > fh * 0.8 && (big || fw > fh * 1.4);
    let small = crate::images::small_still(bytes, if wide { WIDE_SIDE } else { SMALL_SIDE }, PICTURE_WEIGHS).ok()?;
    Some((Arc::new(small), wide))
}

/// Asks for a page (or a picture) and makes its card.
fn ask(url: &str) -> Asked {
    ask_by(&agent(std::env::var_os("PYR_DEV_LINKS").is_some()), url)
}

fn ask_by(agent: &ureq::Agent, url: &str) -> Asked {
    let mut r = match agent.get(url).header("Accept", "text/html,application/xhtml+xml,image/*;q=0.8,*/*;q=0.5").header("Accept-Language", "en-US,en;q=0.8").call() {
        Ok(r) => r,
        Err(e) => {
            tracing::debug!("link preview: {e}");
            return Asked::Failed;
        }
    };
    let status = r.status().as_u16();
    if status != 200 {
        return if status == 429 || status >= 500 { Asked::Failed } else { Asked::Nothing };
    }
    let kind = r.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
    if kind.starts_with("image/") {
        let Some((small, _)) = body(&mut r, MAX_PICTURE, true).and_then(|b| picture(&b, true, true)) else { return Asked::Nothing };
        return Asked::Card(NewCard { card: LinkCard { url: url.into(), wide: true, ..Default::default() }, picture: Some(small) });
    }
    if !kind.contains("html") {
        return Asked::Nothing;
    }
    // (Where it ended up: its picture's address may be written from there.)
    let at = Url::parse(&r.get_uri().to_string()).or_else(|_| Url::parse(url));
    let (Some(bytes), Ok(at)) = (body(&mut r, MAX_PAGE, false), at) else { return Asked::Failed };
    let latin = kind.contains("iso-8859-1") || kind.contains("windows-1252");
    let html = if latin { bytes.iter().map(|b| *b as char).collect() } else { String::from_utf8_lossy(&bytes).into_owned() };
    let Some(page) = read(&html, &at) else { return Asked::Nothing };
    let pic = page.picture.as_ref().and_then(|p| {
        let mut r = agent.get(p).header("Accept", "image/webp,image/png,image/jpeg,image/gif;q=0.9").call().ok().filter(|r| r.status().as_u16() == 200)?;
        picture(&body(&mut r, MAX_PICTURE, true)?, page.big, false)
    });
    let card = LinkCard {
        url: url.into(),
        site: page.site,
        title: page.title,
        about: page.about,
        color: page.color.map(|[r, g, b]| u32::from_be_bytes([0, r, g, b])),
        video: page.video,
        wide: pic.as_ref().is_some_and(|p| p.1),
        picture: None,
    };
    Asked::Card(NewCard { card, picture: pic.map(|p| p.0) })
}

const CARD_W: f32 = 432.0;
const PAD: f32 = 12.0;
const THUMB: f32 = 76.0;

/// `size` made to fit in `w` by `h`, never bigger than it is.
fn fit(size: egui::Vec2, w: f32, h: f32) -> egui::Vec2 {
    size * (w / size.x).min(h / size.y).min(1.0)
}

/// Where a link goes, as a card says it: whatever its page calls itself, this is where it is. Too long
/// for `w`, its beginning goes (its end is what says whose it is).
fn host_of(ui: &egui::Ui, url: &str, w: f32) -> String {
    let host = Url::parse(url).ok().and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string())).unwrap_or_default();
    let mut rest = host.as_str();
    loop {
        let shown = if rest.len() < host.len() { format!("…{rest}") } else { rest.to_string() };
        match rest.split_once('.').filter(|_| ui.painter().layout_no_wrap(shown.clone(), crate::theme::font(12.0), egui::Color32::WHITE).size().x > w) {
            Some((_, after)) => rest = after,
            None => return shown,
        }
    }
}

fn size_of(pic: &SealedFile) -> egui::Vec2 {
    egui::vec2(pic.width as f32, pic.height as f32)
}

impl crate::app::PyrApp {
    /// The cards to go with something I wrote (`have`: those that are in it already).
    pub(crate) fn cards_for(&self, text: &str, have: &[LinkCard]) -> Option<Cards> {
        self.ui.link_previews.then(|| self.ui.links.cards(text, have)).flatten()
    }

    /// The cards of a message's links, under it: those of links that are in it, as it shows them.
    pub(crate) fn link_cards(&mut self, ui: &mut egui::Ui, s: &ServerView, m: &Message) {
        if !self.ui.link_previews || m.links.is_empty() {
            return;
        }
        let there = links_in(&m.content);
        for (i, card) in m.links.iter().enumerate().filter(|(_, c)| there.contains(&c.url)) {
            match &card.picture {
                Some(pic) if card.title.is_empty() => {
                    let size = fit(size_of(pic), ui.available_width().min(CARD_W), 300.0);
                    let (r, resp) = ui.allocate_exact_size(size, egui::Sense::click());
                    self.link_picture(ui, s, pic, r);
                    open_on_click(ui, resp, &card.url);
                    ui.add_space(4.0);
                }
                _ => self.link_card(ui, s, card, (m.id, i)),
            }
        }
    }

    /// A card's picture, filling `r`: fetched from the server like any picture sent, once it's near the
    /// window's view.
    fn link_picture(&mut self, ui: &egui::Ui, s: &ServerView, pic: &SealedFile, r: egui::Rect) {
        use crate::theme;
        let near = self.ui.load_rect.is_none_or(|near| near.intersects(r)) || self.images.has(&pic.id);
        let size = size_of(pic);
        let frame = near
            .then(|| {
                let file = if let FileState::Ready(b) = self.engine.file(&s.key, &pic.id) { Some(b) } else { None };
                let side = crate::images::side_for(size.max_elem() * (r.width() / size.x).max(r.height() / size.y), ui.ctx().pixels_per_point());
                self.images.get_still(ui.ctx(), &pic.id, file, side).frame(0.0)
            })
            .flatten();
        if !ui.is_rect_visible(r) {
            return;
        }
        match frame {
            Some((t, _)) => {
                // Filling its place, cut to its shape from the middle.
                let (have, want) = (size.x / size.y, r.width() / r.height());
                let part = if have > want { egui::vec2(want / have, 1.0) } else { egui::vec2(1.0, have / want) };
                let uv = egui::Rect::from_center_size(egui::pos2(0.5, 0.5), part);
                ui.painter().add(egui::epaint::RectShape::filled(r, theme::r(6), egui::Color32::WHITE).with_texture(t, uv));
            }
            None => {
                ui.painter().rect_filled(r, theme::r(6), theme::ELEV2());
            }
        }
    }

    fn link_card(&mut self, ui: &mut egui::Ui, s: &ServerView, card: &LinkCard, id: (i64, usize)) {
        use crate::theme;
        use egui::{Color32, Rect, Sense, Stroke, pos2, vec2};
        let w = ui.available_width().min(CARD_W);
        let inner = w - 4.0 - PAD * 2.0;
        // Big under the words, or small beside them.
        let big = card.picture.as_ref().filter(|_| card.wide);
        let thumb = card.picture.as_ref().filter(|_| !card.wide);
        let words = if thumb.is_some() { inner - THUMB - PAD } else { inner };
        let lay = |text: &str, font: egui::FontId, c: Color32, rows: usize, w: f32| {
            let mut job = egui::text::LayoutJob::simple(text.to_string(), font, c, w);
            job.wrap.max_rows = rows;
            job.wrap.overflow_character = Some('…');
            ui.painter().layout_job(job)
        };
        // What it calls itself, then where it is.
        let host = host_of(ui, &card.url, words);
        let named = !card.site.is_empty() && !card.site.eq_ignore_ascii_case(&host);
        let place = lay(&if named { format!("  ·  {host}") } else { host }, theme::font(12.0), if named { theme::DIM() } else { theme::MUTED() }, 1, f32::INFINITY);
        let site = named.then(|| lay(&card.site, theme::font(12.0), theme::MUTED(), 1, words - place.size().x)).filter(|g| g.size().x > 20.0);
        let title = lay(&card.title, theme::bold_font(15.0), theme::LINK(), 2, words);
        let about = (!card.about.is_empty()).then(|| lay(&card.about, theme::font(13.5), theme::BODY(), if big.is_some() { 3 } else { 4 }, words));
        let mut text_h = place.size().y + 4.0 + title.size().y;
        text_h += about.as_ref().map_or(0.0, |g| 5.0 + g.size().y);
        let shown = big.map(|p| {
            let size = size_of(p);
            if size.x < inner { fit(size, inner, 280.0) } else { vec2(inner, (inner * size.y / size.x).min(280.0)) }
        });
        let body_h = if thumb.is_some() { text_h.max(THUMB) } else { text_h };
        let h = PAD + body_h + shown.map_or(0.0, |s| 10.0 + s.y) + PAD;
        let (at, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        ui.add_space(4.0);
        let near = self.ui.load_rect.is_some_and(|r| r.intersects(at));
        if !ui.is_rect_visible(at) && !near {
            return;
        }
        // The page's own color down the edge, if it stands out from the card at all.
        let elev = theme::ELEV();
        let edge = card
            .color
            .map(|c| Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8))
            .filter(|c| [(c.r(), elev.r()), (c.g(), elev.g()), (c.b(), elev.b())].iter().map(|(a, b)| a.abs_diff(*b) as u32).sum::<u32>() > 90)
            .unwrap_or_else(theme::EMBER);
        let p = ui.painter_at(at.expand(1.0));
        let round = theme::r(8);
        // (The edge is the card's own shape in its color, of which only 4 shows.)
        p.rect_filled(at, round, elev);
        p.with_clip_rect(Rect::from_min_max(at.min, pos2(at.left() + 4.0, at.bottom())).intersect(p.clip_rect())).rect_filled(at, round, edge);
        let x = at.left() + 4.0 + PAD;
        let mut y = at.top() + PAD;
        let after = site.as_ref().map_or(0.0, |g| g.size().x);
        let line = place.size().y;
        if let Some(g) = site {
            p.galley(pos2(x, y), g, theme::MUTED());
        }
        p.galley(pos2(x + after, y), place, theme::MUTED());
        y += line + 4.0;
        let tr = Rect::from_min_size(pos2(x, y), title.size());
        let resp = ui.interact(tr, ui.id().with(("link-title", id)), Sense::click());
        if resp.hovered() {
            for row in &title.rows {
                let r = row.rect().translate(tr.min.to_vec2());
                p.line_segment([r.left_bottom() - vec2(0.0, 1.5), r.right_bottom() - vec2(0.0, 1.5)], Stroke::new(1.0f32, theme::LINK()));
            }
        }
        open_on_click(ui, resp, &card.url);
        p.galley(tr.min, title, theme::LINK());
        y = tr.bottom();
        if let Some(g) = about {
            p.galley(pos2(x, y + 5.0), g, theme::BODY());
        }
        let Some(pic) = &card.picture else { return };
        let spot = match shown {
            Some(s) => Rect::from_min_size(pos2(x, at.top() + PAD + body_h + 10.0), s),
            None => Rect::from_min_size(pos2(at.right() - PAD - THUMB, at.top() + PAD), vec2(THUMB, THUMB)),
        };
        self.link_picture(ui, s, pic, spot);
        let resp = ui.interact(spot, ui.id().with(("link-picture", id)), Sense::click());
        if card.video {
            let k = if shown.is_some() { 1.0 } else { 0.55 };
            let c = spot.center();
            p.circle_filled(c, 26.0 * k, if resp.hovered() { theme::EMBER() } else { Color32::from_black_alpha(170) });
            let ink = if resp.hovered() { theme::on_ember() } else { Color32::WHITE };
            crate::icons::play(&p, Rect::from_center_size(c, egui::Vec2::splat(30.0 * k)), ink);
        }
        open_on_click(ui, resp, &card.url);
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
            let got = agent(false).get(url).call();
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

    /// What `cards` made, by title.
    fn titles(cards: Option<Cards>) -> Vec<String> {
        cards.map_or(Vec::new(), |make| make().into_iter().map(|c| c.card.title).collect())
    }

    /// A link's page is asked while the message is written, once it's all there, and each once. The
    /// message goes with the cards that are made, in its links' order, and waits only so long for one.
    #[test]
    fn a_message_goes_with_its_cards_and_never_waits_long() {
        static ASKED: Mutex<Vec<String>> = Mutex::new(Vec::new());
        fn ask(url: &str) -> Asked {
            let name = url.rsplit('/').next().unwrap().to_string();
            ASKED.lock().push(name.clone());
            match name.as_str() {
                "slow" => std::thread::sleep(Duration::from_millis(500)),
                "stuck" => std::thread::sleep(WAIT + Duration::from_secs(4)),
                "nothing" => return Asked::Nothing,
                "down" => return Asked::Failed,
                "broken" => panic!("a page that breaks its reader"),
                _ => {}
            }
            Asked::Card(NewCard { card: LinkCard { url: url.into(), title: name, ..Default::default() }, picture: None })
        }
        let asked = || std::mem::take(&mut *ASKED.lock());
        let soon = || std::thread::sleep(Duration::from_millis(120));
        let m = Maker::asking(ask);
        // Still being typed: nobody's asked for half a link.
        m.writing("see https://a.example/on", false);
        m.writing("see https://a.example/one", false);
        soon();
        assert!(asked().is_empty());
        m.writing("see https://a.example/one ", false);
        soon();
        assert_eq!(asked(), ["one"]);
        // Pasted, it's all there. One that was asked isn't again.
        m.writing("https://a.example/one https://a.example/slow", true);
        soon();
        assert_eq!(asked(), ["slow"]);
        let from = Instant::now();
        assert_eq!(titles(m.cards("https://a.example/slow then https://a.example/one", &[])), ["slow", "one"]);
        assert!(from.elapsed() < Duration::from_millis(900), "{:?}", from.elapsed());
        // Nothing to show, a site that's down and one that breaks its reader: the message goes without.
        assert_eq!(titles(m.cards("https://a.example/nothing https://a.example/down https://a.example/broken", &[])), [""; 0]);
        asked();
        // One that never answers holds the message up for `WAIT` and no more, and the rest have theirs.
        let from = Instant::now();
        assert_eq!(titles(m.cards("https://a.example/stuck https://a.example/new", &[])), ["new"]);
        assert!(from.elapsed() >= WAIT && from.elapsed() < WAIT + Duration::from_millis(700), "{:?}", from.elapsed());
        // No links, or only ones that have theirs: nothing's asked, and nothing waited for.
        asked();
        assert!(m.cards("just words, and example.com", &[]).is_none());
        let have = LinkCard { url: "https://a.example/old".into(), title: "old".into(), ..Default::default() };
        assert!(m.cards("https://a.example/old", std::slice::from_ref(&have)).is_none());
        assert_eq!(titles(m.cards("https://a.example/old https://a.example/later", &[have])), ["later"]);
        assert_eq!(asked(), ["later"]);
    }

    /// Whole pages, from a server here: what's in them comes out as their cards, their pictures no
    /// bigger than a card shows them.
    #[test]
    fn a_pages_card_has_its_words_and_a_small_picture() {
        use std::io::{BufRead, BufReader, Write};
        // (Drawn finely, as a photo is; and `/noise.png`, as no photo is: it doesn't pack at all.)
        let png = |w: u32, h: u32, noise: u32| {
            let img = image::RgbImage::from_fn(w, h, |x, y| image::Rgb([(x / 5 + (x * 7 ^ y * 3) % noise) as u8, ((x + y) / 7) as u8, (y / 3 + (x * y) % noise) as u8]));
            let mut out = Vec::new();
            image::DynamicImage::ImageRgb8(img).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
            out
        };
        let (wide, square, dot, noise) = (png(1200, 630, 24), png(500, 500, 24), png(1, 1, 24), png(1200, 630, 256));
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", server.local_addr().unwrap());
        std::thread::spawn(move || {
            for s in server.incoming().flatten() {
                let mut line = String::new();
                let mut r = BufReader::new(s);
                let _ = r.read_line(&mut line);
                let mut more = String::new();
                while r.read_line(&mut more).is_ok_and(|n| n > 2) {
                    more.clear();
                }
                let page = |tags: &str| format!("<html><head><title>Fallback</title><meta property='og:title' content='A page'>{tags}</head></html>").into_bytes();
                let (status, kind, body) = match line.split(' ').nth(1).unwrap_or("") {
                    "/wide" => ("200 OK", "text/html", page("<meta property='og:image' content='/wide.png'><meta property='og:description' content='What it says'><meta name='theme-color' content='#102030'>")),
                    "/small" => ("200 OK", "text/html; charset=utf-8", page("<meta property='og:image' content='/square.png'><meta property='og:site_name' content='Example'>")),
                    "/dot" => ("200 OK", "text/html", page("<meta property='og:image' content='/dot.png'>")),
                    "/gone.png" => ("404 Not Found", "text/html", page("")),
                    "/busy" => ("503 Service Unavailable", "text/html", page("")),
                    "/file" => ("200 OK", "application/zip", b"PK".to_vec()),
                    "/wide.png" => ("200 OK", "image/png", wide.clone()),
                    "/square.png" => ("200 OK", "image/png", square.clone()),
                    "/dot.png" => ("200 OK", "image/png", dot.clone()),
                    "/noise.png" => ("200 OK", "image/png", noise.clone()),
                    _ => ("500 Oops", "text/plain", Vec::new()),
                };
                let mut s = r.into_inner();
                let _ = s.write_all(format!("HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes());
                let _ = s.write_all(&body);
            }
        });
        let by = agent(true);
        let card = |path: &str| match ask_by(&by, &format!("{at}{path}")) {
            Asked::Card(c) => Some(c),
            _ => None,
        };
        let c = card("/wide").unwrap();
        assert_eq!((c.card.title.as_str(), c.card.about.as_str(), c.card.site.as_str()), ("A page", "What it says", "127.0.0.1"));
        assert_eq!((c.card.color, c.card.wide, c.card.video), (Some(0x102030), true, false));
        let pic = c.picture.unwrap();
        assert_eq!(crate::images::dimensions(&pic), Some((864, 454)));
        assert!(pic.len() as u64 <= PICTURE_WEIGHS, "{}", pic.len());
        let c = card("/small").unwrap();
        assert_eq!((c.card.site.as_str(), c.card.wide, crate::images::dimensions(&c.picture.unwrap())), ("Example", false, Some((228, 228))));
        // (One that counts visits isn't a picture.)
        assert!(card("/dot").unwrap().picture.is_none());
        // One that's too much at its size is made smaller, the same shape.
        let hard = card("/noise.png").unwrap().picture.unwrap();
        let (w, h) = crate::images::dimensions(&hard).unwrap();
        assert!(hard.len() as u64 <= PICTURE_WEIGHS && (400..=864).contains(&w) && (w as f32 / h as f32 - 1200.0 / 630.0).abs() < 0.02, "{w} by {h}, {} bytes", hard.len());
        // A link to a picture is the picture.
        let c = card("/square.png").unwrap();
        assert_eq!((c.card.title.as_str(), c.card.wide, crate::images::dimensions(&c.picture.unwrap())), ("", true, Some((500, 500))));
        assert!(card("/dot.png").is_none() && card("/file").is_none());
        assert!(matches!(ask_by(&by, &format!("{at}/gone.png")), Asked::Nothing));
        assert!(matches!(ask_by(&by, &format!("{at}/busy")), Asked::Failed));
        // And with the app's own, none of it's asked at all.
        assert!(matches!(ask(&format!("{at}/wide")), Asked::Failed));
    }

    #[test]
    fn colors() {
        assert_eq!((color("#fff"), color("rgb(1, 2,3)"), color("red"), color("#ééé")), (Some([255; 3]), Some([1, 2, 3]), None, None));
    }
}
