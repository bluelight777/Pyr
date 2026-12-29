//! The Library's Apps and Plugins (0.17.0, as Blue picked them from pictures): apps on cards with a cover, one of them across
//! the top; plugins with a switch each, what of Pyr they change lit up, and what the one that's picked can and can't do beside
//! them.

use eframe::egui::{self, Align, Align2, Color32, CornerRadius, CursorIcon, Layout, Rect, RichText, Sense, Stroke, StrokeKind, UiBuilder, Vec2, pos2, vec2};
use pyr_engine::state::AppState;
use pyr_proto::library::{Entry, Kind, MadeEntry, Permission};
use pyr_proto::made::{Manifest, Part, What};

use super::ui::{CASINO_AUTHOR, CASINO_ID, CASINO_SUMMARY, RETIRED, cover_uv, size_text};
use super::{MADE, Show, Tab};
use crate::app::{Act, PyrApp};
use crate::settings::paint_switch;
use crate::{icons, theme};

/// Firelit Games' own: whether each is a game, and its cover. (The list says neither of a program.)
/// (And what's said of the one across the top: its list's line goes on for longer than there's room for.)
const LINE: &str = "Go to bed. Your hero won't. An idle MMO that fights, mines and brews till you're back for the loot.";
const OURS: &[(&str, bool, &[u8])] = &[
    ("hearthbound", true, include_bytes!("../../assets/covers/hearthbound.webp")),
    ("pyropoly", true, include_bytes!("../../assets/covers/pyropoly.webp")),
    ("torch-and-conquer", true, include_bytes!("../../assets/covers/torch-and-conquer.webp")),
    ("prop-bets", true, include_bytes!("../../assets/covers/prop-bets.webp")),
    ("chimbrowser", false, include_bytes!("../../assets/covers/chimbrowser.webp")),
    (CASINO_ID, true, include_bytes!("../../assets/casino/tile-phoenix.webp")),
];
/// And the ones that are add-ons in Rust, each at work. (What's made in the Studio brings its own.)
const PLUGINS: &[(&str, &[u8])] = &[("dice", include_bytes!("../../assets/covers/dice.webp"))];
/// The one across the top.
const FEATURED: &str = "hearthbound";
/// How wide its cover is (pixels): it's drawn no wider.
const FEATURED_WIDE: f32 = 1875.0;
/// So long after a version's been put up it says so.
const NEW_FOR: i64 = 7 * 86_400;

const CARD_H: f32 = 372.0;
const COVER_H: f32 = 124.0;
const GAP: f32 = 18.0;

/// How the line across the top may go: how big its letters are, and in how many lines.
fn lines_of(small: bool) -> &'static [(f32, usize)] {
    if small { &[(16.0, 1), (14.5, 1), (13.5, 2)] } else { &[(16.0, 1), (14.5, 1)] }
}

/// What's said of ours that were made in the Studio, till they've a new version of their own to say it in. (Two versions of one don't play together, so it isn't given one for its words alone.)
const SAID: &[(&str, &str)] = &[("trivia-night", "Ten questions, the whole call, one winner. Be right, be quick, and gloat. Or warm up on your own.")];

/// A cover of ours, by whose it is.
pub(super) fn cover_of(id: &str) -> Option<&'static [u8]> {
    OURS.iter().find(|o| o.0 == id).map(|o| o.2 as &[u8])
}

/// An app on the shelf.
#[derive(Clone)]
pub(super) enum App {
    Casino,
    Program(Entry),
    Made(MadeEntry),
}

impl App {
    fn id(&self) -> &str {
        match self {
            App::Casino => CASINO_ID,
            App::Program(e) => &e.id,
            App::Made(m) => &m.id,
        }
    }

    fn name(&self) -> &str {
        match self {
            App::Casino => "Pyr Casino",
            App::Program(e) => &e.name,
            App::Made(m) => m.name(),
        }
    }

    fn author(&self) -> &str {
        match self {
            App::Casino => CASINO_AUTHOR,
            App::Program(e) => &e.author,
            App::Made(m) => m.manifest.author.trim(),
        }
    }

    fn summary(&self) -> &str {
        match self {
            App::Casino => CASINO_SUMMARY,
            App::Program(e) => &e.summary,
            App::Made(m) => SAID.iter().find(|s| s.0 == m.id && m.manifest.version == "1.0").map_or(&m.manifest.summary, |s| s.1),
        }
    }

    fn updated(&self) -> i64 {
        match self {
            App::Casino => 0,
            App::Program(e) => e.updated,
            App::Made(m) => m.updated,
        }
    }

    fn game(&self) -> bool {
        match self {
            App::Made(m) => m.manifest.kind == "game",
            a => OURS.iter().any(|(id, game, _)| *id == a.id() && *game),
        }
    }

    /// How it goes among the favorites, and what's being installed.
    fn key(&self) -> String {
        if let App::Made(m) = self { format!("{MADE}{}", m.id) } else { self.id().to_string() }
    }
}

/// Two buttons where there's one: the first gets the room, the other as much as its word takes.
fn beside(r: Rect) -> (Rect, Rect) {
    let w = (r.width() * 0.42).clamp(58.0, 84.0);
    (Rect::from_min_max(r.min, pos2(r.right() - w - 6.0, r.bottom())), Rect::from_min_max(pos2(r.right() - w, r.top()), r.max))
}

/// "On first" is what was on as the page came up. (By what's on now, one that was switched on went to the top from under the mouse, and a second click was
/// whichever's had come in its place.)
#[derive(Default)]
pub struct OnThen {
    seen: Option<u64>,
    on: std::collections::HashSet<String>,
}

impl OnThen {
    /// The page is laid out in this pass: come up just now, or there still.
    fn shown(&mut self, pass: u64, on: impl FnOnce() -> std::collections::HashSet<String>) {
        if self.seen.is_none_or(|t| pass.saturating_sub(t) > 5) {
            self.on = on();
        }
        self.seen = Some(pass);
    }
}

const SURE: &str = "Remove it, and what it saved, from this PC?";

/// A row of the Installed page: a picture, a name and what it is, a line about it, and what can be done with it at its right end (the last of that first).
struct Row {
    icon: Rect,
    end: egui::Ui,
}

impl Row {
    /// `lit`: it isn't there for good. `ends`: how wide what's at its end is, at the most.
    fn new(ui: &mut egui::Ui, id: &str, lit: bool, name: &str, what: &str, (words, c): (&str, Color32), ends: f32) -> Row {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::hover());
        let p = ui.painter().clone();
        p.rect_filled(r, theme::r(10), theme::ELEV());
        p.rect_stroke(r, theme::r(10), Stroke::new(1.0f32, if lit { theme::EMBER2() } else { theme::LINE() }), StrokeKind::Inside);
        let (x, room) = (r.left() + 66.0, (r.width() - 66.0 - ends).max(80.0));
        let name = few_lines(ui, name, theme::bold_font(15.5), theme::TEXT(), room, 1);
        let after = x + name.size().x + 10.0;
        p.galley(pos2(x, r.top() + 13.0), name, theme::TEXT());
        p.with_clip_rect(Rect::from_min_max(r.min, pos2(x + room, r.bottom()))).text(pos2(after, r.top() + 23.0), Align2::LEFT_CENTER, what, theme::font(12.5), theme::DIM());
        p.galley(pos2(x, r.top() + 36.0), few_lines(ui, words, theme::font(13.0), c, room, 1), c);
        let mut end = ui.new_child(UiBuilder::new().id_salt(("here", id)).max_rect(r.shrink2(vec2(12.0, 0.0))).layout(Layout::right_to_left(Align::Center)));
        super::ui::card_visuals(&mut end);
        end.spacing_mut().interact_size.y = 30.0;
        ui.add_space(8.0);
        Row { icon: Rect::from_min_size(r.min + vec2(12.0, 12.0), Vec2::splat(40.0)), end }
    }
}

/// A plugin on the shelf: an add-on made with the kit, or a script from the Studio.
#[derive(Clone)]
struct Plug {
    id: String,
    made: Option<MadeEntry>,
    addon: Option<Entry>,
    m: Manifest,
    updated: i64,
    review: String,
}

impl Plug {
    fn of_addon(e: &Entry) -> Plug {
        let uses = e.permissions.iter().map(|p| match p {
            Permission::Commands => "commands",
            Permission::Panel => "panel",
            Permission::Storage => "saves",
        });
        let m = Manifest { name: e.name.clone(), version: e.version.clone(), summary: e.summary.clone(), author: e.author.clone(), uses: uses.map(String::from).collect(), panel: "window".into(), ..Default::default() };
        Plug { id: e.id.clone(), made: None, addon: Some(e.clone()), m, updated: e.updated, review: e.review.clone() }
    }

    fn of_made(e: &MadeEntry) -> Plug {
        Plug { id: e.id.clone(), made: Some(e.clone()), addon: None, m: e.manifest.clone(), updated: e.updated, review: e.review.clone() }
    }

    fn key(&self) -> String {
        if self.made.is_some() { format!("{MADE}{}", self.id) } else { self.id.clone() }
    }

    fn who(&self) -> &str {
        if self.m.author.trim().is_empty() { "someone" } else { self.m.author.trim() }
    }

