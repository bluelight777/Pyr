//! Right-click menus, all alike (like Discord's): roomy rows that light up in the accent color
//! under the pointer, red ones for what can't be undone, checks on the right, and small
//! headings. Every menu calls `style` first; its rows are ordinary buttons after that.

use eframe::egui::{self, Align2, Color32, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

use crate::theme;

/// A menu's rows, from here on: their size, and lit in the accent color under the pointer.
pub fn style(ui: &mut egui::Ui) {
    let accent = theme::EMBER();
    let on_accent = theme::on_ember();
    let s = ui.style_mut();
    s.spacing.button_padding = vec2(10.0, 4.0);
    s.spacing.interact_size.y = 30.0;
    s.spacing.item_spacing = vec2(8.0, 2.0);
    s.spacing.slider_width = 180.0;
    s.spacing.menu_spacing = 4.0;
    let w = &mut s.visuals.widgets;
    for v in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        v.corner_radius = crate::theme::r(6);
        v.bg_stroke = Stroke::NONE;
        v.expansion = 0.0;
    }
    w.hovered.weak_bg_fill = accent;
    w.hovered.bg_fill = accent;
    w.hovered.fg_stroke = Stroke::new(1.5f32, on_accent);
    w.active.weak_bg_fill = theme::mix(accent, Color32::BLACK, 0.15);
    w.active.bg_fill = w.active.weak_bg_fill;
    w.active.fg_stroke = Stroke::new(1.5f32, on_accent);
    // (A submenu that's open stays lit, a little less.)
    w.open.weak_bg_fill = theme::mix(accent, theme::SIDE(), 0.45);
    w.open.bg_fill = w.open.weak_bg_fill;
    w.open.fg_stroke = Stroke::new(1.5f32, theme::TEXT());
    s.visuals.selection.bg_fill = theme::mix(accent, theme::SIDE(), 0.55);
    s.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0f32, theme::LINE());
    ui.set_min_width(210.0);
}

/// A row that puts a word in: written as it will be, in the letters messages are typed in. (Not in bold: a
/// skin's bold is what its titles are in, and some have capitals only. And never `RichText::strong` in a menu:
/// its color is a pressed button's words', which here are dark, for the accent color behind them. The
/// corrections of a misspelled word were written so, dark on dark, till 0.16.26: nobody could see there were
/// any.)
pub fn word(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(egui::Button::new(egui::RichText::new(text).font(theme::font(14.0))))
}

/// A row's picture (icons.rs), drawn in the square it's given.
pub type Icon = fn(&egui::Painter, Rect, Color32);

/// The room at a row's left for its picture, and the picture's side.
const SLOT: f32 = 24.0;
const ICON: f32 = 18.0;

/// What a row with a picture says: room for the picture, then the words.
fn pictured<'a>(text: impl Into<String>) -> (egui::Atom<'a>, String) {
    (egui::Atom::custom(egui::Id::new("menu-icon"), vec2(SLOT, ICON)), text.into())
}

/// Puts the picture in the room left for it, in the words' color while they're lit, else in `rest`.
fn picture(ui: &egui::Ui, resp: &egui::Response, icon: Icon, rest: Color32) {
    let lit = resp.hovered() || resp.is_pointer_button_down_on();
    let c = if lit { ui.style().interact(resp).fg_stroke.color } else { rest };
    icon(ui.painter(), slot(resp.rect), c);
}

fn slot(row: Rect) -> Rect {
    Rect::from_center_size(pos2(row.left() + 10.0 + ICON / 2.0, row.center().y), vec2(ICON, ICON))
}

/// A row with a picture at its left, as Discord's have.
pub fn item(ui: &mut egui::Ui, icon: Icon, text: impl Into<String>) -> egui::Response {
    let resp = ui.add(egui::Button::new(pictured(text)));
    picture(ui, &resp, icon, theme::MUTED());
    resp
}

/// The same, with the keys that do it at its right.
pub fn item_keys(ui: &mut egui::Ui, icon: Icon, text: &str, keys: &str) -> egui::Response {
    let resp = ui.add(egui::Button::new(pictured(text)).shortcut_text(keys));
    picture(ui, &resp, icon, theme::MUTED());
    resp
}

