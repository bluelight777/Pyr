//! Invites like Discord's: short links (`https://pyr.gg/<code>`) looked up at pyr.gg, the
//! choices for a new invite (how long it lasts, how many can use it), and the card an invite
//! link shows in chat.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;
use parking_lot::Mutex;
use pyr_engine::files::{Keeper, Kept};
use pyr_proto::directory;
use pyr_proto::invite::InviteLink;

/// What a short link opens, as far as known.
#[derive(Clone, Debug, PartialEq)]
pub enum Lookup {
    /// Being looked up.
    Pending,
    Found(directory::Lookup),
    /// No such invite (any more).
    Missing,
    /// pyr.gg couldn't be asked: why.
    Failed(String),
}

/// What short links opened (looked up once, and again once the answer is a few minutes old).
pub struct Lookups {
    map: Arc<Mutex<HashMap<String, Known>>>,
    /// How a code is looked up: `fetch` (tests use a stand-in).
    fetcher: Arc<dyn Fn(&str) -> Lookup + Send + Sync>,
    icons: Arc<Mutex<HashMap<String, Icon>>>,
}

/// The picture of an invite's server, once pyr.gg gave it, and when it was asked for.
struct Icon {
    file: Option<Kept>,
    asked: Instant,
}

/// How long a server's picture (or that it couldn't be had) is good for.
const ICON_KEEP: Duration = Duration::from_secs(1800);
/// The most a server's picture weighs.
const ICON_MOST: u64 = 2 << 20;

/// One short link: what's known, when to ask again, and since when pyr.gg is being asked (if
/// it is).
struct Known {
    what: Lookup,
    again: Instant,
    asking: Option<Instant>,
}

/// How long an answer is good for.
fn keep(l: &Lookup) -> Duration {
    match l {
        Lookup::Pending => Duration::from_secs(30),
        // (How many are online changes: looked up again every couple of minutes.)
        Lookup::Found(_) => Duration::from_secs(120),
        Lookup::Missing => Duration::from_secs(60),
        Lookup::Failed(_) => Duration::from_secs(15),
    }
}

impl Default for Lookups {
    fn default() -> Self {
        Lookups { map: Default::default(), fetcher: Arc::new(fetch), icons: Default::default() }
    }
}

impl Lookups {
    /// What `code` opens. Asks pyr.gg (in the background) the first time, and repaints `ctx`
    /// once it knows. An answer that's old is asked again while it still shows (a card
    /// doesn't blink to "Looking up" and back every couple of minutes); after a failure it's
    /// "Looking up" again while it tries.
    pub fn get(&self, code: &str, ctx: &egui::Context) -> Lookup {
        let now = Instant::now();
        let mut m = self.map.lock();
        if let Some(k) = m.get_mut(code) {
            // (A question that's taking far too long is asked again.)
            let busy = k.asking.is_some_and(|t| now.duration_since(t) < keep(&Lookup::Pending));
            if busy || now < k.again {
                return k.what.clone();
            }
            k.asking = Some(now);
            if matches!(k.what, Lookup::Failed(_)) {
                k.what = Lookup::Pending;
            }
            let shown = k.what.clone();
            drop(m);
            self.ask(code, ctx);
            return shown;
        }
        if m.len() > 300 {
            m.retain(|_, k| k.asking.is_some() || now < k.again + Duration::from_secs(60));
        }
        m.insert(code.to_string(), Known { what: Lookup::Pending, again: now, asking: Some(now) });
        drop(m);
        self.ask(code, ctx);
        Lookup::Pending
    }

    /// Asks pyr.gg about `code` in the background.
    fn ask(&self, code: &str, ctx: &egui::Context) {
        let (map, fetcher, code, ctx) = (self.map.clone(), self.fetcher.clone(), code.to_string(), ctx.clone());
        std::thread::spawn(move || {
            let found = fetcher(&code);
            let now = Instant::now();
            let mut m = map.lock();
            let k = m.entry(code).or_insert(Known { what: Lookup::Pending, again: now, asking: None });
            k.again = now + keep(&found);
            k.asking = None;
            // A server that was found stays shown when asking again fails (it's asked again
            // soon); any other answer replaces what was known.
            if !matches!((&k.what, &found), (Lookup::Found(_), Lookup::Failed(_))) {
                k.what = found;
            }
            drop(m);
            ctx.request_repaint();
        });
    }

