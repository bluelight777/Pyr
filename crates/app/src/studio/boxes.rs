//! What the Studio asks over its page: a new one's name, whether one's really to go, what an AI wants an app to be able to do,
//! which AI to let in, and whether it's to go to the Library.

use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Align2, Color32, Key, Layout, Rect, RichText, Sense, Stroke, pos2, vec2};
use pyr_engine::state::{AppState, BugSend};
use pyr_engine::studio::Sort;
use pyr_proto::made::{What, can_of};

use pyr_engine::studio::door::Guest;

use super::ais::{Ai, Brought, WORDS};
use super::desk::{AMBER, card, small, use_icon};
use super::stage::{Stage, Went};
use crate::app::{Act, PyrApp};
use crate::{connector, icons, theme};

/// Where something's written in.
fn well() -> Color32 {
    theme::mix(theme::SIDE(), Color32::BLACK, 0.3)
}

/// A box over the page.
pub(super) fn frame() -> egui::Frame {
    let shadow = egui::epaint::Shadow { offset: [0, 12], blur: 40, spread: 0, color: Color32::from_black_alpha(120) };
    egui::Frame::new().fill(theme::SIDE()).stroke(Stroke::new(1.0f32, theme::LINE())).corner_radius(theme::r(14)).inner_margin(24.0).shadow(shadow)
}

pub(super) fn title(ui: &mut egui::Ui, words: &str, under: &str) {
    ui.label(RichText::new(words).font(theme::bold_font(21.0)).color(theme::TEXT()));
    if !under.is_empty() {
        ui.add_space(2.0);
        ui.add(egui::Label::new(RichText::new(under).color(theme::MUTED())).wrap());
    }
}

pub(super) fn plain(words: &str, w: f32) -> egui::Button<'_> {
    egui::Button::new(words).corner_radius(theme::r(6)).min_size(vec2(w, 36.0))
}

/// How an AI in the list stands.
#[derive(Clone, Copy, PartialEq)]
enum Stands {
    ToClick,
    Coming,
    Here,
}

/// One of the AIs there are: all of it's the button. True: it's been clicked. (It looked like one before, and did nothing.)
fn ai_row(ui: &mut egui::Ui, ai: &Ai, stands: Stands) -> bool {
    let to_click = stands == Stands::ToClick;
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), if to_click { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, to_click, format!("Connect {}", ai.name)));
    let resp = if to_click { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
    let on = to_click && (resp.hovered() || resp.has_focus());
    let p = ui.painter();
    card(p, r);
    if on {
        p.rect(r, theme::r(10), theme::mix(theme::ELEV(), theme::EMBER(), 0.06), Stroke::new(1.5f32, theme::EMBER()), egui::StrokeKind::Inside);
    }
    let b = Rect::from_min_size(pos2(r.right() - 116.0, r.center().y - 17.0), vec2(100.0, 34.0));
    p.text(pos2(r.left() + 16.0, r.top() + 22.0), Align2::LEFT_CENTER, ai.name, theme::bold_font(15.5), theme::TEXT());
    let does = crate::plugins::shelf::few_lines(ui, ai.does, theme::font(13.0), theme::MUTED(), b.left() - r.left() - 24.0, 1);
    let p = ui.painter();
    p.galley(pos2(r.left() + 16.0, r.top() + 43.0 - does.size().y / 2.0), does, theme::MUTED());
    match stands {
        Stands::ToClick => {
            p.rect_filled(b, theme::r(6), if on { theme::mix(theme::EMBER(), Color32::WHITE, 0.12) } else { theme::EMBER() });
            p.text(b.center(), Align2::CENTER_CENTER, "Connect", theme::bold_font(14.0), theme::on_ember());
        }
        Stands::Coming => crate::films::spinner(ui, b.center(), 10.0),
        Stands::Here => {
            p.circle_filled(pos2(b.left() + 6.0, b.center().y), 5.0, theme::ONLINE());
            p.text(pos2(b.left() + 18.0, b.center().y), Align2::LEFT_CENTER, "Connected", theme::bold_font(14.0), theme::TEXT());
        }
    }
    resp.clicked()
}

