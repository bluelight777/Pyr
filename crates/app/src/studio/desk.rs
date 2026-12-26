//! A project that's open: what's said about it to an AI and its code on the left, itself running in the middle, and what it may
//! use and what it is in the Library on the right.

use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Align2, Color32, CornerRadius, CursorIcon, Key, LayerId, Layout, Order, Rect, RichText, Sense, Stroke, StrokeKind, UiBuilder, pos2, vec2};
use pyr_engine::state::AppState;
use pyr_engine::studio::{Sort, Who};
use pyr_proto::made::{self, CANS, What};

use super::pages::{Stands, pill, sort_icon, stands, told};
use super::running::Asked;
use super::stage::{Now, Photo, Stage, Went};
use super::{Side, code, friends};
use crate::app::{Act, PyrApp};
use crate::settings::paint_switch;
use crate::{icons, theme};

const GAP: f32 = 14.0;
/// And the margin in each (a scroll bar has its place there: `scrolls`).
const EDGE: f32 = 14.0;
/// Not right, and not refused for it either.
pub const AMBER: Color32 = Color32::from_rgb(0xe2, 0xa0, 0x3c);

pub fn card(p: &egui::Painter, r: Rect) {
    p.rect_filled(r, theme::r(12), theme::mix(theme::ELEV(), theme::MAIN(), 0.35));
    p.rect_stroke(r, theme::r(12), Stroke::new(1.0f32, theme::LINE()), StrokeKind::Inside);
}

pub fn small(text: &str) -> RichText {
    RichText::new(text).font(theme::bold_font(13.5)).color(theme::MUTED())
}

/// Where something's written in: a little darker than the card it's on.
fn well() -> Color32 {
    theme::mix(theme::SIDE(), Color32::BLACK, 0.18)
}

pub fn use_icon(p: &egui::Painter, r: Rect, key: &str) {
    let c = theme::EMBER();
    match key {
        "call" => icons::people(p, r, c),
        "together" => icons::add_person(p, r, c),
        "saves" => icons::download(p, r, c, 0.0),
        "sound" => icons::speaker(p, r, c),
        "internet" => icons::globe(p, r, c),
        "chat" => icons::chat(p, r, c),
        "commands" => icons::keyboard(p, r, c),
        "button" => icons::plus(p, r, c, 2.0),
        "menu" => icons::more(p, r, c),
        "panel" => icons::window(p, r, c),
        "pings" => icons::bell(p, r, c),
        "messages" => icons::eye(p, r, c),
        _ => icons::puzzle(p, r, c),
    }
}

/// Whether an AI's writing in it. (One that listens, that said it was done or that's been still for a minute, isn't.)
pub(super) fn at_work(g: &pyr_engine::studio::door::Guest) -> bool {
    g.works && !g.listens && (g.busy || g.last.elapsed() < Duration::from_secs(60))
}