/// A row with a picture that opens a menu beside it.
pub fn sub<R>(ui: &mut egui::Ui, icon: Icon, text: impl Into<String>, rows: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<Option<R>> {
    let out = ui.menu_button(pictured(text), rows);
    picture(ui, &out.response, icon, if out.inner.is_some() { theme::TEXT() } else { theme::MUTED() });
    out
}

/// A row for what can't be undone (delete, kick, leave): red, and red all over under the
/// pointer.
pub fn danger(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    red(ui, |ui| ui.add(egui::Button::new(text.into())))
}

/// The same, with a picture.
pub fn danger_item(ui: &mut egui::Ui, icon: Icon, text: impl Into<String>) -> egui::Response {
    red(ui, |ui| {
        let resp = ui.add(egui::Button::new(pictured(text)));
        picture(ui, &resp, icon, theme::LIVE());
        resp
    })
}

fn red(ui: &mut egui::Ui, row: impl FnOnce(&mut egui::Ui) -> egui::Response) -> egui::Response {
    ui.scope(|ui| {
        let w = &mut ui.style_mut().visuals.widgets;
        w.inactive.fg_stroke = Stroke::new(1.5f32, theme::LIVE());
        w.hovered.weak_bg_fill = theme::LIVE();
        w.hovered.bg_fill = theme::LIVE();
        w.hovered.fg_stroke = Stroke::new(1.5f32, Color32::WHITE);
        w.active.weak_bg_fill = theme::mix(theme::LIVE(), Color32::BLACK, 0.15);
        w.active.fg_stroke = Stroke::new(1.5f32, Color32::WHITE);
        row(ui)
    })
    .inner
}

/// A row with a check box on its right: returns whether it was clicked (`on` is how it is).
/// `red` for one that's a moderator's power (Server Mute).
pub fn check(ui: &mut egui::Ui, on: bool, text: impl Into<String>, red: bool) -> egui::Response {
    checked(ui, None, on, text.into(), red)
}

/// The same, with a picture at its left.
pub fn check_item(ui: &mut egui::Ui, icon: Icon, on: bool, text: impl Into<String>, red: bool) -> egui::Response {
    checked(ui, Some(icon), on, text.into(), red)
}

fn checked(ui: &mut egui::Ui, icon: Option<Icon>, on: bool, text: String, red: bool) -> egui::Response {
    // (Its words start where the other rows with a picture have theirs.)
    let left = if icon.is_some() { 10.0 + SLOT + ui.spacing().icon_spacing } else { 10.0 };
    // As wide as the menu (as its other rows make it), or as this one needs.
    let need = ui.painter().layout_no_wrap(text.clone(), theme::font(14.0), theme::TEXT()).size().x + 46.0 + left;
    let w = ui.min_rect().width().max(need).max(160.0);
    let (r, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
    let hovered = resp.hovered();
    let (fill, fg) = match (hovered, red) {
        (true, true) => (theme::LIVE(), Color32::WHITE),
        (true, false) => (theme::EMBER(), theme::on_ember()),
        (false, true) => (Color32::TRANSPARENT, theme::LIVE()),
        (false, false) => (Color32::TRANSPARENT, theme::TEXT()),
    };
    let p = ui.painter();
    if fill != Color32::TRANSPARENT {
        p.rect_filled(r, crate::theme::r(6), fill);
    }
    let g = p.layout(text, theme::font(14.0), fg, w - 36.0 - left);
    p.galley(pos2(r.left() + left, r.center().y - g.size().y / 2.0), g, fg);
    if let Some(icon) = icon {
        icon(p, slot(r), if hovered || red { fg } else { theme::MUTED() });
    }
    // The box: filled with a tick when it's on.
    let b = Rect::from_center_size(pos2(r.right() - 18.0, r.center().y), vec2(18.0, 18.0));
    let mark = if red { theme::LIVE() } else { theme::EMBER() };
    if on {
        p.rect_filled(b, crate::theme::r(4), if hovered { Color32::WHITE } else { mark });
        let tick = if hovered { if red { theme::LIVE() } else { theme::EMBER() } } else { theme::on_ember() };
        crate::icons::tick(p, b.shrink(1.0), tick);
    } else {
        p.rect_stroke(b, crate::theme::r(4), Stroke::new(1.5f32, if hovered { fg } else { theme::DIM() }), StrokeKind::Inside);
    }
    resp
}

/// A status I can have, with its dot, and a tick at its right if it's the one I have.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn status(ui: &mut egui::Ui, p: crate::app::Presence, on: bool) -> egui::Response {
    let resp = ui.add(egui::Button::new(pictured(p.label())));
    let lit = resp.hovered() || resp.is_pointer_button_down_on();
    let look = ui.style().interact(&resp);
    let (bg, ink) = if lit { (look.weak_bg_fill, look.fg_stroke.color) } else { (ui.visuals().window_fill, theme::EMBER()) };
    crate::app::status_dot(ui.painter(), slot(resp.rect).center(), p, bg);
    if on {
        crate::icons::tick(ui.painter(), Rect::from_center_size(pos2(resp.rect.right() - 18.0, resp.rect.center().y), vec2(16.0, 16.0)), ink);
    }
    resp
}

/// What `add` puts on the page is `whose`'s own, wherever on the page it comes: a menu that's open on it stays open on it.
///
/// (Blue, 0.17.3: "when Prog tries to adjust Chimbita's volume it's not working". egui names a thing by the order it's drawn in, so a menu
/// opened on someone was the menu of their *place*. Somebody else talked and took the big spot in the call, or came in above them in a
/// list, and from then on the open menu was another person's: its volume, its Mute, its Kick.)
pub fn own<R>(ui: &mut egui::Ui, whose: impl std::hash::Hash, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let id = ui.id().with(("own", egui::Id::new(whose)));
    ui.scope_builder(egui::UiBuilder::new().id(id), add).inner
}

/// How loud someone is for me, as a slider like Settings' (`v`: 1 is as they are, up to 2). Returns what it's
/// moved to.
pub fn volume(ui: &mut egui::Ui, id: impl std::hash::Hash, v: f32) -> Option<f32> {
    use crate::settings::{Slid, percent, slide};
    // (As wide as the menu is, not as wide as it could be.)
    let w = ui.min_rect().width().max(230.0);
    let out = ui.scope(|ui| {
        ui.set_max_width(w);
        slide(ui, id, v * 100.0, 0.0..=200.0, 1.0, Some(100.0), percent)
    });
    match out.inner {
        Slid::Live(v) | Slid::Done(v) => Some(v / 100.0),
        Slid::No => None,
    }
}

/// A small heading over a few rows.
pub fn header(ui: &mut egui::Ui, text: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.min_rect().width().max(120.0), 22.0), Sense::hover());
    ui.painter().text(pos2(r.left() + 10.0, r.center().y + 2.0), Align2::LEFT_CENTER, text.to_uppercase(), theme::bold_font(10.5), theme::DIM());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (Dec 27) A row's menu stays its own when the list changes under it (somebody writes, and their conversation is the first one now).
    #[test]
    fn a_rows_menu_stays_its_own() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 600.0));
        let button = |at, pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: Default::default() };
        // (Whose menu is open once the list has turned from `first` into `then`; it was opened on `whose`.)
        let after = |named: bool, first: &[&str], then: &[&str], whose: &str| {
            let ctx = egui::Context::default();
            theme::install(&ctx);
            let frame = |rows: &[&str], events: Vec<egui::Event>| {
                let (mut open, mut places) = (None, Vec::new());
                let _ = ctx.run(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        for row in rows {
                            let of = |ui: &mut egui::Ui| ui.allocate_exact_size(vec2(200.0, 40.0), Sense::click());
                            let (r, resp) = if named { own(ui, ("row", row), of) } else { of(ui) };
                            places.push((row.to_string(), r));
                            resp.context_menu(|ui| {
                                open = Some(row.to_string());
                                ui.label("Theirs");
                            });
                        }
                    });
                });
                (open, places)
            };
            let was = frame(first, vec![]).1;
            let at = was.iter().find(|p| p.0 == whose).unwrap().1.center();
            for e in [egui::Event::PointerMoved(at), button(at, true), button(at, false)] {
                frame(first, vec![e]);
            }
            assert_eq!(frame(first, vec![]).0.as_deref(), Some(whose), "it opens on the row that was clicked");
            frame(then, vec![]);
            let (open, is) = frame(then, vec![]);
            // (A name changes nothing in where the rows are.)
            assert_eq!(was.iter().map(|p| p.1).collect::<Vec<_>>()[..2], is.iter().map(|p| p.1).collect::<Vec<_>>()[..2]);
            assert_eq!(was[1].1.top() - was[0].1.bottom(), ctx.style().spacing.item_spacing.y);
            open
        };
        assert_eq!(after(true, &["Mara", "Theo", "Juno"], &["Juno", "Mara", "Theo"], "Theo").as_deref(), Some("Theo"));
        assert_eq!(after(true, &["Mara", "Theo", "Juno"], &["Wren", "Mara", "Theo", "Juno"], "Mara").as_deref(), Some("Mara"));
        // Gone from the list, their menu goes too, and is nobody else's.
        assert_eq!(after(true, &["Mara", "Theo", "Juno"], &["Mara", "Juno"], "Theo"), None);
        // (As it was: named by the order they're drawn in.)
        assert_eq!(after(false, &["Mara", "Theo", "Juno"], &["Juno", "Mara", "Theo"], "Theo").as_deref(), Some("Mara"));
        assert_eq!(after(false, &["Mara", "Theo", "Juno"], &["Mara", "Juno"], "Theo").as_deref(), Some("Juno"));
    }

    /// (Dec 27) What a menu opens on is named by what it is ([`own`], or `ui.interact` with a name), never by the order it's drawn in: that's how a volume that
    /// was turned down was somebody else's. A new menu that isn't comes up here: give what it opens on a name; or, when there's only ever one of it, put it in
    /// the list.
    #[test]
    fn what_opens_a_menu_has_a_name() {
        // (The file, what the menu opens on, and why that will do.)
        const FINE: &[(&str, &str, &str)] = &[
            ("app.rs", "share", "the call's share button: one"),
            ("app.rs", "resp", "voice_person_menu: the rows it's given have names; and the voice panel's visualizer: one"),
            ("board_volume.rs", "resp", "the soundboard's button: one"),
            ("casino/auto.rs", "resp", "a machine's auto-spin: one"),
            ("casino/emotes.rs", "resp", "my emotes at a table: one"),
            ("casino/invite.rs", "resp", "a table's Invite: one"),
            ("casino/menus.rs", "resp", "what it's given"),
            ("casino/mod.rs", "resp", "the games' sound: one"),
            ("chat.rs", "b", "whether it's them, over a private chat: one"),
            ("chat.rs", "pic", "in the message's own ui"),
            ("chat.rs", "named", "in the message's own ui"),
            ("chat.rs", "more", "the menu itself has the message's name"),
            ("chat.rs", "resp", "the box a message is written in: one"),
            ("compact.rs", "resp", "the server's name at the top, and my own row: one of each"),
            ("draw.rs", "resp", "the menu itself has the share's name"),
            ("home.rs", "menu_button", "in the friend's buttons' own ui"),
            ("menu.rs", "menu_button", "a menu in a menu"),
            ("pieces.rs", "menu_button", "a piece's Swap: its rows are always the same"),
            ("poker/table.rs", "log", "a button at the table's top: one"),
            ("poker/table.rs", "menu", "a button at the table's top: one"),
            ("props.rs", "menu_button", "in the message's own ui"),
            ("quick_voice.rs", "resp", "the menu itself has a name"),
            ("quick_voice.rs", "button", "the microphone's and the headphones' buttons: one of each"),
            ("ringtone.rs", "menu_button", "a menu in a menu, and a setting: one"),
            ("soundboard.rs", "resp", "each sound's drawn in a ui of its own"),
            ("studio/desk.rs", "resp", "what's said there only grows at its end"),
            ("textbox.rs", "resp", "what it's given"),
        ];
        fn sources(dir: &std::path::Path, all: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    sources(&p, all);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    all.push(p);
                }
            }
        }
        let src = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src"));
        let mut all = Vec::new();
        sources(src, &mut all);
        let name = |c: char| c.is_alphanumeric() || c == '_';
        let (mut unnamed, mut met) = (Vec::new(), std::collections::BTreeSet::new());
        for path in &all {
            let file = path.strip_prefix(src).unwrap().to_string_lossy().replace('\\', "/");
            let code = std::fs::read_to_string(path).unwrap();
            let lines: Vec<&str> = code.lines().take_while(|l| *l != "#[cfg(test)]").map(|l| l.split("//").next().unwrap_or_default()).collect();
            for (n, line) in lines.iter().enumerate() {
                // What it opens on: `Popup::menu(&what)`, `what.context_menu(`, `menu_button(`.
                let given = ["Popup::context_menu(", "Popup::menu(", "menus::under(", "menus::right_click("].iter().find_map(|w| line.split_once(w)).map(|(_, rest)| rest.trim_start_matches('&'));
                let on = match given {
                    Some(rest) => rest.split(|c| !name(c)).next().unwrap_or_default(),
                    None if line.contains(".menu_button(") => "menu_button",
                    None => match line.split_once(".context_menu(") {
                        Some((before, _)) if before.contains("interact(") => continue,
                        Some((before, _)) => before.split(['=', ' ', '.', '(']).find(|w| !w.is_empty() && w.chars().all(name) && !["let", "open", "menu"].contains(w)).unwrap_or_default(),
                        None => continue,
                    },
                };
                // Where that came from, by way of its hover text and its like (`let resp = resp.on_hover_text(…)`).
                let made = lines[..n].iter().rev().take_while(|l| !l.starts_with("    fn ") && !l.starts_with("    pub") && !l.starts_with("fn ") && !l.starts_with("pub")).find(|l| {
                    let Some((is, from)) = l.trim_start().strip_prefix("let ").and_then(|l| l.split_once(" = ")) else { return false };
                    is.split(|c| !name(c)).any(|w| w == on) && !from.starts_with(&format!("{on}."))
                });
                if made.is_some_and(|l| ["own(", "interact(", "on_the_page("].iter().any(|w| l.contains(w))) {
                    continue;
                }
                match FINE.iter().find(|f| f.0 == file && f.1 == on) {
                    Some(f) => _ = met.insert((f.0, f.1)),
                    None => unnamed.push(format!("{file}:{}: {}", n + 1, line.trim())),
                }
            }
        }
        // (On a PC where the program was brought and not its source there's nothing to look through.)
        assert!(unnamed.is_empty(), "opened on something that's named by the order it's drawn in:\n{}", unnamed.join("\n"));
        assert!(all.is_empty() || met.len() == FINE.len(), "no longer there: {:?}", FINE.iter().filter(|f| !met.contains(&(f.0, f.1))).collect::<Vec<_>>());
    }

    /// Every kind of row can be read as it stands: its words stand out from the menu behind them (4.5 to 1, as
    /// small text should). The corrections of a misspelled word didn't, till 0.16.26.
    #[test]
    fn rows_can_be_read() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 400.0))), ..Default::default() };
        let mut shapes = Vec::new();
        for _ in 0..3 {
            shapes = ctx
                .run(input.clone(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        style(ui);
                        word(ui, "correction");
                        let _ = ui.button("Add to dictionary");
                        danger(ui, "Delete message");
                        check(ui, true, "Mute", false);
                        item(ui, crate::icons::copy, "Copy text");
                        danger_item(ui, crate::icons::trash, "Leave server");
                        check_item(ui, crate::icons::bell, false, "Deafen", false);
                    });
                })
                .shapes;
        }
        let light = |c: Color32| {
            let lin = |c: u8| (c as f32 / 255.0).powf(2.2);
            0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
        };
        let menu = light(theme::SIDE());
        let mut read = Vec::new();
        for s in &shapes {
            if let egui::Shape::Text(t) = &s.shape {
                // (A word that's put in, in the letters it will be in: a skin's bold may have capitals only.)
                assert!(t.galley.text() != "correction" || t.galley.job.sections.iter().all(|s| s.format.font_id.family == egui::FontFamily::Proportional));
                let own = t.galley.job.sections.first().map_or(Color32::PLACEHOLDER, |s| s.format.color);
                let c = t.override_text_color.unwrap_or(if own == Color32::PLACEHOLDER { t.fallback_color } else { own });
                let (a, b) = (light(c).max(menu), light(c).min(menu));
                read.push((t.galley.text().to_string(), (a + 0.05) / (b + 0.05)));
            }
        }
        for word in ["correction", "Add to dictionary", "Delete message", "Mute", "Copy text", "Leave server", "Deafen"] {
            let r = read.iter().find(|r| r.0 == word).unwrap_or_else(|| panic!("{word} isn't drawn: {read:?}")).1;
            assert!(r >= 4.5, "{word}: {r:.1} to 1");
        }
    }
}
