//! A little Pyr, for a plugin that's being made to be tried in: a message with its menu, the message box with its buttons and
//! commands, and its panel where it goes. Nothing in it goes anywhere. And how what a plugin asks for is drawn, there and in
//! the real one, with Pyr's own buttons and words.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Align2, Color32, CornerRadius, CursorIcon, Key, Layout, Rect, RichText, Sense, Stroke, UiBuilder, pos2, vec2};
use pyr_engine::state::AppState;
use pyr_proto::made::What;
use serde_json::{Value, json};

use super::stage::Stage;
use crate::app::PyrApp;
use crate::plugins::addon::{Place, Request, Response, Timer, UNASKED, Widget};
use crate::plugins::scripts::carry;
use crate::{icons, theme};

/// Something it drew, and what's in the boxes and switches there.
#[derive(Clone, Default)]
pub struct Drawn {
    widgets: Vec<Widget>,
    values: BTreeMap<String, Value>,
}

impl Drawn {
    fn anew(&mut self, w: Vec<Widget>) {
        carry(&self.widgets, &w, &mut self.values);
        self.widgets = w;
    }
}

/// What it was asked for from: what it draws in answer goes there, as in the real Pyr.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum From {
    /// Its panel's only to be drawn: nobody pressed anything.
    Draw,
    /// It was woken: a timer rang, or somebody was pinged.
    Woken,
    /// Something in its panel.
    Panel,
    /// Its button, or its line in a menu: a box opens. And something in that box.
    Opens,
    Box,
    Command,
}

/// What's been tried of a plugin there.
#[derive(Default)]
pub struct Tried {
    /// What's been written: by whom, what, and the emoji under it.
    chat: Vec<(String, String, Vec<String>)>,
    /// What's open from a button or a menu, and its panel.
    open: Option<Drawn>,
    panel: Drawn,
    asked: Option<(mpsc::Receiver<Result<Response, String>>, From)>,
    /// The turn its panel was last asked for at, and when that was.
    turn: u64,
    since: Option<Instant>,
    /// Which start of it this is, and what it's to be woken for. (It rings here too: the first AI to make a countdown had it strike midnight before the person's eyes, and
    /// nothing happened.)
    start: u64,
    timers: Vec<Timer>,
    /// Where what's open is drawn.
    over: Option<egui::LayerId>,
}

impl Tried {
    /// What's open over the little Pyr, by where it's drawn.
    pub fn over(&self) -> Option<egui::LayerId> {
        self.over.filter(|_| self.open.is_some())
    }
}

/// As many as one may have, as in the real one, and the soonest one rings.
const TIMERS: usize = 20;
const SOONEST: i64 = 1000;

/// What it asks to be woken for, and what not to any more.
fn wakes(timers: &mut Vec<Timer>, r: &Response) {
    timers.retain(|t| !r.cancel.contains(&t.id));
    let soonest = pyr_proto::now_ms() + SOONEST;
    timers.extend(r.timers.iter().take(TIMERS.saturating_sub(timers.len())).map(|t| Timer { at: t.at.max(soonest), ..t.clone() }));
}

/// The first of them, if it's time for it; or how long there is till it is.
fn rings(timers: &mut Vec<Timer>, now: i64) -> Result<Timer, Option<Duration>> {
    let first = timers.iter().enumerate().min_by_key(|(_, t)| t.at).map(|(i, t)| (i, t.at));
    match first {
        Some((i, at)) if at <= now => Ok(timers.remove(i)),
        Some((_, at)) => Err(Some(Duration::from_millis((at - now) as u64))),
        None => Err(None),
    }
}

/// How wide the channels are in Pyr's own window.
const CHANNELS: f32 = 240.0;