impl PyrApp {
    /// The page of the project that's open.
    pub(crate) fn studio_desk(&mut self, ctx: &egui::Context, st: &AppState, acts: &mut Vec<Act>) {
        let Some(stage) = self.studio.stage.clone() else { return };
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::panel(theme::MAIN(), true)).inner_margin(egui::Margin::symmetric(22, 16))).show(ctx, |ui| {
            self.desk_head(ui, st, &stage, acts);
            ui.add_space(12.0);
            let all = ui.available_rect_before_wrap();
            // (Not so narrow that the longest of what it may use, "Writing in the chat", runs into its switch.)
            let right = (all.width() * 0.26).clamp(240.0, 288.0);
            let left = (all.width() * 0.29).clamp(280.0, 440.0);
            let l = Rect::from_min_size(all.min, vec2(left, all.height()));
            let r = Rect::from_min_max(pos2(all.right() - right, all.top()), all.max);
            let m = Rect::from_min_max(pos2(l.right() + GAP, all.top()), pos2(r.left() - GAP, all.bottom()));
            let inside = |ui: &mut egui::Ui, r: Rect, id: &str| {
                card(ui.painter(), r);
                let mut c = ui.new_child(UiBuilder::new().id_salt(id).max_rect(r.shrink(EDGE)).layout(Layout::top_down(Align::Min)));
                c.set_clip_rect(r.intersect(ui.clip_rect()));
                c
            };
            // (Played by three, side by side, there was little left of it between what's said and what it uses.)
            let big = self.studio.big && stage.now().project.sort == Sort::App;
            if !big {
                let mut c = inside(ui, l, "desk-left");
                self.desk_left(&mut c, &stage);
            }
            let mut c = inside(ui, if big { all } else { m }, "desk-middle");
            self.desk_middle(&mut c, st, &stage);
            if !big {
                let mut c = inside(ui, r, "desk-right");
                self.desk_right(&mut c, &stage);
            }
        });
        self.desk_asks(ctx, &stage);
        self.desk_share(ctx, st, &stage);
        self.desk_publish(ctx, st, &stage);
        self.desk_connect(ctx);
    }

    fn desk_head(&mut self, ui: &mut egui::Ui, st: &AppState, stage: &Arc<Stage>, acts: &mut Vec<Act>) {
        let (name, sort, sent, starting, right, went) = {
            let n = stage.now();
            (n.looked.name.clone(), n.project.sort, n.about.sent.last().map(|s| s.number), Stage::starting(&n), n.looked.problems.is_empty(), n.went())
        };
        // (A plugin that doesn't start here doesn't start anywhere. An app may only want what this PC hasn't got.)
        let ok = right && !(sort == Sort::Plugin && went == Went::Not);
        ui.horizontal(|ui| {
            ui.set_height(40.0);
            let (r, back) = ui.allocate_exact_size(vec2(82.0, 34.0), Sense::click());
            let c = if back.hovered() { theme::TEXT() } else { theme::MUTED() };
            let m = pos2(r.left() + 8.0, r.center().y);
            ui.painter().add(egui::Shape::line(vec![m + vec2(3.0, -5.5), m + vec2(-2.5, 0.0), m + vec2(3.0, 5.5)], Stroke::new(2.0f32, c)));
            ui.painter().text(pos2(r.left() + 22.0, r.center().y), Align2::LEFT_CENTER, "Studio", theme::bold_font(15.0), c);
            if back.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                self.studio.close();
                return;
            }
            // (Cut short if it's long: "Publish" was pushed off a narrow window's edge by it.)
            let others = 98.0 + if super::Studio::can_share(sort) || sort == Sort::Skin { 166.0 } else { 0.0 } + 230.0;
            let g = crate::plugins::shelf::few_lines(ui, &name, theme::bold_font(23.0), theme::TEXT(), (ui.available_width() - others).max(60.0), 1);
            let (r, title) = ui.allocate_exact_size(vec2(g.size().x, 34.0), Sense::hover());
            if g.text().trim_end_matches('…') != name {
                title.on_hover_text(&name);
            }
            ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, theme::TEXT());
            pill(ui, sort.name(), theme::ELEV2(), theme::TEXT());
            stands(st, sent).pill(ui);
            let typing = self.studio.open.as_ref().is_some_and(|o| o.typed.is_some());
            ui.label(RichText::new(if typing || starting { "Saving…" } else { "Saved" }).color(theme::DIM()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let b = ui.add_enabled(ok, theme::primary_button("Publish").min_size(vec2(98.0, 38.0)));
                if b.on_hover_text("Send it to Firelit Games, for the Pyr Library").on_disabled_hover_text(if right { "It doesn't start yet: what went wrong is said under it" } else { "There's something to put right first" }).clicked() {
                    self.studio.publish = true;
                    // (Said of each that's sent, and not of whatever's sent after it. One that's on its way yet is seen to go.)
                    if !self.studio.sends() {
                        (self.studio.came, self.studio.agree) = (None, false);
                    }
                    acts.push(Act::MySubmissions);
                }
                if sort == Sort::Skin {
                    self.skin_kept(ui, stage);
                }
                if super::Studio::can_share(sort) {
                    let t = ui.add(egui::Button::new(RichText::new("Try it with friends").font(theme::bold_font(14.5)).color(theme::TEXT())).fill(theme::ELEV2()).corner_radius(theme::r(8)).min_size(vec2(158.0, 38.0)));
                    if t.on_hover_text("Hand it to people you pick, to run on their Pyr").on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        self.studio.share = Some(Default::default());
                    }
                }
            });
        });
        // (What was wrong with it was only to be read on another page: here it's what's to be done next.)
        if let Some(note) = told(st, sent) {
            let back = stands(st, sent) == Stands::SentBack;
            let c = if back { theme::LIVE() } else { theme::MUTED() };
            let words = format!("{} {note}", if back { "Firelit Games sent it back:" } else { "Firelit Games:" });
            let w = ui.available_width();
            let g = crate::plugins::shelf::few_lines(ui, &words, theme::font(14.5), theme::TEXT(), w - 34.0, 3);
            ui.add_space(4.0);
            let (r, whole) = ui.allocate_exact_size(vec2(w, g.size().y + 16.0), Sense::hover());
            ui.painter().rect_filled(r, theme::r(8), theme::mix(theme::ELEV(), c, 0.16));
            ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(4.0, r.height())), theme::r(2), c);
            ui.painter().galley(pos2(r.left() + 17.0, r.top() + 8.0), g, theme::TEXT());
            whole.on_hover_text(&words);
        }
    }

    // ----- the left: said to an AI, or written ---------------------------------------------------------------------------

    fn desk_left(&mut self, ui: &mut egui::Ui, stage: &Arc<Stage>) {
        let w = ui.available_width();
        let (r, _) = ui.allocate_exact_size(vec2(w, 40.0), Sense::hover());
        ui.painter().rect_filled(r, theme::r(9), well());
        for (i, (side, label)) in [(Side::Say, "Say it"), (Side::Code, "Code"), (Side::Files, "Art & files")].into_iter().enumerate() {
            let t = Rect::from_min_size(pos2(r.left() + 3.0 + i as f32 * (w - 6.0) / 3.0, r.top() + 3.0), vec2((w - 6.0) / 3.0, 34.0));
            let resp = ui.interact(t, ui.id().with(("desk-tab", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let on = self.studio.side == side;
            if on {
                ui.painter().rect_filled(t, theme::r(7), theme::ELEV2());
            }
            ui.painter().text(t.center(), Align2::CENTER_CENTER, label, theme::bold_font(14.0), if on || resp.hovered() { theme::TEXT() } else { theme::MUTED() });
            if resp.clicked() {
                self.studio.side = side;
            }
        }
        ui.add_space(12.0);
        match self.studio.side {
            Side::Say => self.desk_say(ui, stage),
            Side::Code => self.desk_code(ui, stage),
            Side::Files => self.desk_files(ui, stage),
        }
    }

    /// Whether an AI's there, as a light: grey for none, a ring for one that's here and hasn't been told to work, green for one
    /// that listens, and beating while it's at work.
    fn desk_light(&mut self, ui: &mut egui::Ui, guest: Option<&pyr_engine::studio::door::Guest>) {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
        let (who, listens, works) = guest.map_or((None, false, false), |g| (Some(g.who.as_str()), g.listens, g.works));
        // (How long it's been at it, once that's a while: a whole game takes it minutes, and it says nothing in the middle of one.)
        let been = guest.and_then(|g| g.at_it).map(|t| t.elapsed().as_secs()).filter(|s| works && *s >= 10).map(|s| format!(" · {}:{:02}", s / 60, s % 60)).unwrap_or_default();
        let words = match who {
            Some(w) if listens => format!("{w} is connected"),
            Some(w) if works => format!("{w} is working{been}"),
            Some(w) => format!("{w} is here"),
            None => match self.studio.coming.filter(|c| c.on_its_way()) {
                Some(c) => format!("{} is coming…", c.name),
                None => "No AI connected".to_string(),
            },
        };
        let to_do = if works { "Change" } else if who.is_some() { "Start" } else { "Connect" };
        // (With no room for all of it, its name: the light says the rest, and so does resting on it.)
        let long = |t: &str, f: egui::FontId| crate::plugins::shelf::few_lines(ui, t, f, theme::TEXT(), f32::INFINITY, 1).size().x;
        let room = r.width() - 28.0 - long(to_do, theme::bold_font(13.5)) - 24.0;
        let short = who.filter(|_| long(&words, theme::bold_font(14.0)) > room).map(|w| format!("{w}{been}"));
        let line = crate::plugins::shelf::few_lines(ui, short.as_deref().unwrap_or(&words), theme::bold_font(14.0), theme::TEXT(), room, 1);
        let resp = if short.is_some() { resp.on_hover_text(&words) } else { resp };
        let p = ui.painter().clone();
        if resp.hovered() {
            p.rect_filled(r, theme::r(8), theme::ELEV());
        }
        let c = pos2(r.left() + 12.0, r.center().y);
        let light = if who.is_some() { theme::ONLINE() } else { theme::DIM() };
        if works {
            let beat = if listens { 0.6 } else { ((ui.input(|i| i.time) * 3.0).sin() as f32 + 1.0) / 2.0 };
            p.circle_filled(c, 9.0, theme::mix(theme::ELEV(), light, 0.15 + 0.25 * beat));
            if !listens {
                ui.ctx().request_repaint_after(Duration::from_millis(60));
            }
        }
        if who.is_some() && !works {
            p.circle_stroke(c, 4.5, Stroke::new(1.8f32, light));
        } else {
            p.circle_filled(c, 5.0, light);
        }
        p.galley(pos2(r.left() + 28.0, r.center().y - line.size().y / 2.0), line, theme::TEXT());
        p.text(pos2(r.right() - 10.0, r.center().y), Align2::RIGHT_CENTER, to_do, theme::bold_font(13.5), theme::LINK());
        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            self.studio.show_connect(ui.ctx());
        }
    }

    /// One that's on in their own Pyr lets go of what it has saved: that may be put back with the rest. It begins again as the project does.
    /// (`goes`: what's to be done meanwhile. Where that isn't, one's on its way already, say, it goes on as it was: it stayed off with its switch on.)
    fn own_rests(&mut self, stage: &Arc<Stage>, goes: impl FnOnce(&Arc<Stage>) -> bool) {
        let id = stage.now().project.id.clone();
        self.plugins.own_rests(&id);
        if !goes(stage) && self.plugins.own_on(&id) {
            self.plugins.own_goes_on(&id);
        }
    }

    fn desk_say(&mut self, ui: &mut egui::Ui, stage: &Arc<Stage>) {
        // (Of two that are here, the one that works is the one that's shown.)
        let mut guests = stage.door.lock().as_ref().map(|d| d.guests()).unwrap_or_default();
        guests.sort_by_key(|g| (g.works, g.since));
        let listens = guests.iter().any(|g| g.listens);
        self.desk_light(ui, guests.last());
        let idle = guests.last().filter(|g| !g.works).map(|g| g.who.clone());
        guests.retain(|g| g.works);
        ui.add_space(8.0);
        let (talk, asks, can_go_back, can_go_on, sort, then) = {
            let n = stage.now();
            (n.about.talk.clone(), n.ask.is_some(), n.can_go_back, n.can_go_on, n.project.sort, n.then)
        };
        let box_h = 76.0;
        let room = ui.available_height() - box_h - 8.0;
        scrolls(ui, egui::ScrollArea::vertical().id_salt("studio-talk").max_height(room).min_scrolled_height(room).auto_shrink([false, false]).stick_to_bottom(true), |ui| {
            if talk.is_empty() {
                ui.add_space(6.0);
                let such = match sort {
                    Sort::App => "Say what it should be: “A trivia game for when we're in a call. Ten questions, everyone answers at once.”",
                    Sort::Plugin => "Say what it should do: “A button by the message box that starts a poll. Everyone votes with a reaction.”",
                    Sort::Skin => "Say how it should look: “A night in the mountains, dark blue, with a green glow.”",
                };
                ui.label(RichText::new(such).color(theme::MUTED()));
                ui.add_space(8.0);
                let by_hand = if sort == Sort::Skin { "pick its colors and its picture on the right" } else { "write it yourself under Code" };
                let then = match &idle {
                    Some(who) => format!("Press Start to put {who} to work, or {by_hand}."),
                    None if guests.is_empty() => format!("Connect an AI of your own first, or {by_hand}."),
                    None => "It'll be running right there as it goes.".into(),
                };
                ui.label(RichText::new(then).color(theme::DIM()));
            }
            talked(ui, &talk);
            if stage.waits() {
                let when = if idle.is_some() { "It'll hear that once you've pressed Start." } else if guests.is_empty() { "It'll hear that as soon as it's connected." } else { "It'll hear that once it's done with what it's at." };
                ui.label(RichText::new(when).font(theme::font(13.0)).color(theme::DIM()));
            } else if !guests.is_empty() && !listens && !asks && talk.last().is_some_and(|l| l.who != Who::Ai) {
                dots(ui);
            }
            // (Not while an AI's writing in it.)
            let writes = guests.iter().any(at_work);
            if (can_go_back || can_go_on) && !writes {
                ui.horizontal(|ui| {
                    let link = |ui: &mut egui::Ui, words: &str| ui.add(egui::Button::new(RichText::new(words).font(theme::font(13.0)).color(theme::LINK())).frame(false)).clicked();
                    if can_go_back && link(ui, if talk.is_empty() { "Undo" } else { "Undo what it did" }) {
                        self.own_rests(stage, Stage::back);
                    }
                    if can_go_on && link(ui, "Put it back") {
                        self.own_rests(stage, Stage::on);
                    }
                });
            }
            // (Which of the two they want nobody else can know.)
            if let Some(at) = then.filter(|_| !writes) {
                ui.add_space(6.0);
                ui.label(RichText::new("What's saved in it stays as you have it now.").font(theme::font(13.0)).color(theme::MUTED()));
                // (By when: it's there till it's wanted, and there may have been more said and done since.)
                let when = crate::chat::when(at).replacen("Today", "today", 1).replacen("Yesterday", "yesterday", 1);
                let words = RichText::new(format!("Bring back what it had saved before ({when})")).font(theme::font(13.0)).color(theme::LINK());
                if ui.add(egui::Button::new(words).frame(false).wrap()).on_hover_text("What's saved now is kept: you can have that back again").clicked() {
                    self.own_rests(stage, Stage::saved_then);
                }
            }
        });
        // What to say.
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), box_h - 8.0), Sense::hover());
        ui.painter().rect_filled(r, theme::r(10), well());
        let b = Rect::from_center_size(pos2(r.right() - 28.0, r.center().y), vec2(38.0, 38.0));
        let edit = Rect::from_min_max(r.min + vec2(6.0, 4.0), pos2(b.left() - 6.0, r.bottom() - 4.0));
        let hint = if talk.is_empty() { "Say what to make" } else { "Tell it what to change" };
        let new_line = egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, Key::Enter);
        let e = ui.put(edit, egui::TextEdit::multiline(&mut self.studio.talk).hint_text(hint).frame(false).desired_rows(2).return_key(new_line).font(theme::font(15.0)).margin(vec2(8.0, 8.0)));
        let ready = !self.studio.talk.trim().is_empty();
        let send = ui.interact(b, ui.id().with("studio-send"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        ui.painter().rect_filled(b, theme::r(9), if ready { theme::EMBER() } else { theme::ELEV2() });
        icons::send(ui.painter(), b.shrink(10.0), if ready { theme::on_ember() } else { theme::DIM() });
        if ready && (send.clicked() || (e.has_focus() && ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift))) {
            let text = std::mem::take(&mut self.studio.talk);
            stage.tell(&text);
            if guests.is_empty() {
                self.studio.show_connect(ui.ctx());
            }
            e.request_focus();
        }
    }

    fn desk_code(&mut self, ui: &mut egui::Ui, stage: &Arc<Stage>) {
        let ctx = ui.ctx().clone();
        let (files, sort) = {
            let n = stage.now();
            (n.files.clone(), n.project.sort)
        };
        let texts: Vec<&str> = files.iter().map(|f| f.0.as_str()).filter(|p| code::lang(p) != code::Lang::None || p.ends_with(".md") || p.ends_with(".txt")).collect();
        let at = self.studio.open.as_ref().map(|o| o.path.clone());
        if at.as_deref().is_none_or(|a| !files.is_empty() && !files.iter().any(|f| f.0 == a)) {
            let first = match sort {
                Sort::App => "index.html",
                Sort::Plugin => "main.js",
                Sort::Skin => sort.manifest(),
            };
            if let Some(p) = texts.iter().find(|t| **t == first).or(texts.first()) {
                self.studio.read(&ctx, p);
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for t in &texts {
                let on = at.as_deref() == Some(*t);
                let b = egui::Button::new(RichText::new(*t).font(theme::font(13.0)).color(if on { theme::TEXT() } else { theme::MUTED() })).fill(if on { theme::ELEV2() } else { Color32::TRANSPARENT }).corner_radius(theme::r(6));
                if ui.add(b).clicked() && !on {
                    self.studio.write_open();
                    self.studio.read(&ctx, t);
                }
            }
        });
        ui.add_space(8.0);
        let room = ui.available_rect_before_wrap();
        ui.painter().rect_filled(room, theme::r(9), well());
        let Some(o) = &mut self.studio.open else { return };
        let lang = code::lang(&o.path);
        let font = theme::mono(13.0);
        let mut inner = ui.new_child(UiBuilder::new().id_salt("studio-code").max_rect(room.shrink(8.0)));
        egui::ScrollArea::both().id_salt(("studio-code", &o.path)).auto_shrink([false, false]).show(&mut inner, |ui| {
            ui.horizontal_top(|ui| {
                // The lines' numbers, those that are seen.
                let lines = o.text.split('\n').count();
                let (row, digit) = ui.fonts_mut(|f| (f.row_height(&font), f.glyph_width(&font, '0')));
                // (As high as the text's own rows are: to a whole pixel.)
                let row = (row * ui.ctx().pixels_per_point()).round() / ui.ctx().pixels_per_point();
                let wide = digit * lines.to_string().len() as f32;
                let (g, _) = ui.allocate_exact_size(vec2(wide + 8.0, row * lines as f32 + 8.0), Sense::hover());
                let seen = ui.clip_rect();
                let first = ((seen.top() - g.top()) / row).floor().max(0.0) as usize;
                for n in first..lines.min(first + (seen.height() / row) as usize + 2) {
                    ui.painter().text(pos2(g.left() + wide, g.top() + 4.0 + row * n as f32), Align2::RIGHT_TOP, (n + 1).to_string(), font.clone(), theme::mix(theme::SIDE(), theme::DIM(), 0.7));
                }
                let mut layout = |ui: &egui::Ui, text: &dyn egui::TextBuffer, _wrap: f32| code::galley(ui, text.as_str(), lang, &font, f32::INFINITY);
                let e = ui.add(egui::TextEdit::multiline(&mut o.text).code_editor().frame(false).lock_focus(true).margin(vec2(4.0, 4.0)).desired_width(f32::INFINITY).desired_rows(30).layouter(&mut layout));
                if e.changed() {
                    o.typed = Some(Instant::now());
                    let (p, path, text) = (stage.now().project.clone(), o.path.clone(), o.text.clone());
                    o.hand = super::last::keep(super::TYPED, move || {
                        if let Err(e) = p.write(&path, text.as_bytes()) {
                            tracing::warn!("what was typed in the Studio couldn't be written: {e:#}");
                        }
                    });
                }
            });
        });
    }

    fn desk_files(&mut self, ui: &mut egui::Ui, stage: &Arc<Stage>) {
        let (files, sort, dir) = {
            let n = stage.now();
            (n.files.clone(), n.project.sort, n.project.dir.clone())
        };
        // Whatever's dropped on the window goes in.
        for from in ui.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect::<Vec<_>>()) {
            add_file(stage, from);
        }
        ui.label(RichText::new("Pictures, sounds and fonts it uses. Drop them here.").color(theme::MUTED()));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("Add a file…").clicked() {
                crate::images::pick_async(crate::images::PickFor::StudioFile, true, ui.ctx());
            }
            if ui.button("Open its folder").clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(format!("file://{}", dir.display())));
            }
        });
        ui.add_space(10.0);
        scrolls(ui, egui::ScrollArea::vertical().id_salt("studio-files").auto_shrink([false, false]), |ui| {
            for (path, size) in &files {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(r, theme::r(7), theme::ELEV());
                }
                let i = Rect::from_center_size(pos2(r.left() + 14.0, r.center().y), vec2(15.0, 15.0));
                match made::sort_of(path).map(|s| s.0) {
                    Some(made::Sort::Picture) => icons::image(ui.painter(), i, theme::MUTED()),
                    Some(made::Sort::Sound) => icons::speaker(ui.painter(), i, theme::MUTED()),
                    _ => icons::page(ui.painter(), i, theme::ELEV2(), theme::MUTED()),
                }
                let size = if *size < 1000 { format!("{size} B") } else { format!("{} KB", size.div_ceil(1000)) };
                let g = ui.painter().text(pos2(r.right() - 34.0, r.center().y), Align2::RIGHT_CENTER, size, theme::font(12.5), theme::DIM());
                let name = Rect::from_min_max(pos2(r.left() + 30.0, r.top()), pos2(g.left() - 6.0, r.bottom()));
                ui.painter().with_clip_rect(name.intersect(ui.clip_rect())).text(pos2(name.left(), name.center().y), Align2::LEFT_CENTER, path, theme::font(14.0), theme::BODY());
                let bin = Rect::from_center_size(pos2(r.right() - 14.0, r.center().y), vec2(24.0, 24.0));
                if path != sort.manifest() {
                    let t = ui.interact(bin, ui.id().with(("studio-bin", path)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                    if resp.hovered() || t.hovered() {
                        icons::trash(ui.painter(), bin.shrink(5.0), if t.hovered() { theme::LIVE() } else { theme::MUTED() });
                    }
                    if t.on_hover_text("Take it out").clicked() {
                        // (Said once it's done, and whether there's a way back.)
                        stage.take_out(path.clone());
                        continue;
                    }
                }
                if resp.clicked() && code::lang(path) != code::Lang::None {
                    self.studio.write_open();
                    let ctx = ui.ctx().clone();
                    self.studio.read(&ctx, path);
                    self.studio.side = Side::Code;
                }
            }
        });
    }

    // ----- the middle: it, running -----------------------------------------------------------------------------------------

    fn desk_middle(&mut self, ui: &mut egui::Ui, st: &AppState, stage: &Arc<Stage>) {
        let (sort, running, errors, over, starting, apart, id, friends) = {
            let n = stage.now();
            let (running, errors, over) = match (&n.running, &n.trying) {
                (Some(r), _) => (r.ready && r.over.is_none(), n.wrongs(), r.over.clone()),
                (_, Some(t)) => (t.addon.is_some(), t.errors.clone(), None),
                _ => (n.skin.is_some(), Vec::new(), None),
            };
            // (How many pretend friends there are; none, where there's nothing it could make of them.)
            let friends = (n.project.sort == Sort::App && ["together", "call"].iter().any(|u| n.manifest.uses(u)) || n.friends.any()).then(|| n.friends.all().len());
            (n.project.sort, running, errors, over, Stage::starting(&n), n.apart, n.project.id.clone(), friends)
        };
        ui.horizontal(|ui| {
            ui.set_height(24.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (r, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                icons::refresh(ui.painter(), r.shrink(5.0), if resp.hovered() { theme::TEXT() } else { theme::MUTED() }, 0.0);
                if resp.on_hover_text(if sort == Sort::Skin { "Read its files again" } else { "Start it again" }).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    stage.run_again();
                }
                if sort == Sort::App {
                    let big = self.studio.big;
                    ui.add_space(2.0);
                    let (r, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                    icons::fullscreen(ui.painter(), r.shrink(5.0), if resp.hovered() { theme::TEXT() } else { theme::MUTED() }, big);
                    let tip = if big { "What's said, and what it uses, beside it again" } else { "Give it the whole page" };
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip));
                    if resp.on_hover_text(tip).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        self.studio.big = !big;
                    }
                }
                if sort == Sort::Skin {
                    let on = self.studio.wear;
                    ui.add_space(8.0);
                    let (sw, a) = ui.allocate_exact_size(vec2(42.0, 24.0), Sense::click());
                    paint_switch(ui, sw, on, a.hovered(), a.id.with("switch"));
                    let b = ui.add(egui::Label::new(RichText::new("Wear it").font(theme::font(14.5)).color(if on { theme::TEXT() } else { theme::MUTED() })).selectable(false).sense(Sense::click()));
                    if (a | b).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(if on { "Back to your own skin for now" } else { "Pyr's in it for as long as it's open here" }).clicked() {
                        self.studio.wear = !on;
                    }
                }
                // (Whoever makes one wants it in their own Pyr, and not in a little one beside it: without sending it in, and waiting for it to be read.)
                if sort == Sort::Plugin {
                    let on = self.plugins.own_on(&id);
                    ui.add_space(8.0);
                    let (sw, a) = ui.allocate_exact_size(vec2(42.0, 24.0), Sense::click());
                    paint_switch(ui, sw, on, a.hovered(), a.id.with("switch"));
                    let b = ui.add(egui::Label::new(RichText::new("On in your Pyr").font(theme::font(14.5)).color(if on { theme::TEXT() } else { theme::MUTED() })).selectable(false).sense(Sense::click()));
                    if (a | b).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(if on { "Turn it off in your own Pyr" } else if apart { "Use it for real, in your own Pyr: as it was till now, and as your AI has it once that's done" } else { "Use it for real, in your own Pyr, as it is now and after each change" }).clicked() {
                        self.plugins.set_own(&id, !on, apart);
                    }
                }
                // (A game for several couldn't be tried by whoever was making it, till somebody else was there.)
                if let Some(there) = friends.filter(|n| *n < friends::MOST) {
                    ui.add_space(6.0);
                    let words = ui.painter().layout_no_wrap(if there == 0 { "Pretend friend".to_string() } else { "One more".to_string() }, theme::font(14.5), theme::BODY());
                    let wide = ui.available_width() > words.size().x + 150.0;
                    let (r, resp) = ui.allocate_exact_size(vec2(26.0 + if wide { words.size().x + 8.0 } else { 0.0 }, 26.0), Sense::click());
                    let c = if resp.hovered() { theme::TEXT() } else { theme::MUTED() };
                    icons::add_person(ui.painter(), Rect::from_center_size(pos2(r.left() + 13.0, r.center().y), vec2(17.0, 17.0)), c);
                    if wide {
                        ui.painter().galley_with_override_text_color(pos2(r.left() + 28.0, r.center().y - words.size().y / 2.0), words, c);
                    }
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Add a pretend friend"));
                    if resp.on_hover_text("Try it as somebody else too: they're in it with you, on a page of their own beside yours, and it's all on this PC").on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        stage.friends(there + 1, false);
                    }
                }
                // (What there's room for: in a small window it ran on under the switch.)
                ui.add_space(8.0);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                    let c = if !errors.is_empty() { AMBER } else if running { theme::ONLINE() } else { theme::DIM() };
                    ui.painter().circle_filled(r.center(), 5.0, c);
                    let words = match sort {
                        _ if over.is_some() => "It stopped",
                        Sort::Skin if running && self.studio.wear => if ui.available_width() > 140.0 { "All of Pyr wears it" } else { "You're in it" },
                        Sort::Skin if running => "On here alone",
                        _ if running && apart => "Being tried out: what's saved in it now isn't kept",
                        Sort::App if running && friends == Some(1) => "You and a pretend friend",
                        Sort::App if running && friends > Some(1) => "You and pretend friends",
                        Sort::Plugin if running => "Try it here",
                        _ if running => "Running in your Pyr",
                        _ if starting => "Starting…",
                        Sort::Skin => "Not right yet",
                        _ => "Not running",
                    };
                    // (Two letters of it say nothing: there the dot's enough.)
                    if ui.available_width() > 64.0 {
                        ui.add(egui::Label::new(RichText::new(words).font(theme::font(14.5)).color(theme::BODY())).selectable(false).truncate());
                    } else {
                        ui.interact(r.expand(6.0), ui.id().with("how-it-runs"), Sense::hover()).on_hover_text(words);
                    }
                });
            });
        });
        ui.add_space(8.0);
        let room = ui.available_rect_before_wrap();
        // (A long one was cut off at the edge, in the middle of what to do about it.)
        let lines = if errors.len() < 3 { 3 } else { 1 };
        let shown: Vec<_> = errors.iter().rev().take(3).map(|e| crate::plugins::shelf::few_lines(ui, e.lines().next().unwrap_or_default(), theme::mono(12.5), theme::BODY(), room.width() - 24.0, lines)).collect();
        let wrong_h = if shown.is_empty() { 0.0 } else { 44.0 + shown.iter().map(|g| g.size().y + 4.0).sum::<f32>() };
        let main = Rect::from_min_max(room.min, pos2(room.right(), room.bottom() - wrong_h));
        // (Something of Pyr's over it has the pointer.)
        let taken = self.studio.connect_open || self.studio.publish || self.studio.share.is_some() || self.studio.naming.is_some() || self.studio.link.is_some() || self.ui.dialog.is_some() || stage.now().ask.is_some();
        stage.sized(main.size());
        stage.window_is(ui.ctx().content_rect().size());
        let first = first_shape(ui);
        let mut pressed = None;
        match sort {
            Sort::App => {
                let mut n = stage.now();
                let n = &mut *n;
                match (&over, &mut n.running) {
                    (Some(why), _) => {
                        ui.painter().rect_filled(main, theme::r(10), theme::SIDE());
                        ui.painter().text(main.center(), Align2::CENTER_CENTER, why, theme::font(14.5), theme::MUTED());
                    }
                    _ if n.friends.any() => pressed = friends_shown(ui, n, main, taken),
                    (None, Some(r)) => r.show(ui, main, CornerRadius::same(10), taken),
                    _ => {}
                }
            }
            Sort::Plugin => {
                let mut c = ui.new_child(UiBuilder::new().id_salt("little-pyr").max_rect(main).layout(Layout::top_down(Align::Min)));
                self.little_pyr(&mut c, st, stage, main);
            }
            Sort::Skin => {
                let mut c = ui.new_child(UiBuilder::new().id_salt("little-skin-at").max_rect(main).layout(Layout::top_down(Align::Min)));
                self.little_skin(&mut c, main);
            }
        }
        match pressed {
            Some(Pressed::Leaves(name)) => stage.friend_leaves(&name),
            Some(Pressed::Back(name)) => stage.now().friends.leaves_and_comes_back(&name),
            Some(Pressed::More) => stage.friends(friends.unwrap_or(0) + 1, false),
            None => {}
        }
        if sort != Sort::App {
            self.stage_photo(ui, stage, main, first);
        }
        if !shown.is_empty() {
            let r = Rect::from_min_max(pos2(room.left(), main.bottom() + 8.0), room.max);
            let c = theme::LIVE();
            ui.painter().rect_filled(r, theme::r(8), theme::mix(theme::SIDE(), c, 0.16));
            ui.painter().text(pos2(r.left() + 12.0, r.top() + 17.0), Align2::LEFT_CENTER, "What went wrong in it", theme::bold_font(13.0), theme::readable(c, theme::SIDE(), 4.0));
            let mut y = r.top() + 29.0;
            for g in shown {
                let h = g.size().y;
                ui.painter().with_clip_rect(r.shrink(4.0).intersect(ui.clip_rect())).galley(pos2(r.left() + 12.0, y), g, theme::BODY());
                y += h + 4.0;
            }
            let whole = ui.interact(r, ui.id().with("studio-wrong"), Sense::click());
            if whole.on_hover_text(errors.join("\n")).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                // (To the AI, in the words it was said in: it's what'll put it right.)
                (self.studio.side, self.studio.big) = (Side::Say, false);
                let went = format!("This went wrong in it: {}", errors.last().cloned().unwrap_or_default());
                if !self.studio.talk.contains(&went) {
                    let typed = self.studio.talk.trim_end();
                    self.studio.talk = if typed.is_empty() { went } else { format!("{typed}\n{went}") };
                }
            }
        }
    }

    /// An AI wants to see what's here (`Photo::Wanted`): this place of the window as it's drawn, and nothing that's over it. A message that comes up in the corner is
    /// none of its business, so for the picture or two it takes, what's drawn here is put over everything else that's in this place. (`first`: the first of what's drawn here.)
    fn stage_photo(&mut self, ui: &egui::Ui, stage: &Arc<Stage>, r: Rect, first: usize) {
        if !matches!(stage.now().photo, Photo::Wanted) {
            self.studio.photo = None;
            return;
        }
        let ctx = ui.ctx();
        let taken = ctx.input(|i| i.events.iter().find_map(|e| match e {
            egui::Event::Screenshot { user_data, image, .. } if user_data.data.as_ref().is_some_and(|d| d.is::<ForAnAi>()) => Some(image.clone()),
            _ => None,
        }));
        let zoom = ctx.pixels_per_point();
        if let Some(whole) = taken
            && let Some((_, was, at)) = self.studio.photo.take()
        {
            // (Made another size since, or zoomed, there'd be something else at its edge: it's taken again.)
            if (was, at) == (r, zoom) {
                stage.now().photo = match cut_out(&whole, r, zoom) {
                    Some((size, pixels)) => Photo::Taken(size, pixels),
                    None => Photo::None,
                };
                return;
            }
        }
        let layer = ui.layer_id();
        let its = |l: LayerId, from: usize| ctx.graphics(|g| g.get(l).map_or(Vec::new(), |l| l.all_entries().skip(from).cloned().collect::<Vec<_>>()));
        let shapes: Vec<_> = its(layer, first).into_iter().chain(self.studio.tried.over().into_iter().flat_map(|l| its(l, 0))).collect();
        let p = ctx.layer_painter(LayerId::new(Order::Debug, egui::Id::new("studio-photo")));
        p.rect_filled(r, 0.0, theme::SIDE());
        for s in shapes {
            p.with_clip_rect(s.clip_rect.intersect(r)).add(s.shape);
        }
        if self.studio.photo.is_none() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(ForAnAi)));
            self.studio.photo = Some((std::time::Instant::now(), r, zoom));
        }
        ctx.request_repaint();
    }

    /// What an app that runs asked of the window. `name`: its own. `plays`: what it goes by between those who have it open.
    /// `made`: it's the one that's being made here, tried by whoever makes it or by an AI, so it writes to nobody.
    pub(crate) fn app_asked(&mut self, a: Asked, name: &str, plays: Option<&str>, made: bool, acts: &mut Vec<Act>) {
        match a {
            // (Its words, and not Pyr's.)
            Asked::Toast(t) => acts.push(Act::Toast(format!("{}: {t}", name.trim()), false)),
            Asked::Pyrs(t) => acts.push(Act::Refused(t)),
            Asked::Done(t) => acts.push(Act::Toast(t, false)),
            Asked::Copy(t) => acts.push(Act::Copy(t)),
            Asked::Say(text) if made => acts.push(Act::Toast(format!("In the chat, {} would write: {text}", name.trim()), false)),
            Asked::Say(text) => match self.ui.server.clone().and_then(|k| self.ui.channel.get(&k).map(|c| (k.clone(), *c))) {
                Some((key, channel)) => {
                    // (Its page may cover the channel, so it's said that it has, where, and what.)
                    let wher = self.engine.shared.state.read_recursive().server(&key).and_then(|s| s.channels.iter().find(|c| c.id == channel).map(|c| c.name.clone())).unwrap_or_default();
                    let line: String = text.lines().next().unwrap_or_default().chars().take(120).collect();
                    acts.push(Act::Toast(format!("{} wrote in #{wher} as you: {line}{}", name.trim(), if line.len() < text.len() { "…" } else { "" }), false));
                    acts.push(Act::Send { key, channel, text, reply_to: None, files: Vec::new(), cards: None });
                }
                None => acts.push(Act::Refused("Open a channel first: that's where it writes.".into())),
            },
            // (Where a link goes is said first, as with any in a message.)
            // (One at a time: another doesn't take its place while they're about to press Open it.)
            Asked::Link(to) if to.starts_with("https://") && self.studio.link.is_none() => self.studio.link = Some((to, std::time::Instant::now())),
            Asked::Link(_) => {}
            Asked::Together { data, to } => {
                if let Some(name) = plays {
                    super::says(&self.engine, name, &data, to.as_deref());
                }
            }
        }
    }

    // ----- the right: what it may use, and what it is ------------------------------------------------------------------------

    fn desk_right(&mut self, ui: &mut egui::Ui, stage: &Arc<Stage>) {
        let (sort, looked, m, icon, went) = {
            let n = stage.now();
            (n.project.sort, n.looked.clone(), n.manifest.clone(), n.icon.clone(), n.went())
        };
        let what = if sort == Sort::Plugin { What::Plugin } else { What::App };
        scrolls(ui, egui::ScrollArea::vertical().id_salt("desk-right").auto_shrink([false, false]), |ui| {
            if sort == Sort::Skin {
                self.skin_side(ui, stage);
            } else {
                ui.label(small("What it uses"));
                ui.add_space(6.0);
                for c in CANS.iter().filter(|c| c.is_for(what)) {
                    let on = m.uses(c.key);
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
                    use_icon(ui.painter(), Rect::from_center_size(pos2(r.left() + 9.0, r.center().y), vec2(16.0, 16.0)), c.key);
                    let words = crate::plugins::shelf::few_lines(ui, c.label, theme::font(14.5), theme::BODY(), r.width() - 28.0 - 48.0, 1);
                    ui.painter().galley(pos2(r.left() + 28.0, r.center().y - words.size().y / 2.0), words, theme::BODY());
                    paint_switch(ui, Rect::from_min_size(pos2(r.right() - 42.0, r.center().y - 12.0), vec2(42.0, 24.0)), on, resp.hovered(), resp.id.with("switch"));
                    if resp.on_hover_text(c.can).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        let key = c.key;
                        stage.change_manifest(move |m| m.set_uses(key, !on));
                    }
                }
                if m.uses("internet") {
                    ui.label(RichText::new(if m.sites.is_empty() { "Name the sites it uses, in app.json.".to_string() } else { format!("Only: {}", m.sites.join(", ")) }).font(theme::font(13.0)).color(theme::MUTED()));
                }
                ui.add_space(18.0);
            }
            ui.label(small("In the Library"));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(54.0, 54.0), Sense::hover());
                let ctx = ui.ctx().clone();
                let its = icon.and_then(|(k, b)| self.images.get(&ctx, &format!("studio-icon:{k}"), Some(b), 128).frame(0.0));
                if let Some((tex, size)) = its {
                    ui.painter().add(egui::epaint::RectShape::filled(r, theme::r(12), Color32::WHITE).with_texture(tex, crate::plugins::ui::cover_uv(size, r.size())));
                } else {
                    ui.painter().rect_filled(r, theme::r(12), theme::mix(theme::ELEV2(), theme::EMBER(), 0.2));
                    if pyr_proto::made::ICONS.contains(&m.icon.as_str()) {
                        super::little::icon(ui.painter(), r.shrink(15.0), &m.icon, theme::EMBER2());
                    } else {
                        sort_icon(ui.painter(), r.shrink(15.0), sort);
                    }
                }
                ui.vertical(|ui| {
                    ui.add_space(6.0);
                    ui.add(egui::Label::new(RichText::new(&looked.name).font(theme::bold_font(16.0)).color(theme::TEXT())).truncate());
                    let kind = match (sort, m.kind.as_str()) {
                        (Sort::App, "game") => "Game",
                        (Sort::App, _) => "Tool",
                        (s, _) => s.name(),
                    };
                    ui.label(RichText::new(format!("{kind} · by you · {}", if looked.version.is_empty() { "1.0" } else { &looked.version })).font(theme::font(13.5)).color(theme::MUTED()));
                });
            });
            ui.add_space(10.0);
            let (words, c) = if looked.summary.is_empty() { ("No line about it yet.", theme::DIM()) } else { (looked.summary.as_str(), theme::BODY()) };
            ui.add(egui::Label::new(RichText::new(words).color(c)).wrap());
            ui.add_space(14.0);
            let ok = looked.problems.is_empty();
            let c = if !ok { theme::LIVE() } else if went == Went::Well { theme::ONLINE() } else { AMBER };
            egui::Frame::new().fill(theme::mix(theme::SIDE(), c, 0.16)).corner_radius(theme::r(10)).inner_margin(12.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                // (Green, with a tick, it said that it was all there, and right beside it that it didn't start.)
                if ok && went != Went::Well {
                    let words = if went == Went::Not { "Its files are all there, but it doesn't start yet." } else { "It's all there, but something went wrong in it as it ran." };
                    ui.add(egui::Label::new(RichText::new(words).color(theme::BODY())).wrap());
                } else if ok {
                    ui.horizontal_top(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                        icons::tick(ui.painter(), r, c);
                        ui.add(egui::Label::new(RichText::new(if sort == Sort::Skin { "Checked just now: it's all there." } else { "Checked just now: it's all there, and it does nothing it doesn't say." }).color(theme::BODY())).wrap());
                    });
                }
                for p in &looked.problems {
                    ui.add(egui::Label::new(RichText::new(p).color(theme::BODY())).wrap());
                }
                for n in &looked.notes {
                    ui.add(egui::Label::new(RichText::new(n).font(theme::font(13.0)).color(theme::MUTED())).wrap());
                }
            });
        });
    }
}