/// The one that's at work here and has asked for nothing for a minute or more, though it doesn't listen, and for how many: all of them, that is.
fn quiet(guests: &[Guest]) -> Option<(String, u64)> {
    let g = guests.iter().filter(|g| g.works).min_by_key(|g| g.last.elapsed())?;
    let mins = g.last.elapsed().as_secs() / 60;
    (!g.busy && !g.listens && mins > 0).then(|| (g.who.clone(), mins))
}

/// What to say to one that Pyr can't open.
fn say_this(ui: &mut egui::Ui) {
    ui.label(RichText::new("Say this to it, once:").color(theme::MUTED()));
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        egui::Frame::new().fill(theme::mix(theme::SIDE(), Color32::BLACK, 0.2)).corner_radius(theme::r(8)).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.label(RichText::new(WORDS).font(theme::bold_font(15.0)).color(theme::TEXT()));
        });
        if ui.add(plain("Copy", 64.0)).clicked() {
            ui.ctx().copy_text(WORDS.to_string());
        }
    });
}

/// Something to say yes to, with a box to tick before it.
fn tick_row(ui: &mut egui::Ui, on: &mut bool, words: &str) {
    let g = ui.painter().layout_no_wrap(words.to_string(), theme::font(15.0), theme::BODY());
    let (r, resp) = ui.allocate_exact_size(vec2(30.0 + g.size().x, 28.0), Sense::click());
    let t = egui::Rect::from_center_size(egui::pos2(r.left() + 10.0, r.center().y), vec2(20.0, 20.0));
    let edge = if *on || resp.hovered() { theme::EMBER() } else { theme::MUTED() };
    ui.painter().rect(t, theme::r(5), if *on { theme::EMBER() } else { Color32::TRANSPARENT }, egui::Stroke::new(1.5f32, edge), egui::StrokeKind::Inside);
    if *on {
        icons::tick(ui.painter(), t.shrink(4.0), theme::on_ember());
    }
    ui.painter().galley(egui::pos2(r.left() + 30.0, r.center().y - g.size().y / 2.0), g, theme::BODY());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *on, words));
    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        *on = !*on;
    }
}

impl PyrApp {
    /// All of those that may be open whatever's on the page.
    pub(crate) fn studio_boxes(&mut self, ctx: &egui::Context, st: &AppState) {
        for (text, no) in std::mem::take(&mut self.studio.toasts) {
            if no { self.no(text) } else { self.toast(text, false) }
        }
        self.box_name(ctx, st);
        self.box_delete(ctx);
        self.box_link(ctx);
    }