impl PyrApp {
    pub(crate) fn little_pyr(&mut self, ui: &mut egui::Ui, st: &AppState, stage: &Arc<Stage>, r: Rect) {
        let (addon, info, panel_at, turn, start, first, tries) = {
            let mut n = stage.now();
            let n = &mut *n;
            let tries = std::mem::take(&mut n.tries);
            let Some(t) = &mut n.trying else { return };
            (t.addon.clone(), t.info.clone(), n.manifest.panel.clone(), n.turn, t.start, t.first.take(), tries)
        };
        let place = Place { me: st.my_name.clone(), server: "Campfire".into(), channel: "general".into() };
        let Some(addon) = addon else {
            ui.painter().rect_filled(r, theme::r(10), theme::SIDE());
            ui.painter().text(r.center(), Align2::CENTER_CENTER, "It'll be here once it starts.", theme::font(14.5), theme::MUTED());
            return;
        };
        // As it started; and what an AI has had it do since, which is seen here too.
        if self.studio.tried.start != start {
            (self.studio.tried.start, self.studio.tried.timers) = (start, Vec::new());
        }
        if let Some(r) = first {
            self.little_answer(st, r, From::Woken);
        }
        for (from, r) in tries {
            let from = if from == From::Box && self.studio.tried.open.is_none() { From::Panel } else { from };
            self.little_answer(st, r, from);
        }
        // What it answered.
        if let Some((rx, from)) = &self.studio.tried.asked {
            let from = *from;
            match rx.try_recv() {
                Ok(a) => {
                    self.studio.tried.asked = None;
                    // (What it wrote in its console, and what went wrong, an AI's told of with whatever it asks for next.)
                    stage.noted(&a, true);
                    if let Ok(r) = a {
                        self.little_answer(st, r, from);
                    }
                }
                Err(mpsc::TryRecvError::Empty) => ui.ctx().request_repaint_after(Duration::from_millis(40)),
                Err(_) => self.studio.tried.asked = None,
            }
        }
        // (Its panel where plugin.json has it; or the first it has, if that's not one of them.)
        let says = if panel_at.is_empty() { "side" } else { panel_at.as_str() };
        let its_panel = info.panels.iter().find(|p| *p == says).or(info.panels.first()).cloned();
        if self.studio.tried.turn != turn && self.studio.tried.asked.is_none() {
            // (It was started again: what was open of it is gone. Nought: only its panel may say something else now.)
            if self.studio.tried.turn != 0 {
                (self.studio.tried.open, self.studio.tried.panel) = (None, Drawn::default());
            }
            (self.studio.tried.turn, self.studio.tried.since) = (turn, Some(Instant::now()));
            if let Some(at) = &its_panel {
                self.studio.tried.asked = Some((addon.ask(Request::PanelAt { at: at.clone() }, place.clone()), From::Draw));
            }
        }
        // It's drawn again every so often, if it says so, and rings when it's time: as in the real one.
        if let Some(every) = its_panel.as_ref().and_then(|at| info.every.get(at)).map(|s| Duration::from_secs(u64::from((*s).clamp(10, 86_400)))) {
            let since = self.studio.tried.since.map_or(every, |t| t.elapsed());
            if since >= every {
                self.studio.tried.turn = 0;
            }
            ui.ctx().request_repaint_after(every.saturating_sub(since).max(Duration::from_millis(50)));
        }
        if self.studio.tried.asked.is_none() {
            match rings(&mut self.studio.tried.timers, pyr_proto::now_ms()) {
                Ok(t) => self.studio.tried.asked = Some((addon.ask(Request::Timer { id: t.id, carry: t.carry }, Place::default()), From::Woken)),
                Err(Some(more)) => ui.ctx().request_repaint_after(more.min(Duration::from_secs(600))),
                Err(None) => {}
            }
        }
        let at_channels = its_panel.as_deref() == Some("channels");
        let mut ask: Option<(Request, From)> = None;
        let mut events: Vec<(String, Value)> = Vec::new();
        let mut panel = std::mem::take(&mut self.studio.tried.panel);
        let mut open = std::mem::take(&mut self.studio.tried.open);
        let p = ui.painter().clone();
        p.rect_filled(r, theme::r(10), theme::MAIN());
        // (With its panel over the channels they're as wide as in Pyr itself, if there's room: what's too long for a line here is too long there.)
        // (In a small window they have more of it with a panel there, and nothing without one.)
        let small = r.width() < 380.0;
        let list_w = if at_channels { (r.width() * if small { 0.6 } else { 0.42 }).min(CHANNELS) } else if small { 0.0 } else { (r.width() * 0.26).min(190.0) };
        let list = Rect::from_min_size(r.min, vec2(list_w, r.height()));
        let side_w = if its_panel.is_some() && !at_channels { (r.width() * 0.34).min(240.0) } else { 0.0 };
        let side = Rect::from_min_max(pos2(r.right() - side_w, r.top()), r.max);

        // The channels, with its panel over them if that's where it goes.
        if list_w > 0.0 {
            p.rect_filled(list, CornerRadius { nw: 10, sw: 10, ne: 0, se: 0 }, theme::SIDE());
            let mut c = ui.new_child(UiBuilder::new().id_salt("little-list").max_rect(list.shrink(12.0)).layout(Layout::top_down(Align::Min)));
            c.set_clip_rect(list.intersect(ui.clip_rect()));
            c.add(egui::Label::new(RichText::new("Campfire").font(theme::bold_font(15.0)).color(theme::TEXT())).truncate());
            c.add_space(8.0);
            if at_channels && !panel.widgets.is_empty() {
                // (Its card's edges are where they are there, `plugin_cards`: 8 from the column's.)
                egui::Frame::new().fill(theme::ELEV()).corner_radius(theme::r(9)).inner_margin(11.0).outer_margin(egui::Margin::symmetric(-4, 0)).show(&mut c, |ui| {
                    ui.set_width(ui.available_width());
                    draw(ui, &panel.widgets, &mut panel.values, &mut events)
                });
                c.add_space(8.0);
            }
            for (name, on) in [("general", true), ("clips", false), ("game-night", false)] {
                c.add(egui::Label::new(RichText::new(format!("# {name}")).color(if on { theme::TEXT() } else { theme::MUTED() })).truncate());
            }
        }

        // The chat: two messages to try its menu on, and whatever's been written since.
        let chat = Rect::from_min_max(pos2(list.right(), r.top()), pos2(side.left(), r.bottom())).shrink(14.0);
        let box_h = 46.0;
        let mut c = ui.new_child(UiBuilder::new().id_salt("little-chat").max_rect(Rect::from_min_max(chat.min, pos2(chat.right(), chat.bottom() - box_h - 10.0))).layout(Layout::top_down(Align::Min)));
        egui::ScrollArea::vertical().id_salt("little-chat-scroll").auto_shrink([false, false]).stick_to_bottom(true).show(&mut c, |ui| {
            let first = [("Mara", "Game night on Friday?"), ("Theo", "I'm in")].map(|(a, b)| (a.to_string(), b.to_string(), Vec::new()));
            let since = self.studio.tried.chat.clone();
            for (i, (who, text, under)) in first.into_iter().chain(since).enumerate() {
                let row = ui.scope(|ui| {
                    ui.label(RichText::new(&who).font(theme::bold_font(14.0)).color(if who == st.my_name { theme::EMBER2() } else { theme::TEXT() }));
                    let poll = crate::polls::of(&text);
                    if let Some(poll) = &poll {
                        let me = [st.my_uid.as_str()];
                        let under: Vec<(&str, &[&str])> = under.iter().map(|e| (e.as_str(), &me[..])).collect();
                        let m = crate::polls::message(&st.my_uid, &text, &under);
                        self.poll_card(ui, st, crate::chat::s_of(st, ""), Some(&m), poll, false, &mut Vec::new());
                    } else {
                        crate::markdown::show(ui, &text, theme::BODY(), &[], &mut |_| None);
                    }
                    if !under.is_empty() && poll.is_none() {
                        ui.horizontal_wrapped(|ui| {
                            for e in &under {
                                egui::Frame::new().fill(theme::ELEV()).corner_radius(theme::r(7)).inner_margin(egui::Margin::symmetric(8, 3)).show(ui, |ui| {
                                    crate::emoji::label(ui, &format!("{e} 1"), theme::font(13.0), theme::BODY(), None, &mut |_| None);
                                });
                            }
                        });
                    }
                });
                if info.menus.iter().any(|m| m.is_for(&text)) {
                    let resp = ui.interact(row.response.rect, ui.id().with(("little-message", i)), Sense::click());
                    resp.on_hover_text("Right-click it: its menu has what the plugin adds").context_menu(|ui| {
                        for m in info.menus.iter().filter(|m| m.is_for(&text)) {
                            if ui.button(&m.words).clicked() {
                                ask = Some((Request::Menu { id: m.id.clone(), message: json!({ "id": i + 1, "from": who, "text": text, "at": pyr_proto::now_ms() }) }, From::Opens));
                                ui.close();
                            }
                        }
                    });
                }
                ui.add_space(8.0);
            }
        });

        // The message box, and its buttons in it.
        let b = Rect::from_min_max(pos2(chat.left(), chat.bottom() - box_h), chat.max);
        p.rect_filled(b, theme::r(10), theme::ELEV());
        let mut x = b.right() - 8.0;
        for h in info.buttons.iter().rev() {
            let k = Rect::from_min_size(pos2(x - 32.0, b.center().y - 16.0), vec2(32.0, 32.0));
            x -= 38.0;
            let resp = ui.interact(k, ui.id().with(("little-button", &h.id)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(&h.tip);
            p.rect_filled(k, theme::r(7), if resp.hovered() { theme::ELEV2() } else { theme::mix(theme::ELEV(), theme::EMBER(), 0.25) });
            icon(&p, k.shrink(8.0), &h.icon, theme::EMBER2());
            if resp.clicked() && open.take().is_none() {
                ask = Some((Request::Button { id: h.id.clone() }, From::Opens));
            }
        }
        let hint = info.commands.first().map_or("Message #general".to_string(), |c| format!("Message #general, or try /{}", c.name));
        let e = ui.put(Rect::from_min_max(b.min + vec2(6.0, 4.0), pos2(x - 2.0, b.bottom() - 4.0)), egui::TextEdit::singleline(&mut self.studio.typed).hint_text(hint).frame(false).margin(vec2(8.0, 9.0)));
        if e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !self.studio.typed.trim().is_empty() {
            let t = std::mem::take(&mut self.studio.typed);
            let command = t.strip_prefix('/').map(|c| c.split_once(' ').unwrap_or((c, ""))).filter(|(n, _)| info.commands.iter().any(|c| c.name == n.to_lowercase()));
            match command {
                Some((name, args)) => ask = Some((Request::Command { name: name.to_lowercase(), args: args.trim().to_string() }, From::Command)),
                None => self.studio.tried.chat.push((st.my_name.clone(), t, Vec::new())),
            }
            e.request_focus();
        }

        // Its panel, at the side (or in a window of its own: that's said, and it's drawn there all the same).
        if side_w > 0.0 {
            p.rect_filled(side, CornerRadius { nw: 0, sw: 0, ne: 10, se: 10 }, theme::SIDE());
            let mut c = ui.new_child(UiBuilder::new().id_salt("little-side").max_rect(side.shrink(12.0)).layout(Layout::top_down(Align::Min)));
            if its_panel.as_deref() == Some("window") {
                c.label(RichText::new("In a window of its own").font(theme::font(12.5)).color(theme::DIM()));
                c.add_space(4.0);
            }
            egui::ScrollArea::vertical().id_salt("little-side-scroll").auto_shrink([false, false]).show(&mut c, |ui| draw(ui, &panel.widgets, &mut panel.values, &mut events));
        }
        let did = |e: Vec<(String, Value)>, d: &Drawn| e.into_iter().next().map(|(id, value)| Request::Did { id, value, values: Value::Object(d.values.clone().into_iter().collect()) });
        if let Some(q) = did(events, &panel) {
            ask = Some((q, From::Panel));
        }

        // What's open from a button or a menu.
        let mut events: Vec<(String, Value)> = Vec::new();
        if let Some(o) = &mut open {
            let shown = egui::Area::new(ui.id().with("little-open")).order(egui::Order::Foreground).pivot(Align2::RIGHT_BOTTOM).fixed_pos(pos2(b.right(), b.top() - 10.0)).show(ui.ctx(), |ui| {
                egui::Frame::new().fill(theme::SIDE()).stroke(Stroke::new(1.0f32, theme::LINE())).corner_radius(theme::r(10)).inner_margin(14.0).show(ui, |ui| {
                    ui.set_width(262.0);
                    egui::ScrollArea::vertical().max_height((r.height() * 0.7).max(160.0)).show(ui, |ui| draw(ui, &o.widgets, &mut o.values, &mut events));
                });
            });
            self.studio.tried.over = Some(shown.response.layer_id);
            if let Some(q) = did(events, o) {
                ask = Some((q, From::Box));
            }
            // (Pressed elsewhere, or Esc: it's away, as in the real one. Not at the press it was opened with.)
            let r = shown.response.rect.expand(6.0);
            let elsewhere = ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !r.contains(p) && p.y < b.top()));
            if elsewhere && !egui::Popup::is_any_open(ui.ctx()) || ui.input(|i| i.key_pressed(Key::Escape)) {
                open = None;
            }
        }
        (self.studio.tried.panel, self.studio.tried.open) = (panel, open);
        if let Some((q, from)) = ask.filter(|_| self.studio.tried.asked.is_none()) {
            stage.is_used();
            self.studio.tried.asked = Some((addon.ask(q, place), from));
        }
    }