/// What was pressed over one of those who have it open: they leave; they (or, with no name, the person) close it and open it again; or somebody's to join them.
enum Pressed {
    Leaves(String),
    Back(String),
    More,
}

/// A small thing to press, that says what it does.
fn a_press(ui: &egui::Ui, r: Rect, what: (&str, &str), tip: &str, icon: impl FnOnce(&egui::Painter, Rect, Color32)) -> bool {
    let resp = ui.interact(r, ui.id().with(what), Sense::click());
    icon(ui.painter(), r.shrink(6.0), if resp.hovered() { theme::TEXT() } else { theme::MUTED() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip));
    resp.on_hover_text(tip).on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// It as each of them has it, the person's own first, with whose it is over it. (One that isn't played together there's one of, and who's in the call over that.)
fn friends_shown(ui: &mut egui::Ui, n: &mut Now, room: Rect, taken: bool) -> Option<Pressed> {
    let mut did = None;
    let together = n.manifest.uses("together");
    let host = n.friends.host().map(str::to_string);
    let names: Vec<String> = std::iter::once(String::new()).chain(n.friends.all().iter().map(|f| f.name.clone())).collect();
    let line = |ui: &egui::Ui, r: Rect, name: &str, x: f32| -> (f32, Option<Pressed>) {
        let mut did = None;
        let words = ui.painter().text(pos2(x, r.center().y), Align2::LEFT_CENTER, if name.is_empty() { "You" } else { name }, theme::bold_font(14.0), theme::TEXT());
        let mut x = words.right() + 7.0;
        if together && host.as_deref() == Some(name) {
            let c = Rect::from_center_size(pos2(x + 7.0, r.center().y), vec2(15.0, 15.0));
            icons::crown(ui.painter(), c, theme::OWNER());
            let who = if name.is_empty() { "You've".to_string() } else { format!("{name} has") };
            ui.interact(c.expand(4.0), ui.id().with(("host", name)), Sense::hover()).on_hover_text(format!("{who} had it open longest: that's the host, who it asks when somebody has to decide"));
            x = c.right() + 7.0;
        }
        if !name.is_empty() {
            let gone = Rect::from_center_size(pos2(if together { r.right() - 13.0 } else { x + 8.0 }, r.center().y), vec2(26.0, 26.0));
            if a_press(ui, gone, ("leaves", name), &format!("{name} leaves"), icons::close) {
                did = Some(Pressed::Leaves(name.to_string()));
            }
            x = gone.right() + 12.0;
        }
        if together {
            let back = Rect::from_center_size(pos2(r.right() - if name.is_empty() { 13.0 } else { 39.0 }, r.center().y), vec2(26.0, 26.0));
            let tip = if name.is_empty() { "Close it and open it again, as the others see it".to_string() } else { format!("{name} closes it and opens it again") };
            if a_press(ui, back, ("back", name), &tip, |p, r, c| icons::refresh(p, r, c, 0.0)) {
                did = Some(Pressed::Back(name.to_string()));
            }
        }
        (x + 10.0, did)
    };
    if !together {
        let top = Rect::from_min_size(room.min, vec2(room.width(), friends::LINE));
        let mut x = room.left() + 2.0;
        for name in &names {
            let (next, d) = line(ui, top, name, x);
            (x, did) = (next, did.or(d));
        }
        if let Some(r) = &mut n.running {
            r.show(ui, Rect::from_min_max(pos2(room.left(), top.bottom()), room.max), CornerRadius::same(10), taken);
        }
        return did;
    }
    let (places, free) = friends::places(room, names.len());
    // (Three of them left a hole in the page.)
    if let Some(r) = free.filter(|_| names.len() <= friends::MOST) {
        let r = r.with_min_y(r.top() + friends::LINE);
        let resp = ui.interact(r, ui.id().with("one-more"), Sense::click());
        let c = if resp.hovered() { theme::TEXT() } else { theme::MUTED() };
        ui.painter().rect_stroke(r, theme::r(10), Stroke::new(1.0f32, theme::LINE()), StrokeKind::Inside);
        icons::add_person(ui.painter(), Rect::from_center_size(r.center() - vec2(0.0, 16.0), vec2(26.0, 26.0)), c);
        ui.painter().text(r.center() + vec2(0.0, 16.0), Align2::CENTER_CENTER, "One more", theme::font(14.5), c);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Add a pretend friend"));
        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            did = Some(Pressed::More);
        }
    }
    for (name, r) in names.iter().zip(places) {
        let (top, its) = (Rect::from_min_size(r.min, vec2(r.width(), friends::LINE)), Rect::from_min_max(pos2(r.left(), r.top() + friends::LINE), r.max));
        did = did.or(line(ui, top, name, r.left() + 2.0).1);
        let away = n.friends.is_away(name);
        match n.page(name) {
            Some(p) if p.over.is_none() => {
                let mut c = ui.new_child(UiBuilder::new().id_salt(("as", name)).max_rect(its));
                p.show(&mut c, its, CornerRadius::same(10), taken || away);
                // (Whose the keyboard is.)
                if p.typing {
                    ui.painter().rect_stroke(its, theme::r(10), Stroke::new(1.5f32, theme::EMBER()), StrokeKind::Outside);
                }
            }
            p => {
                ui.painter().rect_filled(its, theme::r(10), theme::MAIN());
                match p.and_then(|p| p.over.clone()) {
                    Some(why) => _ = ui.painter().text(its.center(), Align2::CENTER_CENTER, why, theme::font(14.5), theme::MUTED()),
                    None => crate::films::spinner(ui, its.center(), 20.0),
                }
            }
        }
        if away {
            ui.painter().rect_filled(its, theme::r(10), theme::MAIN().gamma_multiply(0.8));
            ui.painter().text(its.center(), Align2::CENTER_CENTER, if name.is_empty() { "You've left it, and you're back in a moment".to_string() } else { format!("{name} has left, and is back in a moment") }, theme::font(14.5), theme::BODY());
        }
    }
    did
}