    /// What it changes, in words ("Message box, Chat").
    fn parts(&self) -> String {
        let parts = self.m.parts();
        if self.m.uses("commands") && !self.m.uses("button") {
            return std::iter::once("Commands").chain(parts.iter().filter(|p| **p != Part::MessageBox).map(|p| p.name())).collect::<Vec<_>>().join(", ");
        }
        if parts.is_empty() { "A window of its own".into() } else { parts.iter().map(|p| p.name()).collect::<Vec<_>>().join(", ") }
    }
}

/// Firelit Games' own mark after its name.
fn sure(p: &egui::Painter, left: egui::Pos2) {
    let c = left + vec2(8.0, 0.0);
    p.circle_filled(c, 7.5, theme::mix(theme::ONLINE(), Color32::BLACK, 0.25));
    icons::tick(p, Rect::from_center_size(c, vec2(9.0, 9.0)), Color32::WHITE);
}

/// "Game · Firelit Games ✓", in as much room as there is for it.
fn byline(ui: &egui::Ui, at: egui::Pos2, words: &str, size: f32, c: Color32, ours: bool, room: f32) {
    let g = few_lines(ui, words, theme::font(size), c, room - if ours { 22.0 } else { 0.0 }, 1);
    let wide = g.size().x;
    ui.painter().galley(at - vec2(0.0, g.size().y / 2.0), g, c);
    if ours {
        sure(ui.painter(), pos2(at.x + wide + 5.0, at.y));
    }
}

fn is_ours(author: &str) -> bool {
    author.trim().eq_ignore_ascii_case("firelit games")
}

/// A place on something that's been drawn, for what's to be pressed there: what's put in it doesn't move what comes after.
fn on(ui: &mut egui::Ui, r: Rect, salt: impl std::hash::Hash) -> egui::Ui {
    ui.new_child(UiBuilder::new().id_salt(salt).max_rect(r))
}

/// "4.8 MB", "520 MB", "62 KB".
fn short_size(bytes: u64) -> String {
    if bytes >= 20_000_000 { format!("{} MB", bytes / 1_000_000) } else { size_text(bytes) }
}

fn chip(ui: &mut egui::Ui, on: bool, label: &str) -> bool {
    let g = ui.painter().layout_no_wrap(label.to_string(), theme::bold_font(14.0), theme::TEXT());
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 30.0, 36.0), Sense::click());
    let fill = if on {
        theme::mix(theme::ELEV(), theme::EMBER(), 0.42)
    } else if resp.hovered() {
        theme::ELEV2()
    } else {
        theme::ELEV()
    };
    let ink = if on || resp.hovered() { theme::readable(theme::TEXT(), fill, 4.5) } else { theme::BODY() };
    ui.painter().rect_filled(r, CornerRadius::same(18), fill);
    ui.painter().galley_with_override_text_color(r.center() - g.size() / 2.0, g, ink);
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// Text in at most so many lines, cut short with dots.
pub(crate) fn few_lines(ui: &egui::Ui, text: &str, font: egui::FontId, c: Color32, wide: f32, rows: usize) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text.to_string(), font, c, wide.max(20.0));
    job.wrap.max_rows = rows;
    ui.fonts_mut(|f| f.layout_job(job))
}

/// How wide a button's words are. (The main one's letters are a size smaller.)
fn words_wide(ctx: &egui::Context, words: &str, main: bool) -> f32 {
    ctx.fonts_mut(|f| f.layout_no_wrap(words.to_string(), theme::bold_font(if main { 14.0 } else { 15.0 }), Color32::WHITE).size().x).ceil()
}

/// (Dec 26: "Update to 0…" on the one across the top.) How wide a button is: as wide as its words need, from `r` on, and up to `most`.
fn grown(ctx: &egui::Context, r: Rect, words: &str, main: bool, most: f32) -> Rect {
    Rect::from_min_size(r.min, vec2(r.width().max((words_wide(ctx, words, main) + 44.0).min(most)), r.height()))
}

/// What it says, whole: where there isn't the room for which version it is or how big (a skin's letters can be wide ones), without that, and never half of it.
fn whole<'a>(ctx: &egui::Context, words: &'a str, main: bool, room: f32) -> &'a str {
    if words_wide(ctx, words, main) <= room {
        return words;
    }
    words.split_once(" to ").or_else(|| words.split_once(" · ")).map_or(words, |(first, _)| first)
}

/// A list of what something can do, or can't.
fn said(ui: &mut egui::Ui, head: &str, all: &[String], can: bool) {
    ui.label(RichText::new(head).font(theme::bold_font(14.5)).color(theme::MUTED()));
    ui.add_space(4.0);
    for t in all {
        ui.horizontal_top(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(18.0, 20.0), Sense::hover());
            let at = r.left_center() + vec2(7.0, 1.0);
            if can {
                ui.painter().circle_filled(at, 4.5, theme::ONLINE());
            } else {
                ui.painter().circle_stroke(at, 4.5, Stroke::new(1.6f32, theme::LIVE()));
            }
            ui.add(egui::Label::new(RichText::new(t).font(theme::font(15.0)).color(theme::BODY())).wrap());
        });
    }
}

impl PyrApp {
    fn cover(&mut self, p: &egui::Painter, ctx: &egui::Context, r: Rect, round: CornerRadius, a: &App, whole: bool) {
        if matches!(a, App::Program(_)) {
            self.plugins.covers.insert(a.id().to_string(), (std::time::Instant::now(), r));
        }
        self.cover_as(p, ctx, r, r.size(), round, a, whole, 1.0);
    }