    /// What came of something tried there: as `Scripts::answered` has it in the real one.
    fn little_answer(&mut self, st: &AppState, r: Response, from: From) {
        let own = self.studio.stage.as_ref().is_some_and(|s| self.plugins.own_on(&s.now().project.id));
        let t = &mut self.studio.tried;
        wakes(&mut t.timers, &r);
        if let Some(s) = r.say.filter(|s| !s.trim().is_empty()) {
            t.chat.push((st.my_name.clone(), s, r.react));
        }
        // (In the real one that's nowhere to be seen: here it's said why.)
        if r.log.iter().any(|l| l.text == UNASKED) {
            self.studio.toasts.push(("It wanted to write in the chat, and it only can right after you've pressed something in it.".into(), false));
        }
        // (With it on in this very Pyr too, that one's said what it's to say as it was woken.)
        if !(own && from == From::Woken) {
            self.studio.toasts.extend(r.pings.into_iter().map(|p| p.text).chain(r.toasts).map(|w| (w, false)));
        }
        let drawn = r.panel.map(|p| p.widgets);
        let answered = from == From::Panel && drawn.is_some();
        match (from, drawn) {
            (From::Draw | From::Panel, Some(w)) => t.panel.anew(w),
            (From::Opens, w) => t.open = w.map(|widgets| Drawn { widgets, values: BTreeMap::new() }),
            (From::Box, Some(w)) if !r.close => t.open.iter_mut().for_each(|o| o.anew(w.clone())),
            _ => {}
        }
        if from == From::Box && r.close {
            t.open = None;
        }
        // (Something was done: its panel may say something else now. But not if that's where it's just answered.)
        if from != From::Draw && !answered {
            t.turn = 0;
        }
    }
}

