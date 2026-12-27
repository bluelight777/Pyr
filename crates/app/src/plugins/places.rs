//! Where plugins made in the Studio show in Pyr (0.17.0): their buttons by the message box, their lines in a message's menu, the
//! box that opens from either, a card over the channels, a column beside the chat, and windows. What's in them is drawn with
//! Pyr's own buttons and words (`studio::little::draw`), so it fits whatever skin is worn.

use std::sync::Arc;

use eframe::egui::{self, Align2, Key, Rect, RichText, Stroke, pos2, vec2};
use pyr_engine::Engine;
use pyr_engine::notes::Note;
use pyr_engine::state::{AppState, ServerView};
use pyr_proto::control::{Channel, ChannelId, Message};
use serde_json::{Value, json};

use super::addon::{Place, Request};
use super::scripts::{From, Hands};
use crate::app::{PyrApp, icon_button};
use crate::studio::little;
use crate::{icons, theme};

/// What Pyr does for them while there's no window to.
struct ForThem {
    engine: Arc<Engine>,
    ctx: egui::Context,
}

impl Hands for ForThem {
    fn rings(&self, note: Note) {
        self.engine.shared.rings(note);
    }

    fn ping(&self, name: &str, text: &str) {
        self.engine.shared.state.write().toast(format!("{name}: {text}"), false);
        self.rings(Note::of_an_app(name, text));
        self.repaint();
    }

    fn toast(&self, text: &str) {
        self.engine.shared.state.write().toast(text, false);
        self.repaint();
    }

    fn repaint(&self) {
        self.ctx.request_repaint();
    }
}

/// Emoji to go under a message of mine that a plugin wrote, once it's there.
pub(crate) struct ToReact {
    pub key: String,
    pub channel: ChannelId,
    pub text: String,
    pub emoji: Vec<String>,
    pub since: std::time::Instant,
}

fn place(st: &AppState, s: &ServerView, ch: &Channel) -> Place {
    Place { me: st.my_name.clone(), server: s.info.name.clone(), channel: ch.name.clone() }
}

/// A message, as a plugin's told of it.
fn told(s: &ServerView, m: &Message) -> Value {
    json!({ "id": m.id, "from": s.member_name(&m.author), "text": m.content, "at": m.created_at })
}

impl PyrApp {
    /// Puts the emoji a plugin asked for under what it had me send, as soon as that's there.
    pub(crate) fn react_to_sent(&mut self, acts: &mut Vec<crate::app::Act>) {
        if self.to_react.is_empty() {
            return;
        }
        let engine = self.engine.clone();
        let st = engine.state();
        self.to_react.retain(|t| {
            let log = st.server(&t.key).and_then(|s| s.logs.get(&t.channel));
            // (The newest of mine that says that and has nothing under it yet.)
            let there = log.and_then(|l| l.messages.iter().rev().take(20).find(|m| m.author == st.my_uid && m.content.trim() == t.text.trim() && m.reactions.is_empty()));
            if let Some(m) = there {
                acts.extend(t.emoji.iter().map(|e| crate::app::Act::React { key: t.key.clone(), id: m.id, emoji: e.clone(), add: true }));
            }
            there.is_none() && t.since.elapsed() < std::time::Duration::from_secs(20)
        });
    }

    /// Each frame, before anything's asked of them, and with the window away too: they have who makes their sounds and says what they've to say from before the first
    /// of them starts, and a say in pings while one of them wants it. (It was only on Pyr's full pages, and only with none of them on yet: a Pyr that opened in
    /// the tray or folded rang no reminder.)
    pub(crate) fn plugins_hear(&mut self, ctx: &egui::Context) {
        if !self.hands_given {
            self.hands_given = true;
            self.plugins.scripts.hands(Arc::new(ForThem { engine: self.engine.clone(), ctx: ctx.clone() }));
        }
        let hears = self.plugins.scripts.hears_pings();
        if hears != self.pings_heard {
            self.pings_heard = hears;
            let to = self.plugins.scripts.pinged().filter(|_| hears);
            *self.engine.shared.ping_to.lock() = to.map(|f| Box::new(f) as Box<dyn Fn(Value, Note) -> bool + Send + Sync>);
        }
    }