/// Which picture of the window is the one that was asked for here.
struct ForAnAi;

/// Where what's drawn next begins, among what's been drawn on this layer.
fn first_shape(ui: &egui::Ui) -> usize {
    let layer = ui.layer_id();
    ui.ctx().graphics(|g| g.get(layer).map_or(0, |l| l.next_idx().0))
}

/// A place in a picture of the window, as its pixels: as big as it is, or, if that's very big, as much smaller as an AI takes one.
fn cut_out(whole: &egui::ColorImage, r: Rect, per_point: f32) -> Option<([u32; 2], Vec<u8>)> {
    let [w, h] = whole.size;
    let at = |v: f32, most: usize| ((v * per_point).round().max(0.0) as usize).min(most);
    let (x0, x1, y0, y1) = (at(r.left(), w), at(r.right(), w), at(r.top(), h), at(r.bottom(), h));
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let pixels: Vec<u8> = (y0..y1).flat_map(|y| whole.pixels[y * w + x0..y * w + x1].iter().flat_map(|c| [c.r(), c.g(), c.b(), 255])).collect();
    let img = image::RgbaImage::from_raw((x1 - x0) as u32, (y1 - y0) as u32, pixels)?;
    let (w, h) = img.dimensions();
    let f = 1600.0 / w.max(h) as f32;
    let img = if f < 1.0 { image::imageops::resize(&img, (w as f32 * f).round().max(1.0) as u32, (h as f32 * f).round().max(1.0) as u32, image::imageops::FilterType::CatmullRom) } else { img };
    Some((img.dimensions().into(), img.into_raw()))
}