    /// The picture of the server `code` opens (pyr.gg says it has one), once it's here: asked of pyr.gg in
    /// the background the first time, and again when it's old.
    pub(crate) fn icon(&self, code: &str, keeper: impl FnOnce() -> Keeper, ctx: &egui::Context) -> Option<Kept> {
        let mut m = self.icons.lock();
        if let Some(i) = m.get(code).filter(|i| i.asked.elapsed() < ICON_KEEP) {
            return i.file.clone();
        }
        if m.len() > 100 {
            m.retain(|_, i| i.asked.elapsed() < ICON_KEEP);
        }
        let old = m.get(code).and_then(|i| i.file.clone());
        m.insert(code.to_string(), Icon { file: old.clone(), asked: Instant::now() });
        drop(m);
        let (icons, keeper, code, ctx) = (self.icons.clone(), keeper(), code.to_string(), ctx.clone());
        std::thread::spawn(move || {
            let base = base();
            let Some(b) = agent(&base).get(&format!("{base}/api/v1/icons/{code}.png")).call().ok().filter(|r| r.status().as_u16() == 200).and_then(|mut r| r.body_mut().with_config().limit(ICON_MOST).read_to_vec().ok()) else { return };
            if crate::images::dimensions(&b).is_none() {
                return;
            }
            if let Some(i) = icons.lock().get_mut(&code) {
                i.file = Some(keeper.keep(Arc::new(b)));
            }
            ctx.request_repaint();
        });
        old
    }

    /// Asks again next time (Try again).
    pub fn forget(&self, code: &str) {
        self.map.lock().remove(code);
    }
}

/// Where the directory is: pyr.gg, or `PYR_DIRECTORY` (a test one).
pub fn base() -> String {
    pyr_proto::env_var("DIRECTORY")
        .map(|d| d.trim().trim_end_matches('/').to_string())
        .filter(|d| d.starts_with("https://") || d.starts_with("http://"))
        .unwrap_or_else(|| directory::DIRECTORY.to_string())
}

fn agent(base: &str) -> ureq::Agent {
    let host = base.split_once("://").map_or(base, |(_, h)| h);
    let mut cfg = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .user_agent(concat!("Pyr/", env!("CARGO_PKG_VERSION")));
    if host.starts_with("127.0.0.1") || host.starts_with("localhost") {
        cfg = cfg.proxy(None);
    }
    cfg.build().into()
}

fn fetch(code: &str) -> Lookup {
    let base = base();
    match agent(&base).get(&format!("{base}/api/v1/invites/{code}")).call() {
        Err(e) => Lookup::Failed(format!("Couldn't reach pyr.gg ({e}).")),
        Ok(mut r) => match r.status().as_u16() {
            200 => match r.body_mut().with_config().limit(64 * 1024).read_json::<directory::Lookup>() {
                // (Only an invite link that's what it says it is: it's what gets joined.)
                Ok(l) if l.link.starts_with("pyr://") && InviteLink::parse(&l.link).is_ok() => Lookup::Found(l),
                _ => Lookup::Failed("pyr.gg's answer didn't make sense.".into()),
            },
            404 => Lookup::Missing,
            429 => Lookup::Failed("Too many invites looked up from here just now. Try again in a minute.".into()),
            s => Lookup::Failed(format!("pyr.gg answered HTTP {s}.")),
        },
    }
}

/// How long a new invite lasts: Discord's choices (7 days unless picked otherwise).
pub const EXPIRE: &[(&str, Option<u64>)] = &[
    ("30 minutes", Some(1800)),
    ("1 hour", Some(3600)),
    ("6 hours", Some(6 * 3600)),
    ("12 hours", Some(12 * 3600)),
    ("1 day", Some(86_400)),
    ("7 days", Some(7 * 86_400)),
    ("Never", None),
];
pub const DEFAULT_EXPIRE: usize = 5;
/// How many people can use it.
pub const USES: &[(&str, Option<u32>)] =
    &[("No limit", None), ("1 use", Some(1)), ("5 uses", Some(5)), ("10 uses", Some(10)), ("25 uses", Some(25)), ("50 uses", Some(50)), ("100 uses", Some(100))];