    /// Each of the window's frames, on any page and folded too: they're told what's new in the open channel, and what's open of theirs is drawn.
    pub(crate) fn plugins_at_work(&mut self, ctx: &egui::Context, st: &AppState) {
        if self.plugins.scripts.on.is_empty() {
            return;
        }
        let (place, here) = self.addon_place(st);
        if let Some((key, channel)) = &here
            && let Some(s) = st.server(key)
            && let Some(log) = s.logs.get(channel).filter(|l| l.loaded)
        {
            let last = log.messages.last().map_or(0, |m| m.id);
            self.plugins.scripts.reads_from(key, *channel, last);
            self.plugins.scripts.reads(key, *channel, log.messages.iter().filter(|m| !st.blocked.contains(&m.author)).map(|m| (m.id, told(s, m))), &place);
        }
        self.plugin_box(ctx, &place, here.clone());
        self.plugin_windows(ctx, &place, here);
    }

    /// Their buttons by the message box, as many as there's room for. (`room`: how wide what's typed in may get at the least.)
    pub(crate) fn plugin_buttons(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, ch: &Channel, all: &[(String, super::addon::Handle)]) {
        for (id, b) in all {
            let open = self.plugins.scripts.open.as_ref().is_some_and(|o| o.id == *id && o.up);
            let resp = icon_button(ui, 30.0, if b.tip.is_empty() { &b.id } else { &b.tip }, open, |p, r, c| little::icon(p, r.shrink(1.0), &b.icon, c));
            if resp.clicked() {
                if open {
                    self.plugins.scripts.open = None;
                } else {
                    let at = pos2(resp.rect.right() + 4.0, resp.rect.top() - 12.0);
                    self.plugins.scripts.ask(id, Request::Button { id: b.id.clone() }, From::Button(at), place(st, s, ch), Some((s.key.clone(), ch.id)));
                }
            }
        }
    }

    /// Their lines in a message's menu.
    pub(crate) fn plugin_items(&mut self, ui: &mut egui::Ui, st: &AppState, s: &ServerView, m: &Message) {
        let mut all = self.plugins.scripts.menus();
        all.retain(|(_, h)| h.is_for(&m.content));
        if all.is_empty() {
            return;
        }
        ui.separator();
        for (id, h) in all {
            let icon = self.plugins.scripts.get(&id).map_or(icons::puzzle as crate::menu::Icon, |o| little::icon_named(&o.manifest.icon));
            if crate::menu::item(ui, icon, h.words.clone()).clicked() {
                let at = ui.input(|i| i.pointer.interact_pos()).unwrap_or(ui.min_rect().min);
                let its = s.channel(m.channel_id).map_or_else(|| Place { me: st.my_name.clone(), server: s.info.name.clone(), channel: String::new() }, |c| place(st, s, c));
                self.plugins.scripts.ask(&id, Request::Menu { id: h.id.clone(), message: told(s, m) }, From::Menu(at), its, Some((s.key.clone(), m.channel_id)));
                ui.close();
            }
        }
    }