/// What scrolls, with its bar in the card's margin beside it: over it, it lay on the switches.
fn scrolls(ui: &mut egui::Ui, area: egui::ScrollArea, show: impl FnOnce(&mut egui::Ui)) {
    const BAR: f32 = 10.0;
    let all = ui.available_rect_before_wrap();
    let mut c = ui.new_child(UiBuilder::new().max_rect(all.with_max_x(all.right() + BAR)));
    area.show(&mut c, |ui| {
        ui.set_max_width(ui.available_width() - BAR);
        show(ui);
    });
    // (As wide as it was: a wider one would widen what comes after it.)
    ui.advance_cursor_after_rect(all.with_max_y(c.min_rect().bottom()));
}

/// What was said: the person's on the right, the AI's on the left, and what it did in between.
fn talked(ui: &mut egui::Ui, talk: &[pyr_engine::studio::Line]) {
    let most = ui.available_width() * 0.86;
    let between = std::mem::replace(&mut ui.spacing_mut().item_spacing.y, 0.0);
    for (i, l) in talk.iter().enumerate() {
        if l.who == Who::Did {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 23.0), Sense::hover());
            icons::pencil(ui.painter(), Rect::from_center_size(pos2(r.left() + 7.0, r.center().y), vec2(12.0, 12.0)), theme::DIM());
            ui.painter().with_clip_rect(r.intersect(ui.clip_rect())).text(pos2(r.left() + 21.0, r.center().y), Align2::LEFT_CENTER, &l.text, theme::font(13.0), theme::DIM());
            if talk.get(i + 1).is_none_or(|n| n.who != Who::Did) {
                ui.add_space(between + 4.0);
            }
            continue;
        }
        let me = l.who == Who::Me;
        let fill = if me { theme::mix(theme::ELEV(), theme::EMBER(), 0.42) } else { theme::ELEV2() };
        let ink = theme::readable(theme::TEXT(), fill, 4.5);
        let g = ui.painter().layout(l.text.clone(), theme::font(14.5), ink, most - 26.0);
        let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y + 18.0), Sense::click());
        let w = g.size().x + 26.0;
        let b = Rect::from_min_size(pos2(if me { row.right() - w } else { row.left() }, row.top()), vec2(w, row.height()));
        ui.painter().rect_filled(b, theme::r(12), fill);
        ui.painter().galley(b.min + vec2(13.0, 9.0), g, ink);
        resp.context_menu(|ui| {
            if ui.button("Copy").clicked() {
                ui.ctx().copy_text(l.text.clone());
                ui.close();
            }
        });
        ui.add_space(between + 4.0);
    }
    ui.spacing_mut().item_spacing.y = between;
}