    fn box_name(&mut self, ctx: &egui::Context, st: &AppState) {
        let Some((sort, mut name)) = self.studio.naming.take() else { return };
        let (mut go, mut close) = (false, false);
        let resp = egui::Modal::new(egui::Id::new("studio-name")).frame(frame()).show(ctx, |ui| {
            ui.set_width(380.0);
            let (words, hint) = match sort {
                Sort::App => ("A new app", "Trivia Night"),
                Sort::Plugin => ("A new plugin", "Polls"),
                Sort::Skin => ("A new skin", "Midnight Camp"),
            };
            title(ui, words, "What's it called? You can change that later.");
            ui.add_space(12.0);
            let e = ui.add(egui::TextEdit::singleline(&mut name).hint_text(hint).char_limit(40).background_color(well()).desired_width(f32::INFINITY).margin(vec2(12.0, 10.0)).font(theme::font(16.0)));
            if !e.has_focus() && !e.lost_focus() {
                e.request_focus();
            }
            let ready = !name.trim().is_empty() && !self.studio.opening;
            go = ready && e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                go |= ui.add_enabled(ready, theme::primary_button("Start").min_size(vec2(96.0, 36.0))).clicked();
                close = ui.add(plain("Cancel", 84.0)).clicked();
            });
        });
        if go {
            self.studio.make(ctx, sort, name.trim().to_string(), st.my_name.clone());
        } else if !close && !resp.should_close() {
            self.studio.naming = Some((sort, name));
        }
    }

    fn box_delete(&mut self, ctx: &egui::Context) {
        let Some(id) = self.studio.deleting.clone() else { return };
        let name = self.studio.list.as_ref().and_then(|l| l.iter().find(|p| p.id == id)).map(|p| p.name.clone()).unwrap_or_default();
        let mut close = false;
        let resp = egui::Modal::new(egui::Id::new("studio-delete")).frame(frame()).show(ctx, |ui| {
            ui.set_width(380.0);
            title(ui, &format!("Delete {name}?"), "It goes from this PC for good. If it's in the Library, it stays there.");
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                if ui.add(theme::danger_button("Delete it").min_size(vec2(104.0, 36.0))).clicked() {
                    self.plugins.set_own(&id, false, false);
                    self.studio.delete(ctx, &id);
                    close = true;
                }
                close |= ui.add(plain("Keep it", 84.0)).clicked();
            });
        });
        if close || resp.should_close() {
            self.studio.deleting = None;
        }
    }

    /// A link in an app goes to the browser once it's been said where.
    fn box_link(&mut self, ctx: &egui::Context) {
        let Some((url, since)) = self.studio.link.clone() else { return };
        // (It comes up in the middle of a game, maybe, where they're pressing already.)
        let ready = since.elapsed() > Duration::from_millis(700);
        if !ready {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        let mut close = false;
        let resp = egui::Modal::new(egui::Id::new("studio-link")).frame(frame()).show(ctx, |ui| {
            ui.set_width(420.0);
            title(ui, "Open this in your browser?", "");
            ui.add_space(6.0);
            ui.add(egui::Label::new(RichText::new(&url).font(theme::mono(13.0)).color(theme::BODY())).wrap());
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                if ui.add_enabled(ready, theme::primary_button("Open it").min_size(vec2(96.0, 36.0))).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(&url));
                    close = true;
                }
                close |= ui.add(plain("No", 72.0)).clicked();
            });
        });
        if close || resp.should_close() {
            self.studio.link = None;
        }
    }

    /// An AI wants it to be able to do something more: that's the person's to say.
    pub(super) fn desk_asks(&mut self, ctx: &egui::Context, stage: &Arc<Stage>) {
        let (ask, ready) = {
            let mut n = stage.now();
            let Some(ask) = n.ask.clone() else { return };
            // (It comes by itself: a press that was on its way to something else isn't a yes to it.)
            (ask, n.ask_shown.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(800))
        };
        if !ready {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        egui::Modal::new(egui::Id::new("studio-ask")).frame(frame()).show(ctx, |ui| {
            ui.set_width(420.0);
            title(ui, &format!("{} asks", ask.who), "It wants this to be able to:");
            ui.add_space(8.0);
            let each = |ui: &mut egui::Ui, key: &str, words: String| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                    use_icon(ui.painter(), r.shrink(2.0), key);
                    ui.label(RichText::new(words).font(theme::font(15.0)).color(theme::BODY()));
                });
            };
            for u in &ask.uses {
                each(ui, u, can_of(u).map_or(u.clone(), |c| c.can.to_string()));
            }
            for s in &ask.sites {
                each(ui, "internet", format!("Reach {s}"));
            }
            if !ask.why.is_empty() {
                ui.add_space(8.0);
                ui.add(egui::Label::new(RichText::new(format!("“{}”", ask.why)).color(theme::MUTED())).wrap());
            }
            ui.add_space(18.0);
            ui.horizontal(|ui| {
                if ui.add_enabled(ready, theme::primary_button("Allow it").min_size(vec2(108.0, 36.0))).clicked() {
                    stage.may(true);
                }
                if ui.add(plain("No", 72.0)).clicked() {
                    stage.may(false);
                }
            });
        });
    }

    pub(super) fn desk_connect(&mut self, ctx: &egui::Context) {
        if !self.studio.connect_open {
            return;
        }
        let guests = self.studio.guests();
        if self.studio.has_begun(&guests) {
            self.studio.connect_open = false;
            return;
        }
        let (mut close, mut copy, mut clicked) = (false, false, None);
        let (ais, coming, no_connector) = (self.studio.ais.clone(), self.studio.coming, connector::connector().is_none());
        let resp = egui::Modal::new(egui::Id::new("studio-connect")).frame(frame()).show(ctx, |ui| {
            ui.set_width(500.0);
            title(ui, "Connect your AI", "Click the one you have. It works on the project that's open here.");
            ui.add_space(14.0);
            match &ais {
                None => _ = ui.spinner(),
                Some(_) if no_connector => {
                    ui.label(RichText::new("pyr-mcp, the part of Pyr that AIs come in by, isn't on this PC: it's beside Pyr when Pyr is installed as usual.").color(theme::BODY()));
                    ui.add_space(8.0);
                }
                Some(v) if v.is_empty() => {
                    ui.label(RichText::new("Pyr doesn't know of an AI on this PC. Any that takes MCP servers works: paste these settings in it, where its MCP servers are.").color(theme::BODY()));
                    ui.add_space(8.0);
                    copy = ui.add(theme::primary_button("Copy the settings").min_size(vec2(0.0, 36.0))).clicked();
                    ui.add_space(12.0);
                    say_this(ui);
                }
                Some(v) => {
                    for ai in v {
                        let is = |g: &&Guest| g.who == ai.name;
                        let stands = if guests.iter().filter(is).any(|g| g.works) {
                            Stands::Here
                        } else if coming.is_some_and(|c| c.name == ai.name && c.on_its_way()) {
                            Stands::Coming
                        } else {
                            Stands::ToClick
                        };
                        if ai_row(ui, ai, stands) {
                            clicked = Some(ai.clone());
                        }
                        ui.add_space(8.0);
                    }
                    if let Some((c, ai)) = coming.and_then(|c| Some((c, v.iter().find(|a| a.name == c.name)?))) {
                        let words = c.words(guests.iter().any(|g| c.is(g)));
                        if !words.is_empty() {
                            ui.add_space(4.0);
                            ui.add(egui::Label::new(RichText::new(words).color(theme::BODY())).wrap());
                            ui.ctx().request_repaint_after(Duration::from_millis(500));
                        } else if c.brought == Some(Brought::SetUp) {
                            ui.add_space(4.0);
                            ui.label(RichText::new(format!("{} is set up. {}", ai.name, ai.then)).color(theme::BODY()));
                            ui.add_space(6.0);
                            say_this(ui);
                        }
                    } else if let Some((who, mins)) = quiet(&guests) {
                        // (One that was stopped in its own window says nothing of that: it was "connected" for ten minutes, with nothing to click.)
                        ui.add_space(4.0);
                        let long = if mins == 1 { "a minute".to_string() } else { format!("{mins} minutes") };
                        ui.add(egui::Label::new(RichText::new(format!("{who} has been quiet for {long}. It may be thinking. If it's stopped, it goes on once it's told, in its own window:")).color(theme::BODY())).wrap());
                        ui.add_space(6.0);
                        say_this(ui);
                    }
                }
            }
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                close = ui.add(plain("Done", 84.0)).clicked();
                if no_connector || ais.as_ref().is_none_or(|v| v.is_empty()) {
                    return;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    copy |= ui.add(egui::Button::new(RichText::new("Another one: copy its settings").color(theme::LINK())).frame(false)).clicked();
                });
            });
        });
        if let Some(ai) = clicked {
            self.studio.bring(ctx, &ai);
        }
        if copy && let Some(exe) = connector::connector() {
            ctx.copy_text(connector::snippet(&exe, &connector::args(&self.studio.config)));
            self.studio.toasts.push((format!("Copied. Paste it in that AI's settings, where its MCP servers are, and say to it: {WORDS}"), false));
        }
        if close || resp.should_close() {
            self.studio.connect_open = false;
        }
    }

    /// What's ready to go goes, whatever's on the screen by then: to the Library, and to friends.
    pub(super) fn studio_sends(&mut self, st: &AppState, acts: &mut Vec<Act>) {
        let ready = self.studio.outgoing.lock().take();
        if let Some(sub) = ready {
            // (The library server, when it's mine: collecting's switched on there first.)
            let mine = pyr_engine::plugins::server_key().filter(|k| st.server(k).is_some_and(|s| s.me.as_ref().is_some_and(|m| m.role == pyr_proto::control::Role::Owner)));
            self.studio.handed_over(st.plugin_sends_done);
            acts.push(Act::SubmitPlugin { submission: *sub, turn_on: mine });
        }
        self.hands_over(st);
    }

    pub(super) fn desk_publish(&mut self, ctx: &egui::Context, st: &AppState, stage: &Arc<Stage>) {
        if !self.studio.publish {
            return;
        }
        let (sort, looked, again, m, id, went) = {
            let n = stage.now();
            (n.project.sort, n.looked.clone(), !n.about.sent.is_empty(), n.manifest.clone(), n.project.id.clone(), n.went())
        };
        // (Of this one, and not of whichever was sent last.)
        let came = self.studio.came.clone().filter(|(of, _)| *of == id).map(|c| c.1);
        let sent = came == Some(Ok(()));
        let mut close = false;
        let resp = egui::Modal::new(egui::Id::new("studio-publish")).frame(frame()).show(ctx, |ui| {
            ui.set_width(460.0);
            title(ui, &format!("Publish {}", looked.name), "Firelit Games reads it first. Once it's approved, it's in the Pyr Library for everyone.");
            ui.add_space(12.0);
            if sort != Sort::Skin {
                let (can, cant) = m.says(if sort == Sort::App { What::App } else { What::Plugin });
                ui.label(small("What people read before they get it: it can"));
                ui.add_space(4.0);
                for c in can {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 4.0, theme::ONLINE());
                        ui.label(RichText::new(c).color(theme::BODY()));
                    });
                }
                let cant: Vec<String> = cant.iter().map(|c| c[..1].to_lowercase() + &c[1..]).collect();
                ui.add(egui::Label::new(RichText::new(format!("It can't {}.", cant.join(", or "))).font(theme::font(13.0)).color(theme::MUTED())).wrap());
                ui.add_space(12.0);
            }
            if !sent && went != Went::Well {
                ui.add(egui::Label::new(RichText::new("Something went wrong in it as it ran here. It's better put right first: whoever reads it runs it too.").color(theme::readable(AMBER, theme::SIDE(), 4.5))).wrap());
                ui.add_space(12.0);
            }
            // (Half of what it's at went in, with nothing said.)
            let writes = self.studio.guests().iter().any(super::desk::at_work);
            if !sent && (writes || stage.now().apart) {
                let words = if writes { "Your AI's still at it: it can be sent once that's done." } else { "Your AI hasn't said it's done yet. What's sent is what's there now." };
                ui.add(egui::Label::new(RichText::new(words).color(theme::readable(AMBER, theme::SIDE(), 4.5))).wrap());
                ui.add_space(12.0);
                ctx.request_repaint_after(Duration::from_millis(500));
            }
            if !sent {
                ui.label(small("How to reach you about it (optional)"));
                ui.add_space(4.0);
                ui.add(egui::TextEdit::singleline(&mut self.studio.contact).hint_text("Your name in Pyr will do").background_color(well()).desired_width(f32::INFINITY).margin(vec2(10.0, 8.0)));
                ui.add_space(10.0);
                tick_row(ui, &mut self.studio.agree, "I made it, or may share what's in it");
                ui.add_space(14.0);
            }
            let sending = self.studio.sends() || st.plugin_send == BugSend::Sending;
            if sent {
                ui.label(RichText::new("Sent. The Studio shows how it stands.").color(theme::ONLINE()));
                ui.add_space(8.0);
            } else if let Some(Err(message)) = &came {
                ui.add(egui::Label::new(RichText::new(format!("Not sent: {message}")).color(theme::LIVE())).wrap());
                ui.add_space(8.0);
            }
            ui.horizontal(|ui| {
                let ready = self.studio.agree && !sending && !writes && looked.problems.is_empty();
                if !sent && ui.add_enabled(ready, theme::primary_button(if again { "Send the new version" } else { "Send it" }).min_size(vec2(108.0, 36.0))).clicked() {
                    self.studio.send(ctx, stage, st.my_name.clone());
                }
                if sending {
                    ui.spinner();
                }
                close = ui.add(plain(if sent { "Done" } else { "Not now" }, 84.0)).clicked();
            });
        });
        if close || resp.should_close() {
            self.studio.publish = false;
        }
    }
}