    /// What's open from a button or a menu.
    fn plugin_box(&mut self, ctx: &egui::Context, place: &Place, here: Option<(String, ChannelId)>) {
        let Some(o) = &mut self.plugins.scripts.open else { return };
        let (id, name, widgets) = (o.id.clone(), o.name.clone(), o.widgets.clone());
        let mut events = Vec::new();
        let area = egui::Area::new(egui::Id::new("plugin-box")).order(egui::Order::Foreground).pivot(if o.up { Align2::RIGHT_BOTTOM } else { Align2::LEFT_TOP }).fixed_pos(o.at).constrain(true);
        let shown = area.show(ctx, |ui| {
            let shadow = egui::epaint::Shadow { offset: [0, 8], blur: 28, spread: 0, color: egui::Color32::from_black_alpha(110) };
            egui::Frame::new().fill(theme::SIDE()).stroke(Stroke::new(1.0f32, theme::LINE())).corner_radius(theme::r(12)).inner_margin(16.0).shadow(shadow).show(ui, |ui| {
                ui.set_width(286.0);
                egui::ScrollArea::vertical().max_height((ctx.content_rect().height() * 0.6).max(200.0)).show(ui, |ui| {
                    // (Pressed to be filled in: what's typed goes in its first box, not in the message.)
                    if !o.begun && !ui.is_sizing_pass() {
                        o.begun = true;
                        little::type_in_the_first(ui.ctx());
                    }
                    little::draw(ui, &widgets, &mut o.values, &mut events);
                });
                ui.add_space(2.0);
                ui.label(RichText::new(name).font(theme::font(11.5)).color(theme::DIM()));
            });
        });
        self.ui.over_program.push(super::programs::Card { rect: shown.response.rect, round: 12.0 });
        let values = Value::Object(o.values.clone().into_iter().collect());
        let r = shown.response.rect;
        // (Not at the press it was opened with, and a list that's open from it goes over its edge.)
        let elsewhere = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !r.expand(6.0).contains(p))) && !egui::Popup::is_any_open(ctx);
        if elsewhere || ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.plugins.scripts.open = None;
            return;
        }
        if let Some((what, value)) = events.into_iter().next().filter(|_| !self.plugins.scripts.busy(&id)) {
            self.plugins.scripts.ask(&id, Request::Did { id: what, value, values }, From::Box, place.clone(), here);
        }
    }

    /// One panel, wherever it is: what it drew last, and what's done in it.
    fn plugin_panel(&mut self, ui: &mut egui::Ui, id: &str, at: &str, place: &Place, here: Option<(String, ChannelId)>) {
        let mut events = Vec::new();
        let Some(p) = self.plugins.scripts.panel(id, at, place) else { return };
        if let Some(e) = &p.wrong {
            ui.add(egui::Label::new(RichText::new(e).font(theme::font(13.0)).color(theme::MUTED())).wrap());
        }
        let widgets = p.widgets.clone();
        little::draw(ui, &widgets, &mut p.values, &mut events);
        let values = Value::Object(p.values.clone().into_iter().collect());
        if let Some(next) = self.plugins.scripts.next(id, at) {
            ui.ctx().request_repaint_after(next);
        }
        if let Some((what, value)) = events.into_iter().next().filter(|_| !self.plugins.scripts.busy(id)) {
            self.plugins.scripts.ask(id, Request::Did { id: what, value, values }, From::Panel(at.to_string()), place.clone(), here);
        }
    }

    /// Those with a panel there, by name.
    fn with_panel(&self, at: &str) -> Vec<(String, String)> {
        self.plugins.scripts.on.iter().filter(|o| o.panel_at(at)).map(|o| (o.id.clone(), o.name().to_string())).collect()
    }

    /// Their cards over the channels.
    pub(crate) fn plugin_cards(&mut self, ui: &mut egui::Ui, st: &AppState) {
        let all = self.with_panel("channels");
        if all.is_empty() {
            return;
        }
        let (place, here) = self.addon_place(st);
        for (id, _) in all {
            egui::Frame::new().fill(theme::ELEV()).corner_radius(theme::r(9)).inner_margin(11.0).outer_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.push_id(("plugin-card", &id), |ui| self.plugin_panel(ui, &id, "channels", &place, here.clone()));
            });
        }
    }

    /// Their column beside the chat, if any of them has one and there's room for it.
    pub(crate) fn plugin_column(&mut self, ctx: &egui::Context, st: &AppState) {
        let all = self.with_panel("side");
        if all.is_empty() || self.plugin_column_off || !column_fits(ctx) {
            return;
        }
        let (place, here) = self.addon_place(st);
        egui::SidePanel::right("plugin-column").exact_width(248.0).resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(theme::panel(theme::SIDE(), false)).inner_margin(egui::Margin { left: 14, right: 12, top: 10, bottom: 10 })).show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                for (i, (id, name)) in all.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(name).font(theme::bold_font(12.5)).color(theme::MUTED()));
                        if i == 0 {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if icon_button(ui, 24.0, "Hide this column", false, icons::close).clicked() {
                                    self.plugin_column_off = true;
                                }
                            });
                        }
                    });
                    ui.add_space(6.0);
                    ui.push_id(("plugin-side", id), |ui| self.plugin_panel(ui, id, "side", &place, here.clone()));
                    ui.add_space(16.0);
                }
            });
        });
    }

    /// Whether there's a column of theirs that can't be seen: it's been hidden, or there's no room for it. A button by the members' brings it back, or up in
    /// windows. (Half of a screen that's 1920 across has no room for it: Scoreboard was switched on, and nowhere.)
    pub(crate) fn plugin_column_hidden(&self, ctx: &egui::Context) -> bool {
        (self.plugin_column_off || !column_fits(ctx)) && !self.plugins.scripts.sides_up && self.plugins.scripts.on.iter().any(|o| o.panel_at("side"))
    }

    pub(crate) fn show_plugin_column(&mut self, ctx: &egui::Context) {
        // (Not hidden any more, either way: up in windows for want of room, they were nowhere once there was some.)
        self.plugin_column_off = false;
        self.plugins.scripts.sides_up = !column_fits(ctx);
    }

    /// Where a plugin's window opens the first time: at the top right, over the members, each a step off the one before it. On the Library's page of them it's low
    /// and to the left of what's said of the one that's picked: it opened over the switch it had just come out of.
    pub(super) fn window_opens_at(&self, ctx: &egui::Context, nth: usize) -> egui::Pos2 {
        first_at(ctx.content_rect(), self.plugins.beside.filter(|(pass, _)| pass + 5 >= ctx.cumulative_pass_nr()).map(|b| b.1), nth)
    }

    fn plugin_windows(&mut self, ctx: &egui::Context, place: &Place, here: Option<(String, ChannelId)>) {
        // (Those that go beside the chat too, where there's no room there. Once there is, that's where they are.)
        self.plugins.scripts.sides_up &= !column_fits(ctx);
        let sides: Vec<String> = if self.plugins.scripts.sides_up { self.with_panel("side").into_iter().map(|(id, _)| id).collect() } else { Vec::new() };
        let all = self.plugins.scripts.windows.iter().map(|id| (id.clone(), "window")).chain(sides.into_iter().map(|id| (id, "side"))).collect::<Vec<_>>();
        for (nth, (id, at)) in all.into_iter().enumerate() {
            let Some(name) = self.plugins.scripts.get(&id).map(|o| o.name().to_string()) else { continue };
            let mut open = true;
            let shown = egui::Window::new(RichText::new(name).font(theme::bold_font(15.0)))
                .id(egui::Id::new(("plugin-window", &id, at)))
                .open(&mut open)
                .resizable([true, false])
                .default_width(300.0)
                .min_width(220.0)
                .default_pos(self.window_opens_at(ctx, nth))
                .frame(egui::Frame::window(&ctx.style()).fill(theme::SIDE()).inner_margin(14))
                .show(ctx, |ui| {
                    // (As tall as what's in it, up to what Pyr's window has room for: a long one's end couldn't be reached.)
                    egui::ScrollArea::vertical().max_height((ctx.content_rect().height() - 170.0).max(120.0)).auto_shrink([false, true]).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        self.plugin_panel(ui, &id, at, place, here.clone());
                    });
                });
            // (Seen through a game that's open, too.)
            if let Some(w) = &shown {
                self.ui.over_program.push(super::programs::Card { rect: w.response.rect, round: ctx.style().visuals.window_corner_radius.nw as f32 });
            }
            if !open && at == "side" {
                self.plugins.scripts.sides_up = false;
            } else if !open {
                self.plugins.scripts.windows.retain(|w| *w != id);
            }
        }
    }
}