/// A file's name as one in a project may be: Latin letters, digits, dashes. One that's of others altogether (фото.png, 写真.png) gets a name of its own, and the
/// same each time it's added.
pub(crate) fn its_name(name: &str) -> String {
    let name = name.chars().fold(String::new(), |mut s, c| {
        match without_marks(c) {
            "" => s.push(c),
            latin => s.push_str(latin),
        }
        s
    });
    let plain = |s: &str| s.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '-' }).collect::<String>();
    let (stem, end) = name.rsplit_once('.').unwrap_or((&name, ""));
    let (its, lost) = (plain(stem).trim_matches(['.', '-']).to_string(), stem.chars().filter(|c| c.is_alphanumeric() && !c.is_ascii()).count());
    let its = if its.is_empty() || lost > its.len() { format!("file-{}", &pyr_proto::release::sha256_hex(stem.as_bytes())[..6]) } else { its };
    if end.is_empty() { its } else { format!("{its}.{}", plain(end)) }
}

/// A letter of the Latin alphabet without what's on it, or as two, as it's written where there's no such key. (Nothing: it's one that's plain already, or of
/// another alphabet.)
fn without_marks(c: char) -> &'static str {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'å' | 'ā' | 'ă' | 'ą' => "a",
        'À' | 'Á' | 'Â' | 'Ã' | 'Å' | 'Ā' | 'Ă' | 'Ą' => "A",
        'ä' | 'æ' => "ae",
        'Ä' | 'Æ' => "Ae",
        'ç' | 'ć' | 'č' => "c",
        'Ç' | 'Ć' | 'Č' => "C",
        'ď' | 'đ' | 'ð' => "d",
        'Ď' | 'Đ' | 'Ð' => "D",
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ę' | 'ě' => "e",
        'È' | 'É' | 'Ê' | 'Ë' | 'Ē' | 'Ę' | 'Ě' => "E",
        'ğ' => "g",
        'Ğ' => "G",
        'ì' | 'í' | 'î' | 'ï' | 'ī' | 'ı' => "i",
        'Ì' | 'Í' | 'Î' | 'Ï' | 'Ī' | 'İ' => "I",
        'ł' => "l",
        'Ł' => "L",
        'ñ' | 'ń' | 'ň' => "n",
        'Ñ' | 'Ń' | 'Ň' => "N",
        'ò' | 'ó' | 'ô' | 'õ' | 'ō' | 'ő' => "o",
        'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ō' | 'Ő' => "O",
        'ö' | 'ø' | 'œ' => "oe",
        'Ö' | 'Ø' | 'Œ' => "Oe",
        'ř' => "r",
        'Ř' => "R",
        'ś' | 'š' | 'ş' | 'ș' => "s",
        'Ś' | 'Š' | 'Ş' | 'Ș' => "S",
        'ß' => "ss",
        'ť' | 'ţ' | 'ț' => "t",
        'Ť' | 'Ţ' | 'Ț' => "T",
        'ù' | 'ú' | 'û' | 'ū' | 'ů' | 'ű' => "u",
        'Ù' | 'Ú' | 'Û' | 'Ū' | 'Ů' | 'Ű' => "U",
        'ü' => "ue",
        'Ü' => "Ue",
        'ý' | 'ÿ' => "y",
        'Ý' | 'Ÿ' => "Y",
        'ź' | 'ż' | 'ž' => "z",
        'Ź' | 'Ż' | 'Ž' => "Z",
        'þ' => "th",
        'Þ' => "Th",
        _ => "",
    }
}