/// The icon of something made here that has no picture for one: one of Pyr's own, if it names one, or its sort's.
pub fn its_icon(p: &egui::Painter, r: Rect, what: What, named: &str, c: Color32) {
    match what {
        _ if pyr_proto::made::ICONS.contains(&named) => icon(p, r, named, c),
        What::App => icons::window(p, r, c),
        What::Plugin => icons::puzzle(p, r, c),
    }
}

/// One of Pyr's own icons, by its name ([`pyr_proto::made::ICONS`]): what draws it. One nobody knows is a piece of a puzzle.
pub fn icon_named(name: &str) -> crate::menu::Icon {
    match name {
        "poll" | "bars" => |p, r, c| {
            for (i, h) in [0.55, 1.0, 0.75].into_iter().enumerate() {
                let w = r.width() / 4.2;
                let x = r.left() + i as f32 * (r.width() - w) / 2.0;
                p.rect_filled(Rect::from_min_max(pos2(x, r.bottom() - h * r.height()), pos2(x + w, r.bottom())), theme::r(1), c);
            }
        },
        "bell" => icons::bell,
        "book" => icons::book,
        "calendar" => icons::calendar,
        "chat" => icons::chat,
        "clock" => icons::clock,
        "dice" => icons::dice,
        "gear" => icons::gear,
        "globe" => icons::globe,
        "image" => icons::image,
        "moon" => icons::moon,
        "music" => icons::waveform,
        "pencil" => icons::pencil,
        "people" => icons::people,
        "play" => icons::play,
        "smile" => icons::smile,
        "star" => |p, r, c| icons::star(p, r, c, true),
        "trophy" => icons::trophy,
        _ => icons::puzzle,
    }
}