    /// It's unpacked as big as it's going to be (`big`): one that grows isn't unpacked over and over.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn cover_as(&mut self, p: &egui::Painter, ctx: &egui::Context, r: Rect, big: Vec2, round: CornerRadius, a: &App, whole: bool, seen: f32) {
        let ours = OURS.iter().find(|o| o.0 == a.id() && !matches!(a, App::Made(_)));
        let side = super::ui::picture_side(ctx, big);
        let its = if let App::Made(m) = a { self.plugins.icons.get(&format!("cover:{}", m.id)).map(|h| (h.sha256.clone(), h.for_side(side))) } else { None };
        // (By what it is: a new version's was seen once Pyr had been started again.)
        let (sha, its) = its.unzip();
        let of = format!("app-cover:{}:{}", a.key(), sha.unwrap_or_default());
        let bytes = ours.map(|o| pyr_engine::files::Kept::from(std::sync::Arc::new(o.2.to_vec()))).or(its);
        let some = bytes.is_some();
        let mut there = bytes.and_then(|b| self.images.get(ctx, &format!("{of}:{side}"), Some(b), side).frame(0.0));
        if there.is_none() && some {
            // (Not unpacked as big as this yet: as it is on the page till then, whichever size that is.)
            there = super::ui::SIDES.iter().rev().filter(|s| **s != side).find_map(|s| self.images.there(&format!("{of}:{s}")));
        }
        if let Some((tex, size)) = there {
            let mut uv = cover_uv(size, r.size());
            // (Hearthbound's is a wide one: on a card, the house.)
            if !whole && a.id() == FEATURED {
                let w = uv.width();
                uv = Rect::from_min_max(pos2(0.92 - w, uv.top()), pos2(0.92, uv.bottom()));
            }
            p.add(egui::epaint::RectShape::filled(r, round, Color32::WHITE.gamma_multiply(seen)).with_texture(tex, uv));
            return;
        }
        // (On its way: nothing yet, not something that'll be gone the moment it's here.)
        if some || self.plugins.coming(&format!("cover:{}", a.id())) {
            p.rect_filled(r, round, theme::ELEV2());
            return;
        }
        // One with no cover: two colors of its own, by its name.
        let n = a.name().bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
        let hue = |t: u32| Color32::from(egui::ecolor::Hsva::new((t % 360) as f32 / 360.0, 0.55, 0.42, 1.0));
        p.rect_filled(r, round, theme::mix(hue(n), theme::EMBER(), 0.18));
        let far = hue(n / 7 + 40).gamma_multiply(0.35);
        let inside = p.with_clip_rect(r.intersect(p.clip_rect()));
        for i in 0..5 {
            inside.circle_filled(pos2(r.left() + r.width() * (0.15 + 0.2 * i as f32), r.bottom()), r.height() * (0.35 + 0.12 * ((n >> i) % 4) as f32), far);
        }
    }

    fn shelf_icon(&mut self, ui: &mut egui::Ui, r: Rect, a: &App) {
        match a {
            App::Casino => {
                ui.painter().rect_filled(r, CornerRadius::same((r.width() / 4.5) as u8), theme::ELEV2());
                crate::poker::mark::icon(ui.painter(), r.center(), r.width() * 0.58, theme::EMBER2());
            }
            App::Program(e) => {
                let mut c = ui.new_child(UiBuilder::new().id_salt(("shelf-icon", &e.id)).max_rect(r));
                self.plugin_icon(&mut c, &e.id, Kind::Program, r.width());
            }
            App::Made(m) => {
                let (p, ctx) = (ui.painter().clone(), ui.ctx().clone());
                self.made_icon(&p, &ctx, r, &m.id);
            }
        }
    }

    /// Its button: "Open", "Get · 30 MB", "Update to 1.2", or how far along it is. It's `r`, or wider for its words (up to `most`): where it went is what's returned.
    fn shelf_button(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>, a: &App, r: Rect, most: f32) -> Rect {
        let key = a.key();
        if let Some((done, total)) = self.plugins.progress(&key) {
            let k = (done as f32 / total.max(1) as f32).min(1.0);
            ui.painter().rect_filled(r, theme::r(9), theme::ELEV2());
            ui.painter().rect_filled(Rect::from_min_size(r.min, vec2((r.width() * k).max(10.0), r.height())), theme::r(9), theme::mix(theme::ELEV2(), theme::EMBER(), 0.55));
            ui.painter().text(r.center(), Align2::CENTER_CENTER, format!("{:.0}%", k * 100.0), theme::bold_font(15.0), theme::TEXT());
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
            return r;
        }
        // (Its words, whether it's the thing to do here, whether it does anything, and more on it.)
        let put_in = |ui: &mut egui::Ui, r: Rect, words: &str, main: bool, on: bool, tip: &str| {
            let all = words;
            let words = whole(ui.ctx(), all, main, r.width() - 2.0 * ui.spacing().button_padding.x);
            let tip = if words == all { tip.to_string() } else if tip.is_empty() { all.to_string() } else { format!("{all}. {tip}") };
            let plain = || egui::Button::new(RichText::new(words).font(theme::bold_font(15.0)).color(if on { theme::TEXT() } else { theme::DIM() })).fill(theme::ELEV2());
            let b = if main { theme::primary_button(words) } else { plain() };
            let resp = ui.add_enabled_ui(on, |ui| ui.put(r, b.corner_radius(theme::r(9)).truncate())).inner;
            let resp = if tip.is_empty() { resp } else { resp.on_hover_text(&tip).on_disabled_hover_text(&tip) };
            resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
        };
        let went = std::cell::Cell::new(r);
        let put = |ui: &mut egui::Ui, words: &str, main: bool, on: bool, tip: &str| {
            went.set(grown(ui.ctx(), r, words, main, most));
            put_in(ui, went.get(), words, main, on, tip)
        };
        match a {
            App::Casino if st.settings.poker_installed => {
                put(ui, "In your channel lists", false, false, "Pyr Casino is under the channels of each of your servers that has it");
            }
            App::Casino => {
                if put(ui, "Get · part of Pyr", true, true, "Puts it in the channel list of each of your servers that has it") {
                    acts.push(Act::InstallPoker(true));
                }
            }
            App::Made(m) => match self.plugins.made.get(&m.id).cloned() {
                None => {
                    if put(ui, &format!("Get · {}", short_size(m.size())), true, true, "") {
                        self.plugins.install_made(m);
                    }
                }
                Some(i) if self.plugins.made_update_for(&i).is_some() => {
                    // (The one that's here opens all the same: after "Not now" to what the new one may do, there was no way into it.)
                    let (new, open) = beside(r);
                    if put_in(ui, new, "Update", true, true, &format!("Version {} is out", m.version())) {
                        self.update_made(&i, m);
                    }
                    if put_in(ui, open, "Open", false, true, &format!("The one you have, {}", i.version())) {
                        acts.push(Act::OpenMade(m.id.clone()));
                    }
                }
                Some(_) => {
                    if put(ui, "Open", false, true, "") {
                        acts.push(Act::OpenMade(m.id.clone()));
                    }
                }
            },
            App::Program(e) => {
                let available = !e.files_for(super::install::os()).is_empty();
                let wine = !available && super::install::through_wine(e);
                match self.plugins.installed.get(&e.id).cloned() {
                    // (Its files are being looked at. With Hearthbound's that's a moment, and with nothing said it was clicked again.)
                    Some(_) if self.plugins.is_beginning(&e.id) => {
                        put(ui, "Opening…", false, false, "");
                    }
                    None if wine && super::wine::find().is_none() => {
                        put(ui, "Needs Wine here", false, false, &format!("It's made for Windows. To play it here, {}.", super::wine::how_to_install()));
                    }
                    None if !available && !wine => {
                        put(ui, if e.linux.is_empty() { "Windows only for now" } else { "Linux only for now" }, false, false, "");
                    }
                    None => {
                        let size: u64 = e.files_for(if wine { "windows" } else { super::install::os() }).iter().map(|f| f.size).sum();
                        let tip = if wine { "Made for Windows: here it plays through Wine, in its own window" } else { "" };
                        if put(ui, &format!("Get · {}", short_size(size)), true, true, tip) {
                            self.plugins.install(e);
                        }
                    }
                    Some(_) if self.ui.program_updates.iter().any(|u| u.id == e.id) => {
                        put(ui, "Closing it to update", false, false, "");
                    }
                    Some(p) if self.plugins.update_for(&p).is_some() => {
                        let open = self.plugins.programs.get(&e.id).is_some();
                        if put(ui, &format!("Update to {}", e.version), true, true, if open { "It's closed for that, and opened again after" } else { "" }) {
                            if open {
                                acts.push(Act::UpdateProgram(e.id.clone()));
                            } else {
                                self.plugins.install(e);
                            }
                        }
                    }
                    Some(_) => {
                        if put(ui, "Open", false, true, "") {
                            acts.push(Act::PluginOpen(e.id.clone()));
                        }
                    }
                }
            }
        }
        went.get()
    }

    /// The rest of what can be done with it.
    fn shelf_menu(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>, a: &App, r: Rect) {
        let resp = ui.interact(r, ui.id().with(("shelf-more", a.key())), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        icons::more(ui.painter(), r.shrink(9.0), if resp.hovered() { theme::TEXT() } else { theme::MUTED() });
        egui::Popup::menu(&resp).show(|ui| {
            crate::menu::style(ui);
            if !matches!(a, App::Casino) && crate::menu::item(ui, icons::info, "Details").clicked() {
                self.plugins.detail = Some(a.key());
                ui.close();
            }
            if !a.author().is_empty() && crate::menu::item(ui, icons::people, format!("More by {}", a.author())).clicked() {
                self.plugins.author = Some(a.author().to_string());
                ui.close();
            }
            let here = match a {
                App::Casino => st.settings.poker_installed,
                App::Program(e) => self.plugins.installed.get(&e.id).is_some(),
                App::Made(m) => self.plugins.made.get(&m.id).is_some(),
            };
            if !here {
                return;
            }
            if matches!(a, App::Casino) {
                if crate::menu::danger_item(ui, icons::trash, "Take it out of my channel lists").clicked() {
                    acts.push(Act::InstallPoker(false));
                    ui.close();
                }
            } else if crate::menu::danger_item(ui, icons::trash, "Remove").clicked() {
                (self.plugins.detail, self.plugins.confirm_remove) = (Some(a.key()), Some(a.key()));
                ui.close();
            }
        });
    }

    fn app_card(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>, a: &App, w: f32) {
        let (r, resp) = ui.allocate_exact_size(vec2(w, CARD_H), Sense::click());
        if !ui.is_rect_visible(r) {
            return;
        }
        let hot = resp.hovered();
        let bg = theme::mix(theme::ELEV(), theme::MAIN(), if hot { 0.1 } else { 0.35 });
        ui.painter().rect_filled(r, theme::r(12), bg);
        let cover = Rect::from_min_size(r.min, vec2(w, COVER_H));
        let round = CornerRadius { nw: 12, ne: 12, sw: 0, se: 0 };
        let (p, ctx) = (ui.painter().clone(), ui.ctx().clone());
        self.cover(&p, &ctx, cover, round, a, false);
        let edge = if hot { theme::mix(theme::LINE(), theme::EMBER(), 0.5) } else { theme::LINE() };
        p.rect_stroke(r, theme::r(12), Stroke::new(1.0f32, edge), StrokeKind::Inside);
        let badge = match a {
            App::Casino => Some(("Built in", Color32::from_black_alpha(170), Color32::WHITE)),
            _ if a.updated() > super::install::now() - NEW_FOR => Some(("New", Color32::from_rgb(0xff, 0xb2, 0x4d), Color32::from_rgb(0x2a, 0x1a, 0x06))),
            _ => None,
        };
        if let Some((words, fill, ink)) = badge {
            let g = p.layout_no_wrap(words.into(), theme::bold_font(12.5), ink);
            let b = Rect::from_min_size(cover.min + vec2(10.0, 10.0), g.size() + vec2(18.0, 9.0));
            p.rect_filled(b, theme::r(6), fill);
            p.galley(b.center() - g.size() / 2.0, g, ink);
        }
        let icon = Rect::from_min_size(pos2(r.left() + 14.0, cover.bottom() - 34.0), Vec2::splat(56.0));
        p.rect_filled(icon.expand(4.0), theme::r(16), bg);
        self.shelf_icon(ui, icon, a);
        // The star.
        let fav = st.settings.library_favorites.iter().any(|f| *f == a.key());
        let s = Rect::from_center_size(pos2(r.right() - 28.0, cover.bottom() + 24.0), Vec2::splat(28.0));
        let star = ui.interact(s, ui.id().with(("shelf-star", a.key())), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let c = if fav {
            theme::OWNER()
        } else if star.hovered() {
            theme::TEXT()
        } else {
            theme::DIM()
        };
        icons::star(&p, s.shrink(4.0), c, fav);
        if star.on_hover_text(if fav { "Take it out of your favorites" } else { "Add it to your favorites" }).clicked() {
            acts.push(Act::ToggleFavorite(a.key()));
        }
        let (x, y, room) = (r.left() + 16.0, cover.bottom(), w - 32.0);
        let name = few_lines(ui, a.name(), theme::bold_font(18.0), theme::TEXT(), room, 1);
        p.galley(pos2(x, y + 48.0 - name.size().y / 2.0), name, theme::TEXT());
        let kind = if a.game() { "Game" } else { "Tool" };
        byline(ui, pos2(x, y + 74.0), &if a.author().is_empty() { kind.to_string() } else { format!("{kind} · {}", a.author()) }, 13.5, theme::MUTED(), is_ours(a.author()), room);
        // (Three lines in Pyr's own letters, and there's room for a fourth: a skin's may be wider.)
        let about = few_lines(ui, a.summary(), theme::font(14.5), theme::BODY(), room, 4);
        p.galley(pos2(x, y + 94.0), about, theme::BODY());
        let b = Rect::from_min_max(pos2(x, r.bottom() - 54.0), pos2(r.right() - 58.0, r.bottom() - 14.0));
        let mut over = on(ui, r, ("shelf-card", a.key()));
        self.shelf_button(&mut over, st, acts, a, b, b.width());
        self.shelf_menu(&mut over, st, acts, a, Rect::from_center_size(pos2(r.right() - 34.0, b.center().y), Vec2::splat(34.0)));
        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() && !matches!(a, App::Casino) {
            self.plugins.detail = Some(a.key());
        }
    }

    /// One across the top, on its own cover.
    fn featured(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>, a: &App) {
        let w = ui.available_width();
        let h = (w * 0.19).clamp(206.0, 270.0);
        let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        let (p, ctx) = (ui.painter().clone(), ui.ctx().clone());
        // (At the right, no bigger than it is: across a very wide window it was drawn two and a half times over, a blur with the top of a house in it.)
        let dark = theme::mix(theme::SIDE(), Color32::BLACK, 0.45);
        let pic = Rect::from_min_max(pos2(r.right() - w.min(FEATURED_WIDE / ctx.pixels_per_point()), r.top()), r.max);
        let (round, across) = (theme::r(16), pic.left() <= r.left() + 1.0);
        if !across {
            p.rect_filled(r, round, dark);
        }
        self.cover(&p, &ctx, pic, if across { round } else { CornerRadius { nw: 0, sw: 0, ..round } }, a, true);
        // (Dark at the left, where the words are.)
        let mut m = egui::Mesh::default();
        let (from, fades) = if across { (r.left() + 16.0, [(0.0, 0.95), (0.36, 0.76), (0.7, 0.0)]) } else { (pic.left(), [(0.0, 1.0), (0.2, 0.8), (0.55, 0.0)]) };
        for (i, (x, k)) in fades.into_iter().enumerate() {
            let x = from + x * (r.right() - from);
            m.colored_vertex(pos2(x, r.top()), dark.gamma_multiply(k));
            m.colored_vertex(pos2(x, r.bottom()), dark.gamma_multiply(k));
            if i > 0 {
                let n = i as u32 * 2;
                m.add_triangle(n - 2, n - 1, n);
                m.add_triangle(n - 1, n, n + 1);
            }
        }
        if across {
            p.rect_filled(Rect::from_min_size(r.min, vec2(16.0, h)), CornerRadius { ne: 0, se: 0, ..round }, dark.gamma_multiply(0.95));
        }
        p.add(m);
        p.rect_stroke(r, theme::r(16), Stroke::new(1.0f32, theme::LINE()), StrokeKind::Inside);
        // (Smaller, and its line in two if it has to be, till there's the room for all of it one under the other.)
        let small = h < 240.0;
        let x = r.left() + 28.0;
        let g = p.layout_no_wrap("Featured".into(), theme::bold_font(13.0), theme::on_ember());
        let b = Rect::from_min_size(pos2(x, r.top() + if small { 18.0 } else { 26.0 }), g.size() + vec2(18.0, 8.0));
        p.rect_filled(b, theme::r(6), theme::EMBER());
        p.galley(b.center() - g.size() / 2.0, g, theme::on_ember());
        let icon = Rect::from_min_size(pos2(x, b.bottom() + if small { 10.0 } else { 16.0 }), Vec2::splat(if small { 52.0 } else { 66.0 }));
        self.shelf_icon(ui, icon, a);
        let light = Color32::from_gray(232);
        p.text(pos2(icon.right() + 18.0, icon.top() + icon.height() * 0.34), Align2::LEFT_CENTER, a.name(), theme::bold_font(if small { 25.0 } else { 31.0 }), Color32::WHITE);
        byline(ui, pos2(icon.right() + 18.0, icon.top() + icon.height() * 0.82), &format!("{} · {}", if a.game() { "Game" } else { "Tool" }, a.author()), 14.5, Color32::from_gray(205), is_ours(a.author()), w * 0.56 - 80.0);
        // (Whole, where a letter's wide or the window's narrow: smaller, rather than cut short.)
        let line = |(size, rows): (f32, usize)| few_lines(ui, LINE, theme::font(size), light, (w * 0.56).min(760.0), rows);
        let about = lines_of(small).iter().copied().map(line).find(|g| !g.elided).unwrap_or_else(|| line((12.5, 2)));
        p.galley(pos2(x, icon.bottom() + if small { 10.0 } else { 16.0 }), about, light);
        let (here, newer) = self.plugins.installed.get(a.id()).map_or((false, false), |p| (true, self.plugins.update_for(p).is_some()));
        let ui = &mut on(ui, r, "featured");
        let mut b = Rect::from_min_size(pos2(x, r.bottom() - if small { 52.0 } else { 70.0 }), vec2(if here && !newer { 126.0 } else { 156.0 }, if small { 38.0 } else { 46.0 }));
        // (Here it's the thing to do, whichever it is.)
        if here && self.plugins.progress(a.id()).is_none() && !newer {
            if ui.put(b, theme::primary_button("Open").corner_radius(theme::r(9))).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                acts.push(Act::PluginOpen(a.id().to_string()));
            }
        } else {
            // ("What's new" goes after it, and both stay on the picture.)
            b = self.shelf_button(ui, st, acts, a, b, r.right() - 28.0 - 150.0 - b.left());
        }
        let n = Rect::from_min_size(pos2(b.right() + 12.0, b.top()), vec2(138.0, b.height()));
        if ui.put(n, egui::Button::new(RichText::new("What's new").font(theme::bold_font(15.0)).color(theme::TEXT())).fill(theme::ELEV2()).corner_radius(theme::r(9))).on_hover_cursor(CursorIcon::PointingHand).clicked() {
            self.plugins.detail = Some(a.key());
        }
    }

    pub(super) fn shelf_apps(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>) {
        let Some(lib) = self.plugins.library.clone() else { return };
        let q = self.plugins.search.trim().to_lowercase();
        let mut all: Vec<App> = vec![App::Casino];
        all.extend(lib.plugins.into_iter().filter(|e| e.kind == Kind::Program && !RETIRED.contains(&e.id.as_str()) && !e.name.eq_ignore_ascii_case("Firelit Poker")).map(App::Program));
        all.extend(lib.made.into_iter().filter(|m| m.what == What::App).map(App::Made));
        let favorites = &st.settings.library_favorites;
        let fav = |a: &App| favorites.iter().any(|f| *f == a.key());
        let everything = self.plugins.show == Show::All && q.is_empty() && self.plugins.author.is_none();
        if everything && let Some(a) = all.iter().find(|a| a.id() == FEATURED).cloned() {
            self.featured(ui, st, acts, &a);
            ui.add_space(20.0);
        }
        self.shelf_chips(ui, st, acts, &[(Show::All, "All"), (Show::Games, "Games"), (Show::Tools, "Tools"), (Show::Favorites, "★  Favorites")]);
        ui.add_space(16.0);
        all.retain(|a| {
            let its = match self.plugins.show {
                Show::Games => a.game(),
                Show::Tools => !a.game(),
                Show::Favorites => fav(a),
                _ => !(everything && a.id() == FEATURED),
            };
            let more = if matches!(a, App::Casino) { "poker hold'em omaha cards slots blackjack craps baccarat bonfire" } else { "" };
            let named = q.is_empty() || format!("{} {} {} {more}", a.name(), a.summary(), a.author()).to_lowercase().contains(&q);
            its && named && self.plugins.author.as_ref().is_none_or(|w| a.author().eq_ignore_ascii_case(w))
        });
        let by_name = |a: &App, b: &App| a.name().to_lowercase().cmp(&b.name().to_lowercase());
        match st.settings.library_sort.as_str() {
            "name" => all.sort_by(by_name),
            "author" => all.sort_by(|a, b| (a.author().is_empty(), a.author().to_lowercase()).cmp(&(b.author().is_empty(), b.author().to_lowercase())).then(by_name(a, b))),
            "newest" => all.sort_by(|a, b| b.updated().cmp(&a.updated()).then(by_name(a, b))),
            _ => all.sort_by(|a, b| (!fav(a)).cmp(&!fav(b)).then(by_name(a, b))),
        }
        if all.is_empty() {
            let none = if self.plugins.show == Show::Favorites && q.is_empty() { "No favorites yet: star one to keep it here." } else { "Nothing here matches that." };
            ui.label(RichText::new(none).color(theme::MUTED()));
            return;
        }
        let width = ui.available_width();
        let cols = ((width + GAP) / (244.0 + GAP)).floor().clamp(1.0, 6.0);
        let w = ((width - GAP * (cols - 1.0)) / cols).min(340.0);
        ui.spacing_mut().item_spacing = Vec2::splat(GAP);
        for row in all.chunks(cols as usize) {
            ui.horizontal(|ui| row.iter().for_each(|a| self.app_card(ui, st, acts, a, w)));
        }
    }

    fn shelf_chips(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>, which: &[(Show, &str)]) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for (show, label) in which {
                if chip(ui, self.plugins.show == *show, label) {
                    self.plugins.show = *show;
                }
            }
            if let Some(a) = self.plugins.author.clone() {
                if chip(ui, true, &format!("by {a}  ✕")) {
                    self.plugins.author = None;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let sort = if st.settings.library_sort.is_empty() { "favorites" } else { st.settings.library_sort.as_str() };
                Self::sort_box(ui, sort, self.plugins.tab == Tab::Plugins, acts);
            });
        });
    }

    // ----- plugins ----------------------------------------------------------------------------------------------------------

    /// Whether it's on, and whether it's here at all.
    fn plug_is(&self, p: &Plug) -> (bool, bool) {
        if p.made.is_some() {
            self.plugins.made.get(&p.id).map_or((false, false), |m| (m.enabled, true))
        } else {
            self.plugins.installed.get(&p.id).map_or((false, false), |i| (i.enabled, true))
        }
    }

    /// Its switch: on, it's here and at work; off, it does nothing.
    fn plug_switch(&mut self, ui: &mut egui::Ui, p: &Plug, at: Rect, salt: &str) {
        if self.plugins.progress(&p.key()).is_some() {
            crate::films::spinner(ui, at.center(), 10.0);
            return;
        }
        let (on, here) = self.plug_is(p);
        let resp = ui.interact(at, ui.id().with((salt, p.key())), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        paint_switch(ui, at, on, resp.hovered(), resp.id.with("switch"));
        let tip = if on {
            "Turn it off"
        } else if here {
            "Turn it on"
        } else {
            "Get it, and turn it on"
        };
        if resp.on_hover_text(tip).clicked() {
            // (What it can do, and what it can't, is beside it as it's switched on.)
            self.plugins.picked = Some(p.key());
            match (&p.made, &p.addon) {
                (Some(_), _) if here => self.plugins.set_made_enabled(&p.id, !on),
                (Some(m), _) => self.plugins.install_made(m),
                (_, Some(_)) if here => self.plugins.set_enabled(&p.id, !on),
                (_, Some(e)) => self.plugins.install(e),
                _ => {}
            }
        }
    }

    /// Whether there's a newer version of it than the one that's here.
    fn plug_newer(&self, p: &Plug) -> bool {
        self.plugins.made.get(&p.id).filter(|_| p.made.is_some()).is_some_and(|m| self.plugins.made_update_for(m).is_some())
            || self.plugins.installed.get(&p.id).filter(|_| p.addon.is_some()).is_some_and(|i| self.plugins.update_for(i).is_some())
    }

    /// `under`: who it's by is under what it changes, instead of beside it.
    fn plug_card(&mut self, ui: &mut egui::Ui, p: &Plug, w: f32, picked: bool, under: bool) -> bool {
        let (r, resp) = ui.allocate_exact_size(vec2(w, 142.0), Sense::click());
        let hot = resp.hovered();
        let painter = ui.painter().clone();
        painter.rect_filled(r, theme::r(12), theme::mix(theme::ELEV(), theme::MAIN(), if hot || picked { 0.1 } else { 0.35 }));
        let edge = if picked {
            Stroke::new(2.0f32, theme::EMBER())
        } else {
            Stroke::new(1.0f32, if hot { theme::mix(theme::LINE(), theme::EMBER(), 0.5) } else { theme::LINE() })
        };
        painter.rect_stroke(r, theme::r(12), edge, StrokeKind::Inside);
        super::places::lit(&painter, Rect::from_min_size(r.min + vec2(18.0, 24.0), vec2(88.0, 54.0)), &p.m.parts());
        let x = r.left() + 124.0;
        let i = Rect::from_center_size(pos2(x + 9.0, r.top() + 30.0), Vec2::splat(18.0));
        self.plug_icon(ui, p, i);
        let room = r.right() - 78.0 - (x + 28.0);
        let name = few_lines(ui, p.m.name.trim(), theme::bold_font(18.0), theme::TEXT(), room, 1);
        painter.galley(pos2(x + 28.0, i.center().y - name.size().y / 2.0), name, theme::TEXT());
        let about = few_lines(ui, &p.m.summary, theme::font(14.5), theme::BODY(), r.right() - 20.0 - x, 2);
        painter.galley(pos2(x, r.top() + 49.0), about, theme::BODY());
        let (y, mut end) = (r.bottom() - if under { 20.0 } else { 26.0 }, r.right() - 16.0);
        if self.plug_newer(p) {
            end = painter.text(pos2(r.right() - 20.0, y), Align2::RIGHT_CENTER, "New version", theme::bold_font(12.5), theme::ONLINE()).left() - 10.0;
        }
        let above = if under { y - 20.0 } else { y };
        let g = few_lines(ui, &p.parts(), theme::font(13.5), theme::EMBER2(), if under { r.right() - 16.0 } else { end } - x, 1);
        let after = x + g.size().x;
        painter.galley(pos2(x, above - g.size().y / 2.0), g, theme::EMBER2());
        let (at, by) = if under { (x, p.who().to_string()) } else { (after, format!(" · {}", p.who())) };
        byline(ui, pos2(at, y), &by, 13.5, theme::MUTED(), is_ours(p.who()), end - at);
        self.plug_switch(ui, p, Rect::from_min_size(pos2(r.right() - 66.0, r.top() + 17.0), vec2(48.0, 27.0)), "plug-card");
        resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
    }

    fn plug_icon(&mut self, ui: &mut egui::Ui, p: &Plug, r: Rect) {
        let (painter, ctx) = (ui.painter().clone(), ui.ctx().clone());
        if self.plugins.icons.contains_key(&p.key()) {
            if p.made.is_some() {
                self.made_icon(&painter, &ctx, r, &p.id);
            } else {
                let mut c = ui.new_child(UiBuilder::new().id_salt(("plug-icon", &p.id, r.width() as u32)).max_rect(r));
                self.plugin_icon(&mut c, &p.id, Kind::Addon, r.width());
            }
            return;
        }
        let (c, u) = (theme::BODY(), |k: &str| p.m.uses(k));
        if pyr_proto::made::ICONS.contains(&p.m.icon.as_str()) {
            crate::studio::little::icon(&painter, r, &p.m.icon, c);
        } else if u("pings") {
            icons::bell(&painter, r, c);
        } else if u("button") {
            icons::plus(&painter, r, c, 2.0);
        } else if u("menu") || u("messages") {
            icons::chat(&painter, r, c);
        } else if u("commands") {
            icons::keyboard(&painter, r, c);
        } else {
            icons::puzzle(&painter, r, c);
        }
    }

    pub(super) fn shelf_plugins(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>) {
        let Some(lib) = self.plugins.library.clone() else { return };
        let of = |p: Part| (Show::Of(p), p.name());
        self.shelf_chips(ui, st, acts, &[(Show::All, "All"), of(Part::Chat), of(Part::MessageBox), of(Part::Channels), of(Part::Side), of(Part::Pings)]);
        ui.add_space(16.0);
        let q = self.plugins.search.trim().to_lowercase();
        let mut all: Vec<Plug> = lib.made.iter().filter(|m| m.what == What::Plugin).map(Plug::of_made).chain(lib.plugins.iter().filter(|e| e.kind == Kind::Addon).map(Plug::of_addon)).collect();
        all.retain(|p| {
            let its = if let Show::Of(part) = self.plugins.show { p.m.parts().contains(&part) } else { true };
            let named = q.is_empty() || format!("{} {} {} {}", p.m.name, p.m.summary, p.m.author, p.parts()).to_lowercase().contains(&q);
            its && named && self.plugins.author.as_ref().is_none_or(|w| p.m.author.trim().eq_ignore_ascii_case(w))
        });
        let by_name = |a: &Plug, b: &Plug| a.m.name.to_lowercase().cmp(&b.m.name.to_lowercase());
        let mut then = std::mem::take(&mut self.plugins.on_then);
        then.shown(ui.ctx().cumulative_pass_nr(), || all.iter().filter(|p| self.plug_is(p).0).map(Plug::key).collect());
        match st.settings.library_sort.as_str() {
            "name" => all.sort_by(by_name),
            "author" => all.sort_by(|a, b| a.m.author.to_lowercase().cmp(&b.m.author.to_lowercase()).then(by_name(a, b))),
            "newest" => all.sort_by(|a, b| b.updated.cmp(&a.updated).then(by_name(a, b))),
            _ => all.sort_by(|a, b| (!then.on.contains(&a.key())).cmp(&!then.on.contains(&b.key())).then(by_name(a, b))),
        }
        self.plugins.on_then = then;
        if all.is_empty() {
            let none = if q.is_empty() && self.plugins.show == Show::All { "There are none yet. Make the first, in the Studio." } else { "Nothing here matches that." };
            ui.label(RichText::new(none).color(theme::MUTED()));
            return;
        }
        let whole = ui.available_rect_before_wrap();
        let side = if whole.width() > 860.0 { (whole.width() * 0.3).clamp(300.0, 440.0) } else { 0.0 };
        let left = whole.width() - side - if side > 0.0 { 20.0 } else { 0.0 };
        let cols = if left > 780.0 { 2 } else { 1 };
        let w = (left - GAP * (cols as f32 - 1.0)) / cols as f32;
        let picked = self.plugins.picked.clone().filter(|k| all.iter().any(|p| p.key() == *k)).or_else(|| (side > 0.0).then(|| all[0].key()));
        let is = |p: &Plug| picked.as_deref() == Some(p.key().as_str());
        // (Who each is by goes beside what it changes. Where one's got no room for both, it's under it, on every card: some had it and some hadn't.)
        let line = |p: &Plug| few_lines(ui, &format!("{} · {}", p.parts(), p.who()), theme::font(13.5), theme::MUTED(), f32::INFINITY, 1).size().x + if is_ours(p.who()) { 22.0 } else { 0.0 };
        let under = all.iter().any(|p| line(p) > w - 140.0 - if self.plug_newer(p) { 96.0 } else { 0.0 });
        let tall = whole.height().max(100.0);
        let mut list = ui.new_child(UiBuilder::new().id_salt("plug-list").max_rect(Rect::from_min_size(whole.min, vec2(left, tall))).layout(Layout::top_down(Align::Min)));
        list.spacing_mut().item_spacing = Vec2::splat(GAP);
        for row in all.chunks(cols) {
            list.horizontal(|ui| {
                for p in row {
                    if self.plug_card(ui, p, w, is(p), under) {
                        self.plugins.picked = Some(p.key());
                    }
                }
            });
            // (No room beside them: what it can do is under the one that's picked.)
            if side == 0.0 && let Some(p) = row.iter().find(|p| is(p)) {
                self.plug_detail(&mut list, p, acts);
            }
        }
        let mut used = list.min_rect();
        if side > 0.0 && let Some(p) = all.iter().find(|p| is(p)) {
            let at = Rect::from_min_size(pos2(whole.right() - side, whole.top()), vec2(side, tall));
            self.plugins.beside = Some((ui.ctx().cumulative_pass_nr(), at.left()));
            let mut beside = ui.new_child(UiBuilder::new().id_salt("plug-detail").max_rect(at).layout(Layout::top_down(Align::Min)));
            self.plug_detail(&mut beside, p, acts);
            used = used.union(beside.min_rect());
        }
        ui.allocate_rect(used, Sense::hover());
    }

    /// What it is, what it adds, and what it can and can't do.
    fn plug_detail(&mut self, ui: &mut egui::Ui, p: &Plug, acts: &mut Vec<Act>) {
        egui::Frame::new().fill(theme::mix(theme::ELEV(), theme::MAIN(), 0.35)).stroke(Stroke::new(1.0f32, theme::LINE())).corner_radius(theme::r(12)).inner_margin(20.0).show(ui, |ui| {
            let w = ui.available_width();
            ui.set_width(w);
            ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
            let painter = ui.painter().clone();
            let (r, _) = ui.allocate_exact_size(vec2(w, 34.0), Sense::hover());
            self.plug_icon(ui, p, Rect::from_center_size(pos2(r.left() + 14.0, r.center().y), Vec2::splat(26.0)));
            let name = few_lines(ui, p.m.name.trim(), theme::bold_font(23.0), theme::TEXT(), w - 104.0, 1);
            painter.galley(pos2(r.left() + 40.0, r.center().y - name.size().y / 2.0), name, theme::TEXT());
            self.plug_switch(ui, p, Rect::from_min_size(pos2(r.right() - 50.0, r.center().y - 14.0), vec2(50.0, 28.0)), "plug-detail");
            let (r, _) = ui.allocate_exact_size(vec2(w, 24.0), Sense::hover());
            let who = if p.m.author.trim().is_empty() { "Someone" } else { p.m.author.trim() };
            let version = painter.text(r.right_center(), Align2::RIGHT_CENTER, format!("Version {}", p.m.version), theme::font(13.5), theme::DIM());
            byline(ui, r.left_center(), who, 14.0, theme::MUTED(), is_ours(who), version.left() - 12.0 - r.left());
            ui.add_space(4.0);
            // (Twice as wide as it's high, and no bigger than it needs to be under a plugin in a narrow window.)
            let wide = w.min(460.0);
            let (pic, _) = ui.allocate_exact_size(vec2(wide, wide * 0.5), Sense::hover());
            if !self.plug_cover(&painter, p, pic) {
                painter.rect_filled(pic, theme::r(10), theme::mix(theme::SIDE(), Color32::BLACK, 0.18));
                let h = pic.height() - 40.0;
                super::places::lit(&painter, Rect::from_center_size(pic.center(), vec2((h * 1.62).min(wide - 40.0), h)), &p.m.parts());
            }
            ui.label(RichText::new("Lit up: what it adds to Pyr").font(theme::font(14.0)).color(theme::EMBER2()));
            ui.add(egui::Label::new(RichText::new(&p.m.summary).color(theme::BODY())).wrap());
            let (can, cant) = p.m.says(What::Plugin);
            let cant: Vec<String> = cant.into_iter().map(String::from).collect();
            ui.add_space(8.0);
            said(ui, "It can", &can, true);
            ui.add_space(8.0);
            said(ui, "It can't", &cant, false);
            if let Some(e) = self.plugins.broken.get(&p.key()) {
                ui.add_space(6.0);
                ui.add(egui::Label::new(RichText::new(format!("It isn't running: {e}")).color(theme::LIVE())).wrap());
            }
            if self.plug_is(p).1 {
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| self.plug_buttons(ui, p, acts));
            }
            if !p.review.is_empty() {
                ui.add_space(6.0);
                ui.add(egui::Label::new(RichText::new(&p.review).font(theme::font(13.0)).color(theme::DIM())).wrap());
            }
        });
    }

    /// A picture of it at work, if it has one.
    fn plug_cover(&mut self, painter: &egui::Painter, p: &Plug, r: Rect) -> bool {
        let (ctx, side) = (painter.ctx().clone(), super::ui::picture_side(painter.ctx(), r.size()));
        let ours = PLUGINS.iter().find(|o| o.0 == p.id && p.addon.is_some()).map(|o| pyr_engine::files::Kept::from(std::sync::Arc::new(o.1.to_vec())));
        let its = self.plugins.icons.get(&format!("cover:{}", p.id)).filter(|_| p.made.is_some()).map(|h| (h.sha256.clone(), h.for_side(side)));
        let (sha, its) = its.unzip();
        let key = format!("plug-cover:{}:{}:{side}", p.key(), sha.unwrap_or_default());
        let Some((tex, size)) = ours.or(its).and_then(|b| self.images.get(&ctx, &key, Some(b), side).frame(0.0)) else { return false };
        painter.add(egui::epaint::RectShape::filled(r, theme::r(10), Color32::WHITE).with_texture(tex, cover_uv(size, r.size())));
        true
    }

    fn plug_buttons(&mut self, ui: &mut egui::Ui, p: &Plug, acts: &mut Vec<Act>) {
        let name = p.m.name.trim();
        if self.plugins.confirm_remove.as_deref() == Some(p.key().as_str()) {
            ui.label(RichText::new(format!("Remove {name} and what it saved from this PC?")).color(theme::TEXT()));
            return self.sure_to_remove(ui, &p.key(), name, acts);
        }
        if self.plug_newer(p) && self.plugins.progress(&p.key()).is_none() && ui.add(theme::primary_button(&format!("Update to {}", p.m.version)).min_size(vec2(120.0, 32.0))).clicked() {
            match (&p.made, &p.addon) {
                // (Asked about first if it can do more than the one that's here.)
                (Some(m), _) => match self.plugins.made.get(&m.id).cloned() {
                    Some(was) => self.update_made(&was, m),
                    None => self.plugins.install_made(m),
                },
                (_, Some(e)) => self.plugins.install(e),
                _ => {}
            }
        }
        if p.addon.is_some() && self.plugins.addons.contains_key(&p.id) && ui.button("Open its panel").clicked() {
            acts.push(Act::AddonPanel(p.id.clone()));
        }
        let window = p.made.is_some() && self.plugins.scripts.get(&p.id).is_some_and(|o| o.panel_at("window"));
        if window && ui.button("Open its window").clicked() && !self.plugins.scripts.windows.contains(&p.id) {
            self.plugins.scripts.windows.push(p.id.clone());
        }
        if ui.button("Remove").on_hover_text("Takes it off this PC, and what it kept here").clicked() {
            self.plugins.confirm_remove = Some(p.key());
        }
    }

    /// The two answers to whether something's to be removed, with all it has saved: there's no way back from that, so it isn't done at the first press.
    fn sure_to_remove(&mut self, ui: &mut egui::Ui, key: &str, name: &str, acts: &mut Vec<Act>) {
        let yes = ui.add(theme::danger_button("Remove")).clicked();
        let no = ui.button("Keep it").clicked();
        if yes {
            let r = match key.strip_prefix(MADE) {
                Some(id) => {
                    self.close_made(id);
                    self.plugins.uninstall_made(id);
                    Ok(())
                }
                None => self.plugins.uninstall(key),
            };
            acts.push(match r {
                Ok(()) => Act::Toast(format!("{name} was removed."), false),
                Err(e) => Act::Toast(format!("Couldn't remove {name}: {e}"), true),
            });
        }
        if yes || no {
            self.plugins.confirm_remove = None;
        }
    }

    // ----- an app made in the Studio, on a page of its own ------------------------------------------------------------------

    pub(super) fn made_detail(&mut self, ui: &mut egui::Ui, st: &AppState, id: &str, acts: &mut Vec<Act>) {
        let Some(m) = self.plugins.library.as_ref().and_then(|l| l.find_made(id)).cloned() else {
            self.plugins.detail = None;
            return;
        };
        let a = App::Made(m.clone());
        ui.set_max_width(860.0);
        if ui.add(egui::Button::new(RichText::new("← All apps").color(theme::LINK())).frame(false)).clicked() {
            self.plugins.detail = None;
        }
        ui.add_space(10.0);
        let w = ui.available_width();
        let (p, ctx) = (ui.painter().clone(), ui.ctx().clone());
        let (r, _) = ui.allocate_exact_size(vec2(w, (w * 0.3).min(240.0)), Sense::hover());
        self.cover(&p, &ctx, r, theme::r(14), &a, true);
        ui.add_space(14.0);
        let (r, _) = ui.allocate_exact_size(vec2(w, 60.0), Sense::hover());
        self.shelf_icon(ui, Rect::from_min_size(r.min, Vec2::splat(60.0)), &a);
        let room = w - 76.0 - 170.0 - 16.0;
        let name = few_lines(ui, m.name(), theme::bold_font(25.0), theme::TEXT(), room, 1);
        p.galley(pos2(r.left() + 76.0, r.top() + 18.0 - name.size().y / 2.0), name, theme::TEXT());
        let who = if a.author().is_empty() { "someone" } else { a.author() };
        byline(ui, pos2(r.left() + 76.0, r.top() + 46.0), &format!("{} · version {} · {who}", if a.game() { "Game" } else { "Tool" }, m.version()), 14.0, theme::MUTED(), is_ours(who), room);
        self.shelf_button(&mut on(ui, r, "made-button"), st, acts, &a, Rect::from_min_size(pos2(r.right() - 170.0, r.center().y - 21.0), vec2(170.0, 42.0)), 170.0);
        ui.add_space(16.0);
        ui.add(egui::Label::new(RichText::new(&m.manifest.summary).font(theme::bold_font(16.0)).color(theme::TEXT())).wrap());
        if !m.description.is_empty() {
            ui.add_space(6.0);
            ui.add(egui::Label::new(RichText::new(&m.description).color(theme::BODY())).wrap());
        }
        let (mut can, cant) = m.manifest.says(What::App);
        if can.is_empty() {
            can.push("Run in a page of its own, inside Pyr".into());
        }
        let cant: Vec<String> = cant.into_iter().map(String::from).collect();
        ui.add_space(16.0);
        ui.columns(2, |c| {
            said(&mut c[0], "It can", &can, true);
            said(&mut c[1], "It can't", &cant, false);
        });
        if !m.review.is_empty() {
            ui.add_space(14.0);
            ui.add(egui::Label::new(RichText::new(&m.review).font(theme::font(13.5)).color(theme::DIM())).wrap());
        }
        let key = a.key();
        if self.plugins.made.get(id).is_none() {
            return;
        }
        ui.add_space(18.0);
        if self.plugins.confirm_remove.as_deref() != Some(key.as_str()) {
            if ui.button("Remove").clicked() {
                self.plugins.confirm_remove = Some(key);
            }
            return;
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("Remove {} and what it saved from this PC?", m.name())).color(theme::TEXT()));
            self.sure_to_remove(ui, &key, m.name(), acts);
        });
    }

    /// Its newer version in its place: at once if it does what this one does, and asked about first if it can do more. One that's open goes on till the new one's
    /// here, and that's open then.
    fn update_made(&mut self, m: &super::made::Made, e: &MadeEntry) {
        if super::Plugins::more_in(m, e).is_empty() {
            self.plugins.install_made(e);
        } else {
            self.plugins.wants_more = Some(m.id.clone());
        }
    }

    /// That question: what it could do that it can't now.
    pub(super) fn box_more(&mut self, ctx: &egui::Context) {
        let Some(id) = self.plugins.wants_more.clone() else { return };
        let its = self.plugins.made.get(&id).cloned().and_then(|m| self.plugins.made_update_for(&m).cloned().map(|e| (m, e)));
        let Some((m, e)) = its else {
            self.plugins.wants_more = None;
            return;
        };
        let more = super::Plugins::more_in(&m, &e);
        let (mut go, mut close) = (false, false);
        let resp = egui::Modal::new(egui::Id::new("made-wants-more")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.label(RichText::new(format!("{} {} can do more", m.name(), e.version())).font(theme::bold_font(19.0)).color(theme::TEXT()));
            ui.add_space(4.0);
            ui.label(RichText::new(format!("Than {}, the one you have. Update it if that's all right with you.", m.version())).color(theme::MUTED()));
            ui.add_space(12.0);
            said(ui, "It could then also", &more, true);
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                go = ui.add(theme::primary_button("Update").min_size(vec2(104.0, 36.0))).clicked();
                close = ui.button("Not now").clicked();
            });
        });
        if go {
            self.plugins.install_made(&e);
        }
        if go || close || resp.should_close() {
            self.plugins.wants_more = None;
        }
    }

    /// The Installed page: the casino, what's made in the Studio, and programs and add-ons in Rust, each in a row that's like the others.
    pub(super) fn installed_list(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>) {
        // (An add-on from a file, and what somebody's handed me: there's no other place to stop them.)
        if let Some(tried) = self.plugins.tried.clone().filter(|t| self.plugins.addons.contains_key(t)) {
            let name = self.plugins.addons[&tried].info.name.clone();
            let mut row = Row::new(ui, "tried", true, &format!("Trying {name}"), "", ("From a file, until Pyr closes. Nobody has reviewed it, but it runs in the same sandbox as any add-on.", theme::MUTED()), 220.0);
            icons::puzzle(ui.painter(), row.icon.shrink(8.0), theme::EMBER2());
            if row.end.button("Stop").clicked() {
                self.plugins.addons.remove(&tried);
                self.plugins.panels.retain(|p| p.id != tried);
                self.plugins.tried = None;
            }
            if row.end.button("Open panel").clicked() {
                acts.push(Act::AddonPanel(tried));
            }
        }
        if let Some(name) = self.plugins.scripts.get(super::TRYING).map(|o| o.name().to_string()) {
            let mut row = Row::new(ui, "trying", true, &format!("Trying {name}"), "", ("Somebody sent it to you. It's gone when Pyr closes, or when you stop it.", theme::MUTED()), 120.0);
            icons::puzzle(ui.painter(), row.icon.shrink(8.0), theme::EMBER2());
            if row.end.button("Stop").clicked() {
                self.plugins.scripts.turn_off(super::TRYING);
                acts.push(Act::Toast(format!("{name} has stopped."), false));
            }
        }
        for project in self.plugins.own.clone() {
            let id = format!("{}{project}", super::OWN);
            let (name, icon) = self.plugins.scripts.get(&id).map_or((project.clone(), String::new()), |o| (o.name().to_string(), o.manifest.icon.clone()));
            let broken = self.plugins.broken.get(&id).cloned();
            let (words, c) = match &broken {
                Some(e) if e.starts_with(super::NOT_STARTED) => (e.clone(), theme::LIVE()),
                Some(e) => (format!("As it is now it doesn't start: {e}"), theme::LIVE()),
                None => ("You're making it in the Studio. It's on in this Pyr alone.".to_string(), theme::MUTED()),
            };
            let mut row = Row::new(ui, &id, false, &name, "Plugin · yours", (&words, c), 160.0);
            ui.painter().rect_filled(row.icon, theme::r(9), theme::ELEV2());
            crate::studio::little::its_icon(ui.painter(), row.icon.shrink(10.0), What::Plugin, &icon, theme::EMBER2());
            if row.end.add(egui::Button::new("Open").min_size(vec2(72.0, 30.0))).on_hover_text("In the Studio").clicked() {
                self.plugins.tab = Tab::Studio;
                if self.studio.stage.as_ref().is_none_or(|s| s.now().project.id != project) {
                    let ctx = ui.ctx().clone();
                    self.studio.open(&ctx, &project);
                }
            }
            let (sw, resp) = row.end.allocate_exact_size(vec2(44.0, 25.0), Sense::click());
            paint_switch(&row.end, sw, true, resp.hovered(), resp.id.with("switch"));
            if resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Turn it off. It stays in the Studio").clicked() {
                self.plugins.set_own(&project, false, false);
            }
        }
        if st.settings.poker_installed {
            let mut row = Row::new(ui, "casino", false, "Pyr Casino", "Game · part of Pyr", ("In the channel list of each of your servers that has it.", theme::MUTED()), 110.0);
            ui.painter().rect_filled(row.icon, theme::r(9), theme::ELEV2());
            crate::poker::mark::icon(ui.painter(), row.icon.center(), 24.0, theme::EMBER2());
            if row.end.button("Remove").on_hover_text("Takes it out of your channel lists (your chips stay)").clicked() {
                acts.push(Act::InstallPoker(false));
            }
        }
        for m in self.plugins.made.made.clone() {
            self.made_row(ui, &m, acts);
        }
        for p in self.plugins.installed.plugins.clone() {
            let e = self.plugins.library.as_ref().and_then(|l| l.find(&p.id)).cloned();
            let going = self.plugins.confirm_remove.as_deref() == Some(p.id.as_str());
            let (words, c) = match (self.plugins.listed(&p.id), self.plugins.broken.get(&p.id), self.plugins.update_for(&p)) {
                _ if going => (SURE.to_string(), theme::TEXT()),
                (Some(false), ..) => ("No longer in the Pyr Library: remove it.".to_string(), theme::LIVE()),
                (_, Some(why), _) => (format!("Stopped: {why}"), theme::LIVE()),
                (.., Some(e)) => (format!("Version {} is out.", e.version), theme::ONLINE()),
                _ => (e.as_ref().map(|e| e.summary.clone()).unwrap_or_default(), theme::MUTED()),
            };
            let what = format!("{} · {}", if p.kind == Kind::Program { "App" } else { "Plugin" }, p.version);
            let mut row = Row::new(ui, &p.id, false, &p.name, &what, (&words, c), if going { 220.0 } else { 440.0 });
            self.plugin_icon(&mut ui.new_child(UiBuilder::new().id_salt(("here-icon", &p.id)).max_rect(row.icon)), &p.id, p.kind, row.icon.width());
            let end = &mut row.end;
            if going {
                self.sure_to_remove(end, &p.id, &p.name, acts);
                continue;
            }
            if end.button("Remove").clicked() {
                self.plugins.confirm_remove = Some(p.id.clone());
            }
            if let Some(e) = &e {
                if end.button("Details").clicked() {
                    (self.plugins.tab, self.plugins.detail) = (Tab::Library, Some(p.id.clone()));
                }
                self.plugin_action(end, e, acts);
            } else if p.kind == Kind::Program && self.plugins.library.is_none() && end.button("Open").clicked() {
                acts.push(Act::PluginOpen(p.id.clone()));
            }
            if p.kind == Kind::Addon {
                let (sw, resp) = end.allocate_exact_size(vec2(44.0, 25.0), Sense::click());
                paint_switch(end, sw, p.enabled, resp.hovered(), resp.id.with("switch"));
                if resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(if p.enabled { "Off: its commands and panel go away (nothing is removed)" } else { "Turn it on" }).clicked() {
                    self.plugins.set_enabled(&p.id, !p.enabled);
                }
            }
        }
        if !st.settings.poker_installed && self.plugins.made.made.is_empty() && self.plugins.installed.plugins.is_empty() && self.plugins.own.is_empty() && self.plugins.scripts.get(super::TRYING).is_none() {
            ui.label(RichText::new("No apps installed yet. Have a look in the Library.").color(theme::MUTED()));
        }
    }

    fn made_row(&mut self, ui: &mut egui::Ui, m: &super::made::Made, acts: &mut Vec<Act>) {
        let key = format!("{MADE}{}", m.id);
        let newer = self.plugins.made_update_for(m).cloned();
        let going = self.plugins.confirm_remove.as_deref() == Some(key.as_str());
        let (words, c) = match (self.plugins.made_listed(&m.id), self.plugins.broken.get(&key), &newer) {
            _ if going => (SURE.to_string(), theme::TEXT()),
            (Some(false), ..) => ("No longer in the Pyr Library: remove it.".to_string(), theme::LIVE()),
            (_, Some(e), _) => (format!("It isn't running: {e}"), theme::LIVE()),
            (.., Some(e)) => (format!("Version {} is out.", e.version()), theme::ONLINE()),
            _ => (m.manifest.summary.clone(), theme::MUTED()),
        };
        let what = format!("{} · {}", if m.what == What::App { "App" } else { "Plugin" }, m.version());
        let broken = self.plugins.broken.contains_key(&key) && self.plugins.library.as_ref().is_some_and(|l| l.find_made(&m.id).is_some());
        let mut row = Row::new(ui, &key, false, m.name(), &what, (&words, c), if newer.is_some() || broken { 320.0 } else { 230.0 });
        self.made_icon(&ui.painter().clone(), &ui.ctx().clone(), row.icon, &m.id);
        let end = &mut row.end;
        if going {
            return self.sure_to_remove(end, &key, m.name(), acts);
        }
        if end.button("Remove").clicked() {
            self.plugins.confirm_remove = Some(key.clone());
        }
        if let Some((done, total)) = self.plugins.progress(&key) {
            end.add(egui::ProgressBar::new(done as f32 / total.max(1) as f32).desired_width(120.0).show_percentage());
            return;
        }
        if let Some(e) = newer {
            if end.add(theme::primary_button("Update").min_size(vec2(78.0, 30.0))).clicked() {
                self.update_made(m, &e);
            }
        } else if broken && end.button("Get it again").on_hover_text("What it saved stays").clicked() {
            self.plugins.again_made(&m.id);
        }
        // (The one that's here goes on as it is, whatever there is beside it.)
        if m.what == What::App {
            if end.add(egui::Button::new("Open").min_size(vec2(72.0, 30.0))).clicked() {
                acts.push(Act::OpenMade(m.id.clone()));
            }
        } else {
            let (sw, resp) = end.allocate_exact_size(vec2(44.0, 25.0), Sense::click());
            paint_switch(end, sw, m.enabled, resp.hovered(), resp.id.with("switch"));
            if resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(if m.enabled { "Turn it off" } else { "Turn it on" }).clicked() {
                self.plugins.set_made_enabled(&m.id, !m.enabled);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Update and Open beside each other: both inside the one place there was, on a card and on a page, and neither over the other.
    #[test]
    fn whats_here_opens_with_a_newer_one_out() {
        for w in [120.0, 168.0, 206.0, 320.0] {
            let r = Rect::from_min_size(pos2(10.0, 20.0), vec2(w, 40.0));
            let (new, open) = beside(r);
            assert!(r.contains_rect(new) && r.contains_rect(open) && new.right() < open.left(), "{w}: {new:?} {open:?}");
            assert!(new.width() > 55.0 && open.width() > 50.0, "{w}: {new:?} {open:?}");
        }
    }

    /// (Dec 26, his picture: the button across the top said "Update to 0…".) Whatever a button here has to say, all of it's there: it's as wide as its words,
    /// and where there isn't the room, it says less, and what it says is whole.
    #[test]
    fn a_button_says_all_of_it() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut seen = 0;
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let pad = 2.0 * ui.spacing().button_padding.x;
                for words in ["Update to 0.24.1", "Update to 0.24.10", "Update to 10.124.110", "Get · 1007 MB", "Closing it to update", "Windows only for now", "Needs Wine here", "Open"] {
                    // (The narrowest the picture across the top gets is about 420 wide: 214 for this one, with What's new beside it.)
                    let b = grown(ctx, Rect::from_min_size(pos2(28.0, 100.0), vec2(156.0, 46.0)), words, true, 214.0);
                    assert!(b.width() <= 214.0 && b.width() >= 156.0, "{words}: {b:?}");
                    assert_eq!(whole(ctx, words, true, b.width() - pad), words, "across the top: {b:?}");
                    for room in [70.0, 96.0, 130.0, 154.0, 200.0] {
                        let says = whole(ctx, words, true, room);
                        let cut = words_wide(ctx, says, true) > room;
                        assert!(says == words || words.starts_with(says) && !says.contains("0."), "{words} in {room}: {says}");
                        assert!(!cut || !words.starts_with("Update"), "{words} in {room}: {says}");
                        seen += 1;
                    }
                }
            });
        });
        assert!(seen >= 40, "{seen}");
    }

    /// The line across the top is whole from a window of 900 on, in letters no smaller than the cards', and what's under it is under it: its buttons were over it in some windows, and in others it was cut.
    #[test]
    fn the_line_across_the_top_is_whole() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                for w in (760..2_600).step_by(20).map(|w| w as f32) {
                    let h = (w * 0.19).clamp(206.0, 270.0);
                    let small = h < 240.0;
                    let g = lines_of(small).iter().map(|(size, rows)| few_lines(ui, LINE, theme::font(*size), Color32::WHITE, (w * 0.56).min(760.0), *rows)).find(|g| !g.elided).unwrap_or_else(|| panic!("{w}: it's cut"));
                    // (Where it begins, as it's drawn: under the picture, that's under what's said over it.)
                    let badge = 8.0 + 16.0;
                    let from = if small { 18.0 + badge + 10.0 + 52.0 + 10.0 } else { 26.0 + badge + 16.0 + 66.0 + 16.0 };
                    let buttons = h - if small { 52.0 } else { 70.0 };
                    assert!(from + g.size().y <= buttons + 1.0, "{w}: it ends at {}, and the buttons begin at {buttons}", from + g.size().y);
                }
            });
        });
        assert!(SAID.iter().all(|(id, words)| OURS_MADE.contains(id) && words.chars().count() <= 110));
    }

    const OURS_MADE: &[&str] = &["trivia-night"];

    /// The one across the top is drawn as big as its picture is, so it's as big as it's said to be; and the cards' are bigger than a card shows them.
    #[test]
    fn covers_are_as_big_as_they_re_drawn() {
        for (id, _, bytes) in OURS {
            let (w, h) = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().unwrap().into_dimensions().unwrap();
            if *id == FEATURED {
                assert!(w as f32 >= FEATURED_WIDE && h >= 405, "{id}: {w} x {h}");
            } else {
                assert!(w >= 640 && h >= 320, "{id}: {w} x {h}");
            }
        }
    }

    /// Switched on, a plugin stays under the mouse; it's among the first the next time the page comes up.
    #[test]
    fn whats_switched_on_stays_where_it_is_while_the_page_is_up() {
        let of = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<std::collections::HashSet<_>>();
        let mut then = OnThen::default();
        then.shown(100, || of(&["dice"]));
        for pass in 101..140 {
            then.shown(pass, || of(&["dice", "polls"]));
        }
        assert_eq!(then.on, of(&["dice"]));
        // (Another page was up for a while.)
        then.shown(170, || of(&["dice", "polls"]));
        assert_eq!(then.on, of(&["dice", "polls"]));
    }
}