/// Copies a file from the PC into the project, under its own name, or one like it.
pub fn add_file(stage: &Arc<Stage>, from: std::path::PathBuf) {
    let own = from.file_name().and_then(|n| n.to_str()).unwrap_or("file").to_string();
    if behind_the_chat(stage, &own) {
        return super::skins::add_picture(stage, its_name(&own), move || Ok(std::fs::read(&from)?), true);
    }
    stage.put_in(&own, its_name(&own), move || Ok(std::fs::read(&from)?));
}

pub fn add_bytes(stage: &Arc<Stage>, name: &str, bytes: Vec<u8>) {
    if behind_the_chat(stage, name) {
        return super::skins::add_picture(stage, its_name(name), move || Ok(bytes), true);
    }
    stage.put_in(name, its_name(name), move || Ok(bytes));
}

/// A picture that's dropped on a skin is most likely the one to go behind its chat (its preview, which has a name of its own, isn't).
fn behind_the_chat(stage: &Arc<Stage>, name: &str) -> bool {
    let name = name.to_lowercase();
    stage.now().project.sort == Sort::Skin && [".png", ".jpg", ".jpeg", ".webp"].iter().any(|e| name.ends_with(e)) && !name.starts_with("preview")
}

/// It's thinking.
fn dots(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(44.0, 18.0), Sense::hover());
    let t = ui.input(|i| i.time) as f32;
    for i in 0..3 {
        let k = ((t * 4.0 - i as f32 * 0.7).sin() + 1.0) / 2.0;
        ui.painter().circle_filled(pos2(r.left() + 8.0 + i as f32 * 11.0, r.center().y), 3.5, theme::mix(theme::ELEV2(), theme::EMBER(), 0.3 + 0.7 * k));
    }
    ui.ctx().request_repaint_after(Duration::from_millis(50));
}