pub fn icon(p: &egui::Painter, r: Rect, name: &str, c: Color32) {
    icon_named(name)(p, r, c);
}

/// Draws what a plugin asked for. `values`: what's in its boxes and switches; `events`: what was pressed or changed.
pub fn draw(ui: &mut egui::Ui, widgets: &[Widget], values: &mut BTreeMap<String, Value>, events: &mut Vec<(String, Value)>) {
    // (What was typed in a box has been taken in with Enter, and it's another box now, for the next: the cursor's in that one. Names go in one after another without the mouse.)
    let entered = ui.id().with(ENTERED);
    let boxes = || widgets.iter().filter_map(|w| if let Widget::Input { id, .. } = w { Some(id) } else { None });
    if let Some(was) = ui.data(|d| d.get_temp::<String>(entered)).filter(|was| boxes().all(|b| b != was)) {
        ui.data_mut(|d| d.remove_temp::<String>(entered));
        if let Some(to) = boxes().find(|b| same_box(&was, b)) {
            let next = ui.id().with(NEXT);
            ui.data_mut(|d| d.insert_temp(next, (to.clone(), u64::MAX)));
        }
    }
    draw_in(ui, widgets, values, events, None);
    ui.data_mut(|d| d.remove_temp::<bool>(first()));
}

/// Which box the cursor goes to next, and which one Enter was pressed in last.
const NEXT: &str = "a-panels-next-box";
const ENTERED: &str = "a-panels-entered-box";

/// Whether two boxes are the same one to whoever types in them: "name-3", and "name-4" once that's been taken in.
fn same_box(a: &str, b: &str) -> bool {
    a != b && a.rsplit_once('-').is_some_and(|(a, _)| b.rsplit_once('-').is_some_and(|(b, _)| a == b))
}

fn first() -> egui::Id {
    egui::Id::new("a-panels-first-box")
}

/// The cursor's put in the first box of what's drawn next.
pub fn type_in_the_first(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(first(), true));
}

/// Words a plugin says, its emoji in their colors as everywhere in Pyr. (`beside`: with others in a row.)
fn words(ui: &mut egui::Ui, text: &str, font: egui::FontId, color: Color32, beside: bool) {
    if crate::emoji::find_all(text).is_empty() {
        ui.add(egui::Label::new(RichText::new(text).font(font).color(color)).wrap().selectable(true));
    } else {
        let wrap = (!beside).then(|| ui.available_width());
        crate::emoji::label(ui, text, font, color, wrap, &mut |_| None);
    }
}

/// No box and no choice is narrower than this.
const LEAST: f32 = 96.0;