/// Whether there's room for a column of theirs beside the chat.
fn column_fits(ctx: &egui::Context) -> bool {
    ctx.content_rect().width() >= 980.0
}

fn first_at(all: Rect, beside: Option<f32>, nth: usize) -> egui::Pos2 {
    let step = (nth % 6) as f32 * 28.0;
    match beside {
        Some(left) => pos2((left - 348.0 - step).max(all.left() + 84.0), (all.bottom() - 330.0 - step).max(all.top() + 90.0)),
        None => pos2(all.right() - 380.0 - step, all.top() + 90.0 + step),
    }
}

/// Pyr's window, small, with what a plugin changes lit up: its picture on its card.
pub fn lit(p: &egui::Painter, r: Rect, parts: &[pyr_proto::made::Part]) {
    use pyr_proto::made::Part;
    let dim = theme::mix(theme::ELEV2(), theme::MUTED(), 0.16);
    let faint = theme::mix(dim, theme::MUTED(), 0.4);
    let (w, h) = (r.width(), r.height());
    let at = |x: f32, y: f32, ww: f32, hh: f32| Rect::from_min_size(r.min + vec2(x * w, y * h), vec2(ww * w, hh * h));
    let lines = |q: Rect, n: usize, c: egui::Color32| {
        for i in 0..n {
            let l = [0.66, 0.44, 0.72, 0.4][i % 4] * (q.width() - 6.0);
            p.rect_filled(Rect::from_min_size(q.min + vec2(4.0, 6.0 + i as f32 * 8.0), vec2(l, 2.5)), theme::r(1), c);
        }
    };
    let part = |q: Rect, is: Part, n: usize| {
        let on = parts.contains(&is);
        if on {
            for (g, a) in [(5.0, 14), (2.5, 30)] {
                let e = theme::EMBER();
                p.rect_filled(q.expand(g), theme::r(5), egui::Color32::from_rgba_unmultiplied(e.r(), e.g(), e.b(), a));
            }
        }
        p.rect_filled(q, theme::r(3), if on { theme::EMBER() } else { dim });
        lines(q, n, if on { theme::mix(theme::EMBER(), egui::Color32::WHITE, 0.4) } else { faint });
    };
    p.rect_filled(at(0.0, 0.0, 0.09, 1.0), theme::r(3), dim);
    part(at(0.12, 0.0, 0.2, 1.0), Part::Channels, 4);
    part(at(0.35, 0.0, 0.4, 0.78), Part::Chat, 3);
    part(at(0.35, 0.84, 0.4, 0.16), Part::MessageBox, 0);
    part(at(0.78, 0.0, 0.22, 1.0), Part::Side, 0);
    if parts.contains(&Part::Pings) {
        let c = r.right_top() + vec2(-2.0, 3.0);
        p.circle_filled(c, 7.0, theme::EMBER());
        p.circle_filled(c, 2.6, theme::mix(theme::EMBER(), egui::Color32::BLACK, 0.6));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plugin's window opens inside Pyr's, whatever its size, clear of what's said of the picked one on the Library's page, and no two in the same place.
    #[test]
    fn a_plugins_window_opens_where_its_switch_can_still_be_reached() {
        for (w, h) in [(1600.0, 1000.0), (1280.0, 720.0), (960.0, 540.0)] {
            let all = Rect::from_min_size(egui::Pos2::ZERO, vec2(w, h));
            for beside in [None, Some(w - 360.0)] {
                let at: Vec<egui::Pos2> = (0..6).map(|n| first_at(all, beside, n)).collect();
                for (n, p) in at.iter().enumerate() {
                    assert!(all.shrink2(vec2(20.0, 80.0)).contains(*p), "{w} × {h}, {beside:?}, {n}: {p:?}");
                    // (300 wide, and 14 on each side.)
                    assert!(p.x + 328.0 < w && beside.is_none_or(|left| p.x + 328.0 < left), "{w} × {h}, {beside:?}, {n}: {p:?}");
                    assert!(at.iter().skip(n + 1).all(|q| q != p), "{w} × {h}, {beside:?}: two at {p:?}");
                }
            }
        }
    }
}