#[cfg(test)]
mod tests {
    use super::its_name;

    /// What an AI's shown is the project's place in the window and nothing beside it, to the pixel; and no bigger than it takes one.
    #[test]
    fn whats_cut_out_is_that_place_alone() {
        use eframe::egui::{Color32, ColorImage, Rect, pos2};
        let window = ColorImage::new([300, 200], (0..200).flat_map(|y| (0..300).map(move |x| if (30..180).contains(&x) && (45..150).contains(&y) { Color32::RED } else { Color32::GREEN })).collect());
        let r = Rect::from_min_max(pos2(20.0, 30.0), pos2(120.0, 100.0));
        let (size, pixels) = super::cut_out(&window, r, 1.5).unwrap();
        assert_eq!(size, [150, 105]);
        assert!(pixels.chunks(4).all(|c| c == [255, 0, 0, 255]));
        assert_eq!(super::cut_out(&window, Rect::from_min_max(pos2(100.0, 100.0), pos2(900.0, 900.0)), 1.5).unwrap().0, [150, 50], "what's of it in the window");
        assert!(super::cut_out(&window, Rect::from_min_max(pos2(500.0, 0.0), pos2(600.0, 50.0)), 1.5).is_none());
        let big = ColorImage::filled([3200, 1000], Color32::BLUE);
        assert_eq!(super::cut_out(&big, Rect::from_min_max(pos2(0.0, 0.0), pos2(3200.0, 1000.0)), 1.0).unwrap().0, [1600, 500]);
    }

    /// A file from the PC can be put in, whatever its name is written in. ("фото.png" was "png", and was turned down for having no ending.)
    #[test]
    fn a_file_has_a_name_it_can_be_put_in_under() {
        for (from, to) in [("cover.png", "cover.png"), ("My cover (2).PNG", "My-cover--2.PNG"), ("Müller.png", "Mueller.png"), ("Größe.JPG", "Groesse.JPG"), ("señor café.png", "senor-cafe.png"), ("Łódź.webp", "Lodz.webp"), (".hidden.js", "hidden.js"), ("README", "README"), ("a.tar.gz", "a.tar.gz")] {
            assert_eq!(its_name(from), to);
        }
        let (a, b) = (its_name("фото.png"), its_name("写真.png"));
        assert!(a.starts_with("file-") && a.ends_with(".png") && a != b && a == its_name("фото.png"), "{a} {b}");
        assert_ne!(its_name("снимок1.png"), its_name("фото1.png"), "two of them aren't one");
        for n in ["фото.png", "写真.jpg", "снимок1.png", "….png", "-.-.png"] {
            assert!(pyr_proto::library::valid_path(&its_name(n)), "{n}: {}", its_name(n));
        }
    }
}