/// How wide each box and each choice of a row is, so that they and the words and buttons between them fit beside each other in `room`: what the others leave, in even shares.
/// (Each took what it could get, and the last of them hung out over the edge: a plugin's window grew till it was twice as wide.)
fn share(ui: &egui::Ui, widgets: &[Widget], room: f32) -> f32 {
    let wide = |text: &str, font: egui::FontId| crate::emoji::text_width(ui.painter(), text, font);
    let (mut others, mut boxes) = (0.0, 0);
    for w in widgets {
        match w {
            Widget::Input { .. } | Widget::Choice { .. } => boxes += 1,
            Widget::Heading { text } => others += wide(text, theme::bold_font(16.0)),
            Widget::Text { text, .. } => others += wide(text, egui::TextStyle::Body.resolve(ui.style())),
            Widget::Button { label, .. } => others += (wide(label, theme::bold_font(14.0)) + 2.0 * ui.spacing().button_padding.x).max(48.0),
            _ => {}
        }
        // (And what's put between two.)
        others += ui.spacing().item_spacing.x + 4.0;
    }
    // (With no room for them beside each other, the next line is there for them.)
    ((room - others) / boxes.max(1) as f32 - 2.0).floor().clamp(LEAST.min(room), room.max(LEAST))
}

/// `each`: how wide a box or a choice is, in a row with others.
fn draw_in(ui: &mut egui::Ui, widgets: &[Widget], values: &mut BTreeMap<String, Value>, events: &mut Vec<(String, Value)>, each: Option<f32>) {
    for (i, w) in widgets.iter().enumerate() {
        match w {
            Widget::Heading { text } => words(ui, text, theme::bold_font(16.0), theme::TEXT(), each.is_some()),
            Widget::Text { text, dim } => words(ui, text, egui::TextStyle::Body.resolve(ui.style()), if *dim { theme::MUTED() } else { theme::BODY() }, each.is_some()),
            Widget::Button { id, label } => {
                let has = !crate::emoji::find_all(label).is_empty();
                let font = theme::bold_font(14.0);
                let mut b = egui::Button::new(RichText::new(if has { "" } else { label }).font(font.clone()).color(theme::TEXT())).fill(theme::ELEV2()).corner_radius(theme::r(7)).min_size(vec2(48.0, 32.0));
                if has {
                    b = b.min_size(vec2(crate::emoji::text_width(ui.painter(), label, font.clone()) + 2.0 * ui.spacing().button_padding.x, 32.0));
                }
                let resp = ui.add(b);
                if has {
                    crate::emoji::paint_text(ui.painter(), resp.rect.center(), Align2::CENTER_CENTER, label, font, theme::TEXT(), None);
                }
                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    events.push((id.clone(), Value::Null));
                }
            }
            Widget::Input { id, hint, value } => {
                let v = values.entry(id.clone()).or_insert_with(|| json!(value.clone().unwrap_or_default()));
                let mut text = v.as_str().unwrap_or_default().to_string();
                let e = ui.add(egui::TextEdit::singleline(&mut text).hint_text(hint.as_str()).desired_width(each.map_or(f32::INFINITY, |w| w - 20.0)).margin(vec2(10.0, 7.0)));
                if e.changed() {
                    *v = json!(text);
                }
                let (next, pass) = (ui.id().with(NEXT), ui.ctx().cumulative_pass_nr());
                let its_turn = ui.data_mut(|d| {
                    let turn = d.get_temp::<(String, u64)>(next).is_some_and(|(to, at)| to == *id && at != pass);
                    if turn {
                        d.remove_temp::<(String, u64)>(next);
                    }
                    turn || d.remove_temp::<bool>(first()).is_some()
                });
                if its_turn {
                    e.request_focus();
                }
                if e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    let entered = ui.id().with(ENTERED);
                    ui.data_mut(|d| d.insert_temp(entered, id.clone()));
                    events.push((id.clone(), json!(text)));
                    // (On to the box under it: a form's filled in without the mouse. In the frame after: in this one it would take the same Enter for its own.)
                    if let Some(Widget::Input { id: to, .. }) = widgets.get(i + 1) {
                        ui.data_mut(|d| d.insert_temp(next, (to.clone(), pass)));
                        ui.ctx().request_repaint();
                    }
                }
            }
            Widget::Row { widgets } => {
                let each = share(ui, widgets, ui.available_width());
                ui.horizontal_wrapped(|ui| draw_in(ui, widgets, values, events, Some(each)));
            }
            Widget::Divider => {
                ui.separator();
            }
            Widget::Choice { id, among, value } => {
                let first = || if value.is_empty() { among.first().cloned().unwrap_or_default() } else { value.clone() };
                let v = values.entry(id.clone()).or_insert_with(|| json!(first()));
                let mut now = v.as_str().unwrap_or_default().to_string();
                if let Some(w) = each {
                    // (It doesn't go to the next line of itself; and beside others it's a little closer about its words.)
                    if ui.available_size_before_wrap().x < w.min(220.0) {
                        ui.end_row();
                    }
                    (ui.spacing_mut().button_padding.x, ui.spacing_mut().icon_width) = (6.0, 12.0);
                }
                egui::ComboBox::from_id_salt(("plugin-choice", id)).selected_text(now.clone()).width(each.unwrap_or(ui.available_width()).min(220.0)).truncate().show_ui(ui, |ui| {
                    for a in among {
                        ui.selectable_value(&mut now, a.clone(), a);
                    }
                });
                if v.as_str() != Some(now.as_str()) {
                    *v = json!(now);
                    events.push((id.clone(), json!(now)));
                }
            }
            Widget::Toggle { id, label, on } => {
                let v = values.entry(id.clone()).or_insert_with(|| json!(on));
                let mut now = v.as_bool().unwrap_or(false);
                if crate::settings::toggle_row(ui, &mut now, label, "") {
                    *v = json!(now);
                    events.push((id.clone(), json!(now)));
                }
            }
            Widget::Bar { label, value, most } => {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
                ui.painter().rect_filled(r, theme::r(7), theme::ELEV2());
                let k = if *most > 0.0 { (value / most).clamp(0.0, 1.0) as f32 } else { 0.0 };
                if k > 0.0 {
                    ui.painter().rect_filled(Rect::from_min_size(r.min, vec2((r.width() * k).max(8.0), r.height())), theme::r(7), theme::mix(theme::ELEV2(), theme::EMBER(), 0.55));
                }
                let n = if value.fract() == 0.0 { format!("{value:.0}") } else { format!("{value:.1}") };
                let n = ui.painter().text(pos2(r.right() - 10.0, r.center().y), Align2::RIGHT_CENTER, n, theme::bold_font(14.0), theme::TEXT());
                crate::emoji::paint_text(ui.painter(), pos2(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, label, theme::font(14.0), theme::TEXT(), Some((n.left() - r.left() - 18.0).max(20.0)));
            }
            Widget::Unknown => {}
        }
        // (Between two of them, and not after the last: a card had more room at its foot than at its head.)
        if i + 1 < widgets.len() {
            ui.add_space(4.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a plugin's to be woken for rings here as in the real one: the first of them first, none before its time nor sooner than a second from now, and twenty of them at the most.
    #[test]
    fn it_rings_here_too() {
        let t = |at: i64, id: &str| Timer { at, id: id.into(), carry: Value::Null };
        let (now, mut all) = (pyr_proto::now_ms(), Vec::new());
        wakes(&mut all, &Response { timers: vec![t(now + 90_000, "late"), t(0, "at-once"), t(now + 5_000, "soon")], ..Default::default() });
        assert!(rings(&mut all, now).unwrap_err().is_some_and(|d| (900..=1_100).contains(&d.as_millis())), "{all:?}");
        assert_eq!(rings(&mut all, now + 60_000).unwrap().id, "at-once");
        wakes(&mut all, &Response { cancel: vec!["soon".into()], ..Default::default() });
        assert_eq!(rings(&mut all, now + 100_000).unwrap().id, "late");
        assert_eq!(rings(&mut all, now + 100_000), Err(None));
        for _ in 0..3 {
            wakes(&mut all, &Response { timers: vec![t(now, "x"); 15], ..Default::default() });
        }
        assert_eq!(all.len(), TIMERS);
    }

    /// Boxes, choices, words and buttons in a row are beside each other in the panel they're in, however narrow that is: Quiet hours' two times of day, and Remind me's minutes.
    #[test]
    fn a_row_fits_the_panel_its_in() {
        let text = |t: &str| Widget::Text { text: t.into(), dim: true };
        let hour = |id: &str| Widget::Choice { id: id.into(), among: vec!["10:00 PM".into(), "8:00 AM".into()], value: "10:00 PM".into() };
        let input = Widget::Input { id: "minutes".into(), hint: "Or in so many minutes".into(), value: None };
        let rows = [vec![text("From"), hour("from"), text("to"), hour("to")], vec![input, Widget::Button { id: "own".into(), label: "Set it".into() }]];
        let ctx = egui::Context::default();
        theme::install(&ctx);
        for wide in [420.0, 300.0, 240.0] {
            for row in &rows {
                let mut used = Rect::NOTHING;
                for _ in 0..3 {
                    let _ = ctx.run(egui::RawInput::default(), |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            let place = egui::UiBuilder::new().max_rect(Rect::from_min_size(pos2(10.0, 10.0), vec2(wide, 400.0)));
                            ui.scope_builder(place, |ui| {
                                draw(ui, &[Widget::Row { widgets: row.clone() }], &mut BTreeMap::new(), &mut Vec::new());
                                used = ui.min_rect();
                            });
                        });
                    });
                }
                let lines = if wide > 250.0 || row.len() == 2 { 1.0 } else { 2.0 };
                assert!(used.width() <= wide + 1.0 && used.height() < 50.0 * lines, "{} by {} in {wide}: {row:?}", used.width(), used.height());
            }
        }
    }

    /// A card's as high as what's in it, with nothing left over at its foot.
    #[test]
    fn a_card_ends_where_its_words_do() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let high = |widgets: &[Widget]| {
            let mut h = 0.0;
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    h = egui::Frame::new().show(ui, |ui| draw(ui, widgets, &mut BTreeMap::new(), &mut Vec::new())).response.rect.height();
                });
            });
            h
        };
        let word = Widget::Heading { text: "5d 15h".into() };
        let (one, two) = (high(std::slice::from_ref(&word)), high(&[word.clone(), word.clone()]));
        assert!(one < 24.0 && two > one * 2.0 + 4.0, "{one} {two}");
    }

    /// Opened from its button it's typed in at once, Enter goes on to the next box, and at the last one the plugin's told of it.
    #[test]
    fn a_form_is_filled_in_without_the_mouse() {
        let input = |id: &str| Widget::Input { id: id.into(), hint: id.into(), value: None };
        let form = vec![Widget::Heading { text: "New poll".into() }, input("question"), input("answer-0"), input("answer-1"), Widget::Button { id: "post".into(), label: "Post it".into() }];
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let (mut values, mut events) = (BTreeMap::new(), Vec::new());
        let mut shown = |events_in: Vec<egui::Event>, first: bool| {
            let _ = ctx.run(egui::RawInput { events: events_in, ..Default::default() }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    if first {
                        type_in_the_first(ctx);
                    }
                    draw(ui, &form, &mut values, &mut events);
                });
            });
            (values.clone(), std::mem::take(&mut events))
        };
        let key = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
        shown(vec![], true);
        for (typed, id) in [("Game night?", "question"), ("Friday", "answer-0"), ("Saturday", "answer-1")] {
            shown(vec![egui::Event::Text(typed.into())], false);
            let (_, did) = shown(vec![key(Key::Enter)], false);
            assert_eq!(did, vec![(id.to_string(), json!(typed))]);
            shown(vec![], false);
        }
        let (values, did) = shown(vec![egui::Event::Text("lost".into())], false);
        assert!(did.is_empty());
        assert_eq!(values.values().map(|v| v.as_str().unwrap()).collect::<Vec<_>>(), ["Friday", "Saturday", "Game night?"]);
    }

    /// Names go in one after another without the mouse: taken in with Enter, the box is another one, empty, with the cursor in it.
    #[test]
    fn the_next_name_goes_in_the_box_thats_drawn_next() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let (mut values, mut events, mut names) = (BTreeMap::new(), Vec::new(), 0);
        for (typed, wants) in [("Mara", "name-0"), ("Theo", "name-1"), ("Wren", "name-2")] {
            for step in 0..4 {
                let key = egui::Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
                let said = match step {
                    1 => vec![egui::Event::Text(typed.into())],
                    2 => vec![key],
                    _ => vec![],
                };
                let _ = ctx.run(egui::RawInput { events: said, ..Default::default() }, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        if names == 0 && step == 0 {
                            type_in_the_first(ctx);
                        }
                        draw(ui, &[Widget::Input { id: format!("name-{names}"), hint: "A name".into(), value: None }, Widget::Button { id: "again".into(), label: "New game".into() }], &mut values, &mut events);
                    });
                });
                if let Some((id, v)) = events.pop() {
                    assert_eq!((id.as_str(), v), (wants, json!(typed)));
                    names += 1;
                }
            }
        }
        assert_eq!(names, 3);
        assert!(!same_box("name-1", "name-1") && !same_box("minutes", "hours") && !same_box("day-1", "name-2"));
    }

    /// Each of Pyr's own icons that a manifest can name is there to be drawn, and none of them comes out as the one for a name nobody knows.
    #[test]
    fn every_icon_that_can_be_named_is_drawn() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let drawn = |name: &str| {
            let out = ctx.run(egui::RawInput::default(), |ctx| {
                icon(&ctx.debug_painter(), Rect::from_min_size(pos2(10.0, 10.0), vec2(24.0, 24.0)), name, Color32::WHITE);
            });
            // (Where each is on the picture they're all kept on; or, one that's drawn out of bars, those.)
            out.shapes
                .iter()
                .map(|s| match &s.shape {
                    egui::Shape::Mesh(m) => format!("{:?}", m.vertices.iter().map(|v| (v.uv.x.to_bits(), v.uv.y.to_bits())).collect::<Vec<_>>()),
                    other => format!("{other:?}"),
                })
                .collect::<Vec<_>>()
        };
        let _ = drawn("puzzle");
        let unknown = drawn("nobody-knows-this-one");
        assert_eq!(unknown, drawn("puzzle"));
        for name in pyr_proto::made::ICONS.iter().filter(|n| **n != "puzzle") {
            let its = drawn(name);
            assert!(!its.is_empty(), "{name}");
            assert_ne!(its, unknown, "{name}");
        }
    }
}