/// "7 days", "23 hours", "12 minutes": how long until `at` (ms since 1970), in its biggest
/// unit, rounded (an invite made for 7 days a moment ago has 7 days left, as Discord says).
pub fn time_left(at: i64, now: i64) -> String {
    let s = ((at - now).max(0) / 1000) as u64;
    let (n, unit) = if s + 1800 >= 86_400 {
        ((s + 43_200) / 86_400, "day")
    } else if s + 30 >= 3600 {
        ((s + 1800) / 3600, "hour")
    } else if s + 30 >= 60 {
        ((s + 30) / 60, "minute")
    } else {
        (s.max(1), "second")
    };
    format!("{n} {unit}{}", if n == 1 { "" } else { "s" })
}

/// The invite links in a message (short and full ones), in order, each once, at most three.
pub fn links_in(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in text.split(|c: char| c.is_whitespace()) {
        // (Not `_` or `-`: a fingerprint can end with one.)
        let w = word.trim_matches(|c: char| matches!(c, '<' | '>' | '(' | ')' | '[' | ']' | '"' | '\'' | ',' | '.' | '!' | '?' | ';' | ':' | '*' | '`'));
        let is_short = directory::short_code(w).is_some();
        let is_full = !is_short && is_full_invite(w);
        if (is_short || is_full) && !out.iter().any(|o| o == w) {
            out.push(w.to_string());
            if out.len() == 3 {
                break;
            }
        }
    }
    out
}

/// What's in the Join box, as a link to join by: a short one, or only the end of it (`directory::typed`); the first in a whole message that was pasted; or what's
/// there, as it is.
pub fn typed(text: &str) -> String {
    let text = text.trim();
    directory::typed(text).or_else(|| text.contains(char::is_whitespace).then(|| links_in(text).into_iter().next()).flatten()).unwrap_or_else(|| text.to_string())
}

/// Why nothing can be joined by what was typed: what's wrong with a link, or what one looks like.
pub fn not_an_invite(text: &str, why: String) -> String {
    let a_link = text.contains("://") || text.contains("join=") || text.matches('/').count() > 1;
    if a_link { why } else { "That isn't an invite. An invite looks like pyr.gg/campfire, or just campfire.".to_string() }
}

/// A full invite link Pyr can join from: `pyr://…`, or the web form on pyr.gg (or either form
/// from before the rename, see `pyr_proto::legacy`).
pub fn is_full_invite(url: &str) -> bool {
    use pyr_proto::legacy;
    let u = url.trim();
    let app = ["pyr://", legacy::SCHEME].iter().any(|s| u.get(..s.len()).is_some_and(|p| p.eq_ignore_ascii_case(s)));
    let web = [pyr_proto::invite::WEB_INVITE, legacy::WEB_INVITE].iter().any(|w| u.starts_with(w)) && u.contains("join=");
    (app || web) && InviteLink::parse(u).is_ok()
}

/// The server name in a web invite link (`…#n=<name>&join=…`), if it has one.
pub fn name_in(link: &str) -> Option<String> {
    let (_, fragment) = link.split_once('#')?;
    let raw = fragment.split('&').find_map(|p| p.strip_prefix("n="))?;
    let name = percent_decode(raw);
    let name: String = name.chars().filter(|c| !c.is_control()).collect::<String>().trim().chars().take(60).collect();
    (!name.is_empty()).then_some(name)
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A server's initials, for its picture when it has none (as Discord does): "Brethren of
/// Blood" is "BoB".
pub fn initials(name: &str) -> String {
    let s: String = name.split_whitespace().filter_map(|w| w.chars().find(|c| c.is_alphanumeric())).take(4).collect();
    if s.is_empty() { "?".into() } else { s }
}

impl crate::app::PyrApp {
    /// The card an invite link shows under its message, like Discord's: the server's name and
    /// how many are there (from pyr.gg, for a short link), and Join (or Joined, which opens it).
    pub(crate) fn invite_embed(&mut self, ui: &mut egui::Ui, st: &pyr_engine::state::AppState, link: &str, acts: &mut Vec<crate::app::Act>) {
        use crate::app::Act;
        use crate::theme;
        use egui::{Align, Align2, Layout, RichText, Sense, vec2};
        // What it opens: (what to say instead of a server, the server's name, counts, its full link).
        // And its picture's code, where pyr.gg has one.
        let mut icon = None;
        let (status, name, online, members, full) = match directory::short_code(link) {
            Some(code) => match self.invite_lookups.get(&code, ui.ctx()) {
                Lookup::Found(l) => {
                    icon = l.icon.then_some(code);
                    (None, Some(l.name), l.online, l.members, Some(l.link))
                }
                Lookup::Pending => (Some("Looking up the invite…"), None, None, None, None),
                Lookup::Missing => (Some("This invite isn't valid any more"), None, None, None, None),
                Lookup::Failed(_) => (Some("Couldn't look this invite up right now"), None, None, None, None),
            },
            None => {
                let host = InviteLink::parse(link).ok().map(|l| l.host);
                (None, name_in(link).or(host), None, None, Some(link.to_string()))
            }
        };
        let mine = full.as_deref().and_then(|f| InviteLink::parse(f).ok()).and_then(|l| {
            st.servers.iter().find(|s| pyr_proto::b64::decode_array::<32>(&s.key).is_some_and(|fp| l.matches(&fp)))
        });
        let joined = mine.is_some();
        // (One I'm on: the picture it has now, from itself. Else pyr.gg's, and its initials till it's here.)
        let face = mine.and_then(|s| self.server_icon(ui.ctx(), s)).or_else(|| {
            let code = icon?;
            let file = self.invite_lookups.icon(&code, || self.engine.keeper(), ui.ctx())?;
            let side = crate::images::side_for(50.0, ui.ctx().pixels_per_point());
            Some(self.images.get_still(ui.ctx(), &format!("invite:{code}"), Some(file), side).frame(0.0)?.0)
        });
        egui::Frame::new().fill(theme::ELEV()).corner_radius(8).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
            ui.set_width(ui.available_width().min(432.0));
            let head = if status == Some("This invite isn't valid any more") { "AN INVITE, BUT…" } else { "AN INVITE TO JOIN A SERVER" };
            ui.label(RichText::new(head).font(theme::bold_font(11.5)).color(theme::DIM()));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(50.0, 50.0), Sense::hover());
                ui.painter().rect_filled(r, crate::theme::r(15), theme::SIDE());
                let mark = match &name {
                    Some(n) => initials(n),
                    None if status == Some("This invite isn't valid any more") => "×".into(),
                    None => "…".into(),
                };
                if let Some(t) = face {
                    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                    ui.painter().add(egui::epaint::RectShape::filled(r, theme::r(15), egui::Color32::WHITE).with_texture(t, uv));
                } else {
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, mark, theme::bold_font(17.0), theme::TEXT());
                }
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.add_space(4.0);
                    match (&name, status) {
                        (Some(n), _) => {
                            ui.add(egui::Label::new(RichText::new(n).font(theme::bold_font(16.0)).color(theme::TEXT())).truncate());
                        }
                        (None, Some(s)) => {
                            ui.label(RichText::new(s).font(theme::bold_font(15.0)).color(theme::MUTED()));
                        }
                        (None, None) => {}
                    }
                    let dot = |ui: &mut egui::Ui, c: egui::Color32| {
                        let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 4.0, c);
                    };
                    if online.is_some() || members.is_some() {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            if let Some(o) = online {
                                dot(ui, theme::ONLINE());
                                ui.label(RichText::new(format!("{o} Online")).size(12.5).color(theme::MUTED()));
                                ui.add_space(6.0);
                            }
                            if let Some(m) = members {
                                dot(ui, theme::DIM());
                                ui.label(RichText::new(format!("{m} {}", if m == 1 { "Member" } else { "Members" })).size(12.5).color(theme::MUTED()));
                            }
                        });
                    } else if status == Some("This invite isn't valid any more") {
                        ui.label(RichText::new("Ask for a new one.").size(12.5).color(theme::DIM()));
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(f) = &full {
                        let b = if joined { egui::Button::new(RichText::new("Joined").color(theme::TEXT())).fill(theme::SIDE()) } else { theme::primary_button("Join") };
                        if ui.add(b.min_size(vec2(84.0, 34.0))).clicked() {
                            // (Joined opens it.)
                            acts.push(Act::OfferJoin(if joined { f.clone() } else { link.to_string() }));
                        }
                    }
                });
            });
        });
    }

    /// Server Settings → Invites: the invites that still work (taken back with ×), and for the
    /// owner, short links on pyr.gg and the community's own code.
    pub(crate) fn invites_tab(&mut self, ui: &mut egui::Ui, s: &pyr_engine::state::ServerView, acts: &mut Vec<crate::app::Act>) {
        use crate::app::Act;
        use crate::dialogs::{field_label, notice};
        use crate::theme;
        use egui::{RichText, vec2};
        let key = s.key.clone();
        // Asked for when the tab opens, and again every half minute while it's open.
        let asked_id = egui::Id::new(("invites-asked", &key));
        let now = ui.input(|i| i.time);
        let asked: Option<f64> = ui.data(|d| d.get_temp(asked_id));
        if asked.is_none_or(|t| now - t > 30.0) {
            ui.data_mut(|d| d.insert_temp(asked_id, now));
            acts.push(Act::ListInvites { key: key.clone() });
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_secs(30));
        let owner = s.me.as_ref().is_some_and(|m| m.role == pyr_proto::control::Role::Owner);
        if let Some(e) = &s.invites_error {
            notice(ui, e, true);
            ui.add_space(6.0);
        }
        let Some(view) = &s.invites else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Getting the invites…").color(theme::MUTED()));
            });
            return;
        };
        // The owner turns short links on or off; the owner, and anyone whose role can manage
        // the server, names the community's own link.
        let manager = owner || s.can(pyr_proto::control::perm::MANAGE_SERVER);
        if manager {
            if owner {
            field_label(ui, "Short links");
            let mut on = view.short_links;
            if ui.checkbox(&mut on, "List invites at pyr.gg, so they work as short links like pyr.gg/qrslmnov").changed() {
                acts.push(Act::SetShortLinks { key: key.clone(), on });
            }
            ui.label(
                RichText::new(
                    "pyr.gg then knows this server's name and address, how many members it has and how many are online, and its invite \
                     codes: never its messages or who's in it. Off, invites are full links that work without pyr.gg.",
                )
                .size(12.0)
                .color(theme::DIM()),
            );
            if let Some(why) = &view.short_links_problem {
                ui.add_space(4.0);
                notice(ui, why, false);
            }
            }
            if view.short_links {
                field_label(ui, "Custom invite link");
                let edit_id = egui::Id::new(("vanity-edit", &key));
                let mut text: String = ui.data(|d| d.get_temp(edit_id)).unwrap_or_else(|| view.vanity.clone().unwrap_or_default());
                ui.horizontal(|ui| {
                    ui.label(RichText::new("pyr.gg/").font(theme::mono(13.5)).color(theme::MUTED()));
                    let resp = ui.add(egui::TextEdit::singleline(&mut text).hint_text("your-community").char_limit(directory::CODE_MAX).desired_width(220.0).margin(egui::Margin::symmetric(8, 6)));
                    let typed = text.trim().to_ascii_lowercase();
                    let changed = Some(&typed) != view.vanity.as_ref() && !typed.is_empty();
                    if ui.add_enabled(changed, theme::primary_button("Save")).clicked() || (changed && resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                        acts.push(Act::SetVanity { key: key.clone(), code: Some(typed.clone()) });
                    }
                    if let Some(v) = &view.vanity {
                        if ui.button("Copy").clicked() {
                            acts.push(Act::Copy(directory::short_url(v)));
                        }
                        if ui.button("Remove").clicked() {
                            acts.push(Act::SetVanity { key: key.clone(), code: None });
                            text.clear();
                        }
                    }
                });
                let typed = text.trim().to_ascii_lowercase();
                match (typed.is_empty(), directory::vanity_problem(&typed)) {
                    (false, Some(why)) => {
                        ui.label(RichText::new(why).size(12.0).color(theme::LIVE()));
                    }
                    _ => {
                        ui.label(
                            RichText::new("Everyone's Invite People shows this link. Anyone with it can join, and it never runs out. Changing it stops the old one working.")
                                .size(12.0)
                                .color(theme::DIM()),
                        );
                    }
                }
                ui.data_mut(|d| d.insert_temp(edit_id, text));
            }
        }
        field_label(ui, if s.can(pyr_proto::control::perm::MANAGE_SERVER) { "Invites" } else { "My invites" });
        if view.invites.is_empty() {
            ui.label(RichText::new("No invites that still work. Invite People makes one.").color(theme::MUTED()));
            return;
        }
        let now_ms = pyr_proto::now_ms();
        egui::ScrollArea::vertical().max_height(320.0).auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new(("invites", &key)).num_columns(5).spacing(vec2(14.0, 8.0)).striped(true).show(ui, |ui| {
                for h in ["INVITER", "INVITE CODE", "USES", "EXPIRES", ""] {
                    ui.label(RichText::new(h).font(theme::bold_font(11.0)).color(theme::DIM()));
                }
                ui.end_row();
                for i in &view.invites {
                    let who = if i.created_by == "server" { "The server".to_string() } else { s.member_name(&i.created_by) };
                    ui.label(RichText::new(who).color(theme::TEXT()));
                    let shown = if self.streamer_mode() { "••••••••".to_string() } else { i.code.clone() };
                    let code = ui.add(egui::Label::new(RichText::new(shown).font(theme::mono(13.0)).color(theme::TEXT())).sense(egui::Sense::click()));
                    let link = i.short.clone().unwrap_or_else(|| format!("{} (a full link)", i.code));
                    if code.on_hover_text(format!("{link}\nClick to copy")).clicked() {
                        acts.push(Act::Copy(i.short.clone().unwrap_or_else(|| i.code.clone())));
                    }
                    let uses = match i.max_uses {
                        Some(m) => format!("{}/{m}", i.uses),
                        None => i.uses.to_string(),
                    };
                    ui.label(RichText::new(uses).color(theme::BODY()));
                    let expires = match i.expires_at {
                        Some(at) => time_left(at, now_ms),
                        None => "Never".into(),
                    };
                    ui.label(RichText::new(if i.bot { format!("{expires} (bot)") } else { expires }).color(theme::BODY()));
                    if ui.small_button("×").on_hover_text("Take this invite back: it stops working").clicked() {
                        acts.push(Act::RevokeInvite { key: key.clone(), code: i.code.clone() });
                    }
                    ui.end_row();
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invite_links_found_in_messages() {
        let fp = pyr_proto::b64::encode(&[3u8; 9]);
        let full = format!("pyr://2.24.121.231/abc/{fp}");
        let text = format!(
            "join us: https://pyr.gg/qrslmnov, or (pyr.gg/invite/abcdefgh). Old: {full} and again https://pyr.gg/qrslmnov! \
             not these: https://pyr.gg/download https://example.com/qrslmnov pyr://nope https://pyr.gg/#notjoin=1"
        );
        assert_eq!(links_in(&text), vec!["https://pyr.gg/qrslmnov".to_string(), "pyr.gg/invite/abcdefgh".to_string(), full.clone()]);
        assert!(links_in("nothing here").is_empty());
        let web = format!("https://pyr.gg/#n=Brethren%20of%20Blood&join=2.24.121.231/abc/{fp}");
        assert!(is_full_invite(&web) && !is_full_invite("https://pyr.gg/qrslmnov"));
        assert_eq!(name_in(&web).as_deref(), Some("Brethren of Blood"));
        assert_eq!(name_in(&full), None);
        assert_eq!(name_in("https://pyr.gg/#n=%E2%9C%A8%20Camp&join=x"), Some("✨ Camp".to_string()));
        assert_eq!(name_in("https://pyr.gg/#n=%zz&join=x"), Some("%zz".to_string()));
    }

    /// What the Join box takes: a name, a link, a message with one in it; and what it says of anything else.
    #[test]
    fn whats_typed_to_join_by() {
        for text in ["brethren", " Brethren ", "pyr.gg/brethren", "https://pyr.gg/brethren", "https://www.pyr.gg/invite/brethren"] {
            assert_eq!(typed(text), "https://pyr.gg/brethren", "{text}");
        }
        assert_eq!(typed("join us: https://pyr.gg/brethren, we're on"), "https://pyr.gg/brethren");
        let full = format!("pyr://2.24.121.231/abc/{}", pyr_proto::b64::encode(&[3u8; 9]));
        assert_eq!(typed(&format!(" {full} ")), full);
        assert_eq!(typed(&format!("here: {full}")), full);
        assert_eq!(typed("join us tonight"), "join us tonight");
        let why = || "the link is incomplete".to_string();
        assert!(not_an_invite("join us tonight", why()).contains("just campfire"));
        assert!(not_an_invite("ab", why()).contains("just campfire"));
        assert_eq!(not_an_invite("pyr://2.24.121.231/abc", why()), why());
        assert_eq!(not_an_invite("2.24.121.231/abc/x", why()), why());
    }

    #[test]
    fn old_answers_show_while_asked_again() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        // pyr.gg's answers, in turn: found, then unreachable, then gone.
        let asked = Arc::new(AtomicUsize::new(0));
        let n = asked.clone();
        let found = directory::Lookup { link: "pyr://192.0.2.1:7777/abc".into(), name: "Brethren of Blood".into(), ..Default::default() };
        let answer = found.clone();
        let lookups = Lookups {
            map: Default::default(),
            icons: Default::default(),
            fetcher: Arc::new(move |_: &str| match n.fetch_add(1, Ordering::SeqCst) {
                0 => Lookup::Found(answer.clone()),
                1 => Lookup::Failed("no network".into()),
                _ => Lookup::Missing,
            }),
        };
        let ctx = egui::Context::default();
        let settle = |want: usize| {
            for _ in 0..200 {
                if asked.load(Ordering::SeqCst) == want && lookups.map.lock().get("abcdefgh").is_some_and(|k| k.asking.is_none()) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            panic!("never answered");
        };
        let age = |l: &Lookups| l.map.lock().get_mut("abcdefgh").unwrap().again = Instant::now() - Duration::from_secs(1);
        // Asked the first time.
        assert_eq!(lookups.get("abcdefgh", &ctx), Lookup::Pending);
        settle(1);
        assert_eq!(lookups.get("abcdefgh", &ctx), Lookup::Found(found.clone()));
        // Old: asked again, still showing the server meanwhile, and after the asking fails.
        age(&lookups);
        assert_eq!(lookups.get("abcdefgh", &ctx), Lookup::Found(found.clone()));
        settle(2);
        assert_eq!(lookups.get("abcdefgh", &ctx), Lookup::Found(found.clone()));
        // (The failure made it ask again sooner.)
        assert!(lookups.map.lock()["abcdefgh"].again < Instant::now() + Duration::from_secs(16));
        // Gone now: says so.
        age(&lookups);
        assert_eq!(lookups.get("abcdefgh", &ctx), Lookup::Found(found.clone()));
        settle(3);
        assert_eq!(lookups.get("abcdefgh", &ctx), Lookup::Missing);
        // A failure shows as looking up again while it's asked again; Try again asks at once.
        lookups.map.lock().get_mut("abcdefgh").unwrap().what = Lookup::Failed("x".into());
        age(&lookups);
        assert_eq!(lookups.get("abcdefgh", &ctx), Lookup::Pending);
        settle(4);
        lookups.forget("abcdefgh");
        assert_eq!(lookups.get("abcdefgh", &ctx), Lookup::Pending);
        settle(5);
    }

    #[test]
    fn times_and_initials() {
        let now = 1_000_000_000;
        // Just made (a few seconds gone): what it was made for.
        for (secs, says) in [(7 * 86_400, "7 days"), (86_400, "1 day"), (12 * 3600, "12 hours"), (6 * 3600, "6 hours"), (3600, "1 hour"), (1800, "30 minutes")] {
            assert_eq!(time_left(now + secs * 1000 - 3000, now), says);
        }
        assert_eq!(time_left(now + 6 * 86_400_000 + 3 * 3_600_000, now), "6 days");
        assert_eq!(time_left(now + 20 * 3_600_000, now), "20 hours");
        assert_eq!(time_left(now + 61_000, now), "1 minute");
        assert_eq!(time_left(now + 20_000, now), "20 seconds");
        assert_eq!(time_left(now - 5, now), "1 second");
        assert_eq!(initials("Brethren of Blood"), "BoB");
        assert_eq!(initials("  "), "?");
        assert_eq!(initials("🔥 Camp"), "C");
        assert_eq!(EXPIRE[DEFAULT_EXPIRE].0, "7 days");
    }
}
