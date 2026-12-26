//! "Try it with friends" (0.17.0): what's being made in the Studio, handed to people one picks as a file in a direct message, and
//! on their side a card there with Try it. Nobody has looked it over then, so it's said what it can do first; it runs as sealed
//! off as one from the Library does, and it's gone when it's closed. Open on both sides in a call, it's played together.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{self, Align, Color32, Layout, RichText, Sense, Stroke, vec2};
use parking_lot::Mutex;
use pyr_engine::state::{AppState, ServerView};
use pyr_engine::studio::{PACKED, Sort, pack, unpack};

/// The biggest file one of them can be, packed: whatever's bigger isn't even fetched. (Somebody's 2 GB called .pyrapp was, and then read into the PC's memory whole.)
const BIGGEST: u64 = 21_000_000;
use pyr_proto::control::{Attachment, DM_FILES_FEATURE, RelationKind};
use pyr_proto::made::{self, Report, What};

use super::boxes::{frame, plain, title};
use super::stage::Stage;
use crate::app::{Act, PyrApp};
use crate::{icons, theme};

/// Whom to hand it to.
#[derive(Default)]
pub struct Share {
    picked: HashSet<String>,
    search: String,
}

/// Someone it can be handed to.
#[derive(Clone, Debug, PartialEq)]
struct Who {
    uid: String,
    name: String,
    online: bool,
    /// In a call with me now: they're in it with me as soon as they've opened it.
    call: bool,
}

/// Whoever's in a call with me now.
fn in_my_call(st: &AppState) -> HashSet<String> {
    let its = st.call.as_ref().and_then(|c| Some((st.server(&c.server_key)?, c.channel_id)));
    its.map(|(s, channel)| s.voice_in(channel).into_iter().map(|v| v.user_id.clone()).collect()).unwrap_or_default()
}

/// Whoever it can be handed to: those in my call first, then my friends and whoever I've written with, those who are here before those who aren't. (It was friends alone:
/// for somebody who plays with the people of their server and has never added one, that was nobody.)
fn who_to(st: &AppState, call: &HashSet<String>) -> Vec<Who> {
    let mut uids: BTreeSet<String> = call.iter().cloned().collect();
    uids.extend(st.relations().into_iter().filter(|r| r.1 == RelationKind::Friend).map(|r| r.0));
    uids.extend(st.servers.iter().flat_map(|s| s.dms.iter().map(|d| d.with.clone())));
    let mut all: Vec<Who> = uids
        .into_iter()
        .filter(|uid| *uid != st.my_uid && !st.blocked.contains(uid))
        .filter(|uid| st.servers.iter().any(|s| s.status.is_connected() && s.has(DM_FILES_FEATURE) && s.members.get(uid).is_some_and(|m| !m.bot)))
        .map(|uid| Who { name: st.name_of(&uid), online: st.servers.iter().any(|s| s.members.get(&uid).is_some_and(|m| m.online)), call: call.contains(&uid), uid })
        .collect();
    all.sort_by_key(|w| (!w.call, !w.online, w.name.to_lowercase()));
    all
}

/// What came of a file somebody sent me to try, as far as it's come.
enum Tried {
    Coming,
    Reading,
    /// Its files, and what looking them over found.
    Here(Vec<(String, Vec<u8>)>, Box<Report>),
    Wrong(String),
}

#[derive(Default)]
pub struct Tries {
    /// By the file's id.
    all: Arc<Mutex<HashMap<String, Tried>>>,
    /// The one that's asked about.
    asks: Option<String>,
}

impl Tries {
    /// One that was sent in to the Library, for whoever looks them over there.
    pub fn sent_in(&mut self, key: &str, id: i64, files: Vec<(String, Vec<u8>)>) {
        let (id, report) = (format!("{SENT_IN}{key}:{id}"), made::check(&files));
        let t = if report.ok() { Tried::Here(files, Box::new(report)) } else { Tried::Wrong(format!("It isn't right: {}", report.problems.join(" "))) };
        self.all.lock().insert(id.clone(), t);
        self.asks = Some(id);
    }
}

/// Before the ids of those that were sent in to the Library (no file's on a server has a space in it).
const SENT_IN: &str = "sent in ";

/// Whether a file's one of these, by its name.
pub fn is_one(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(PACKED)
}

/// A name a file can have on any PC.
fn file_name(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { '-' } else { c }).collect();
    let s = s.trim().trim_end_matches('.');
    format!("{}{PACKED}", if s.is_empty() { "App" } else { s })
}

impl PyrApp {
    /// Packed, on the thread for the disk: off it goes.
    pub(super) fn hands_over(&mut self, st: &AppState) {
        let packed = self.studio.packed.lock().take();
        if let Some((path, name, to)) = packed {
            for uid in to {
                let (shared, who, name) = (self.engine.shared.clone(), st.name_of(&uid), name.clone());
                self.engine.file_to_friend(&uid, path.clone(), move |r| {
                    let mut st = shared.state.write();
                    match r {
                        Ok(()) => st.toast(format!("{name} is on its way to {who}."), false),
                        Err(e) => st.refused(format!("Couldn't send {name} to {who}: {e}")),
                    }
                });
            }
        }
    }

    /// The box to pick who to hand it to.
    pub(super) fn desk_share(&mut self, ctx: &egui::Context, st: &AppState, stage: &Arc<Stage>) {
        let Some(mut share) = self.studio.share.take() else { return };
        let (name, ok) = {
            let n = stage.now();
            (n.looked.name.clone(), n.looked.problems.is_empty())
        };
        let people = who_to(st, &in_my_call(st));
        let faces: Vec<Option<egui::TextureId>> = people.iter().map(|w| st.servers.iter().find(|s| s.members.contains_key(&w.uid)).and_then(|s| self.face(ctx, s, &w.uid))).collect();
        let (mut go, mut close) = (false, false);
        let resp = egui::Modal::new(egui::Id::new("studio-share")).frame(frame()).show(ctx, |ui| {
            ui.set_width(400.0);
            title(ui, &format!("Try {name} with friends"), "It goes to each of them as a direct message, to run on their Pyr. In a call together, you're all in the same one.");
            ui.add_space(12.0);
            if people.is_empty() {
                ui.label(RichText::new("There's nobody to hand it to yet. Get in a call with somebody, or right-click someone in a server to message them or add them as a friend.").color(theme::BODY()));
            }
            if people.len() > 8 {
                ui.add(egui::TextEdit::singleline(&mut share.search).hint_text("Search").desired_width(f32::INFINITY).margin(vec2(10.0, 8.0)));
                ui.add_space(6.0);
            }
            let q = share.search.trim().to_lowercase();
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                for (Who { uid, name: who, online, call }, face) in people.iter().zip(&faces).filter(|(w, _)| q.is_empty() || w.name.to_lowercase().contains(&q)) {
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
                    let on = share.picked.contains(uid);
                    let under = if on {
                        theme::mix(theme::ELEV(), theme::EMBER(), 0.25)
                    } else if resp.hovered() {
                        theme::ELEV()
                    } else {
                        theme::SIDE()
                    };
                    if on || resp.hovered() {
                        ui.painter().rect_filled(r, theme::r(8), under);
                    }
                    let c = egui::pos2(r.left() + 20.0, r.center().y);
                    crate::app::avatar(ui.painter(), c, 14.0, uid, who, false, under, *face);
                    ui.painter().circle_filled(c + vec2(10.0, 10.0), 6.0, under);
                    ui.painter().circle_filled(c + vec2(10.0, 10.0), 4.5, if *online { theme::ONLINE() } else { theme::DIM() });
                    let after = ui.painter().text(egui::pos2(r.left() + 46.0, r.center().y), egui::Align2::LEFT_CENTER, who, theme::font(15.0), theme::TEXT());
                    if *call {
                        ui.painter().text(egui::pos2(after.right() + 9.0, r.center().y), egui::Align2::LEFT_CENTER, "In your call", theme::font(12.5), theme::ONLINE());
                    }
                    let t = egui::Rect::from_center_size(egui::pos2(r.right() - 20.0, r.center().y), vec2(20.0, 20.0));
                    ui.painter().rect(t, theme::r(5), if on { theme::EMBER() } else { Color32::TRANSPARENT }, Stroke::new(1.5f32, if on { theme::EMBER() } else { theme::DIM() }), egui::StrokeKind::Inside);
                    if on {
                        icons::tick(ui.painter(), t.shrink(4.0), theme::on_ember());
                    }
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !share.picked.remove(uid) {
                        share.picked.insert(uid.clone());
                    }
                }
            });
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                let words = if share.picked.len() > 1 { format!("Send it to {}", share.picked.len()) } else { "Send it".into() };
                go = ui.add_enabled(ok && !share.picked.is_empty(), theme::primary_button(&words).min_size(vec2(104.0, 36.0))).on_disabled_hover_text(if ok { "Pick somebody first" } else { "There's something to put right in it first" }).clicked();
                close = ui.add(plain("Cancel", 84.0)).clicked();
            });
        });
        if go {
            self.studio.hand_over(ctx, stage, share.picked.into_iter().collect());
        } else if !close && !resp.should_close() {
            self.studio.share = Some(share);
        }
    }

    /// The card of one somebody's sent, in the conversation.
    pub(crate) fn try_card(&mut self, ui: &mut egui::Ui, s: &ServerView, a: &Attachment, mine: bool, acts: &mut Vec<Act>) {
        let name = a.name.get(..a.name.len() - PACKED.len()).unwrap_or(&a.name).to_string();
        egui::Frame::new().fill(theme::ELEV()).stroke(Stroke::new(1.0f32, theme::LINE())).corner_radius(10).inner_margin(egui::Margin::symmetric(14, 12)).show(ui, |ui| {
            ui.set_width(380.0f32.min(ui.available_width()));
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                ui.painter().rect_filled(r, theme::r(9), theme::mix(theme::ELEV2(), theme::EMBER(), 0.25));
                icons::puzzle(ui.painter(), r.shrink(10.0), theme::EMBER2());
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - 96.0).max(80.0));
                    ui.add(egui::Label::new(RichText::new(&name).font(theme::bold_font(15.5)).color(theme::TEXT())).truncate());
                    let state = self.tries.all.lock().get(&a.id).map(|t| match t {
                        Tried::Coming => ("On its way…".to_string(), false),
                        Tried::Reading => ("Looking it over…".to_string(), false),
                        Tried::Here(..) => ("Here to try".to_string(), false),
                        Tried::Wrong(e) => (e.clone(), true),
                    });
                    let (words, bad) = match state {
                        _ if a.expired => ("Expired: ask for it again".to_string(), false),
                        _ if a.size > BIGGEST => (format!("{} MB: far too big to be one", a.size / 1_000_000), true),
                        Some(s) => s,
                        None => ("Made in Pyr's Studio, to try".to_string(), false),
                    };
                    ui.add(egui::Label::new(RichText::new(words).font(theme::font(13.0)).color(if bad { theme::LIVE() } else { theme::MUTED() })).wrap());
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let going = matches!(self.tries.all.lock().get(&a.id), Some(Tried::Coming | Tried::Reading));
                    if going {
                        ui.spinner();
                    } else if !a.expired && a.size <= BIGGEST && ui.add(theme::primary_button("Try it").min_size(vec2(78.0, 34.0))).clicked() {
                        acts.push(Act::TryMade { key: s.key.clone(), id: a.id.clone() });
                    }
                    let _ = mine;
                });
            });
        });
    }

    fn tried_at(&self, id: &str) -> PathBuf {
        // (A file's id is the server's word for it: its own letters only.)
        let id: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).take(80).collect();
        self.engine.shared.config_dir.join("tried").join(format!("{id}{PACKED}"))
    }

    /// Fetches one to try, or asks about it if it's here.
    pub(crate) fn fetch_try(&mut self, key: &str, id: &str) {
        if matches!(self.tries.all.lock().get(id), Some(Tried::Here(..))) {
            self.tries.asks = Some(id.to_string());
            return;
        }
        let at = self.tried_at(id);
        let _ = std::fs::create_dir_all(at.parent().unwrap_or(&at));
        let r = self.engine.save_dm_file(key, id, at);
        self.tries.all.lock().insert(id.to_string(), r.map_or_else(Tried::Wrong, |()| Tried::Coming));
    }

    /// Each frame: what's on its way is taken in once it's here, looked over, and asked about.
    /// (The state's held as this is drawn: what's to be let go of in it is asked for, not done here. Done here, Pyr stood still for good.)
    pub(crate) fn tries_step(&mut self, ctx: &egui::Context, st: &AppState, acts: &mut Vec<Act>) {
        let coming: Vec<String> = self.tries.all.lock().iter().filter(|(_, t)| matches!(t, Tried::Coming)).map(|(id, _)| id.clone()).collect();
        for id in coming {
            let Some(s) = st.servers.iter().find(|s| s.dm_saves.contains_key(&id)) else { continue };
            let d = &s.dm_saves[&id];
            if d.size > BIGGEST {
                acts.push(Act::DismissDmSave { key: s.key.clone(), id: id.clone() });
                self.tries.all.lock().insert(id, Tried::Wrong("It's far too big to be one.".into()));
            } else if let Some(e) = &d.failed {
                self.tries.all.lock().insert(id, Tried::Wrong(format!("It didn't come through: {e}")));
            } else if d.finished {
                let (all, at, ctx) = (self.tries.all.clone(), d.path.clone(), ctx.clone());
                all.lock().insert(id.clone(), Tried::Reading);
                acts.push(Act::DismissDmSave { key: s.key.clone(), id: id.clone() });
                self.tries.asks = Some(id.clone());
                std::thread::spawn(move || {
                    let big = std::fs::metadata(&at).is_ok_and(|m| m.len() > BIGGEST);
                    let r = if big { Err("It's far too big to be one.".to_string()) } else { std::fs::read(&at).map_err(|e| e.to_string()).and_then(|b| unpack(&b).map_err(|e| format!("{e:#}"))) };
                    let _ = std::fs::remove_file(&at);
                    let t = match r {
                        Ok(files) => {
                            let report = made::check(&files);
                            if report.ok() { Tried::Here(files, Box::new(report)) } else { Tried::Wrong(format!("It isn't right: {}", report.problems.join(" "))) }
                        }
                        Err(e) => Tried::Wrong(e),
                    };
                    all.lock().insert(id, t);
                    ctx.request_repaint();
                });
            }
        }
        self.box_try(ctx, st);
    }

    /// Whether to run it: what it can do, said first.
    fn box_try(&mut self, ctx: &egui::Context, st: &AppState) {
        let Some(id) = self.tries.asks.clone() else { return };
        // (One in a conversation says what's wrong on its card; one that was sent in to the Library has none.)
        let looked = match self.tries.all.lock().get(&id) {
            Some(Tried::Here(_, r)) => Ok(r.clone()),
            Some(Tried::Reading) => return,
            Some(Tried::Wrong(why)) if id.starts_with(SENT_IN) => Err(Some(why.clone())),
            _ => Err(None),
        };
        let report = match looked {
            Ok(r) => r,
            Err(why) => {
                self.tries.asks = None;
                if let Some(why) = why {
                    self.no(why);
                }
                return;
            }
        };
        let who = if id.starts_with(SENT_IN) { "It was sent in to the Library, and nobody's said yes to it yet." } else { "Nobody at Firelit Games has looked it over." };
        let (mut go, mut close) = (false, false);
        let m = &report.manifest;
        let resp = egui::Modal::new(egui::Id::new("try-made")).frame(frame()).show(ctx, |ui| {
            ui.set_width(440.0);
            title(ui, &format!("Try {}?", m.name.trim()), &format!("{who} It runs sealed off from your PC, and it's gone when you close it."));
            ui.add_space(12.0);
            let (mut can, cant) = m.says(report.what);
            // (Not that it keeps its own saves on this PC, right under where it says that it's gone when it's closed: nothing of it stays.)
            can.retain(|c| pyr_proto::made::can_of("saves").is_none_or(|s| s.can != c));
            let line = |ui: &mut egui::Ui, words: &str, on: bool| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(16.0, 18.0), Sense::hover());
                    if on {
                        ui.painter().circle_filled(r.center(), 4.0, theme::ONLINE());
                    } else {
                        ui.painter().circle_stroke(r.center(), 4.0, Stroke::new(1.5f32, theme::LIVE()));
                    }
                    ui.label(RichText::new(words).color(theme::BODY()));
                });
            };
            ui.label(super::desk::small("It can"));
            if can.is_empty() {
                line(ui, "Run in a page of its own, inside Pyr", true);
            }
            can.iter().for_each(|c| line(ui, c, true));
            ui.add_space(8.0);
            ui.label(super::desk::small("It can't"));
            cant.iter().for_each(|c| line(ui, c, false));
            ui.add_space(18.0);
            ui.horizontal(|ui| {
                go = ui.add(theme::primary_button("Try it").min_size(vec2(104.0, 36.0))).clicked();
                close = ui.add(plain("Not now", 84.0)).clicked();
            });
        });
        if go {
            let Some(Tried::Here(files, report)) = self.tries.all.lock().remove(&id) else { return };
            self.tries.all.lock().insert(id, Tried::Here(files.clone(), report.clone()));
            match report.what {
                What::App => self.try_made(ctx, st, files, report.manifest),
                What::Plugin => self.plugins.try_script(files, report.manifest),
            }
        }
        if go || close || resp.should_close() {
            self.tries.asks = None;
        }
    }
}

impl super::Studio {
    /// Packs it, to go to these people (`packed`).
    fn hand_over(&mut self, ctx: &egui::Context, stage: &Arc<Stage>, to: Vec<String>) {
        self.write_open();
        let (packed, back, ctx, p) = (self.packed.clone(), self.back.clone(), ctx.clone(), stage.now().project.clone());
        stage.on_disk(move || {
            let made = || -> anyhow::Result<PathBuf> {
                let dir = p.dir.with_extension("send");
                let _ = std::fs::remove_dir_all(&dir);
                std::fs::create_dir_all(&dir)?;
                let at = dir.join(file_name(&p.name));
                std::fs::write(&at, pack(&p.all()?)?)?;
                Ok(at)
            };
            match made() {
                Ok(at) => *packed.lock() = Some((at, p.name.clone(), to)),
                Err(e) => back.lock().toasts.push((format!("It couldn't be packed: {e:#}"), true)),
            }
            ctx.request_repaint();
        });
    }

    /// Whether what's open can be handed over (a skin has its own way).
    pub fn can_share(sort: Sort) -> bool {
        sort != Sort::Skin
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pyr_engine::state::ConnStatus;
    use pyr_proto::control::{Dm, Member};

    /// Whoever I'm in a call with, my friends and those I've written with; those in the call first; and nobody it can't get to, no bot and nobody I've blocked.
    #[test]
    fn who_it_can_be_handed_to() {
        let mut s = ServerView::new("camp".into(), "Camp".into(), "127.0.0.1:1".into());
        s.status = ConnStatus::Connected;
        s.features.push(DM_FILES_FEATURE.to_string());
        for (uid, online, bot) in [("me", true, false), ("zoe", true, false), ("ann", false, false), ("bob", true, false), ("cat", true, false), ("mean", true, false), ("claude", true, true)] {
            s.members.insert(uid.into(), Member { user_id: uid.into(), name: uid.into(), online, bot, ..Default::default() });
        }
        for (id, with) in [(1, "ann"), (2, "bob"), (3, "mean"), (4, "claude"), (5, "gone")] {
            s.upsert_dm(Dm { id, with: with.into(), last_message: None, last_from: None });
        }
        s.relations.insert("cat".into(), RelationKind::Friend);
        let mut st = AppState { my_uid: "me".into(), servers: vec![s], ..Default::default() };
        st.blocked.insert("mean".into());
        let call = ["me", "zoe", "claude"].map(String::from).into_iter().collect();
        let names = |st: &AppState| who_to(st, &call).into_iter().map(|w| (w.name, w.call)).collect::<Vec<_>>();
        assert_eq!(names(&st), [("zoe", true), ("bob", false), ("cat", false), ("ann", false)].map(|(n, c)| (n.to_string(), c)));
        // On a server that isn't there just now, there's nobody.
        st.servers[0].status = ConnStatus::Connecting;
        assert!(names(&st).is_empty());
        assert!(in_my_call(&st).is_empty(), "I'm in no call");
    }

    #[test]
    fn its_file_has_a_name_any_pc_can_have() {
        assert_eq!(file_name("Trivia Night"), "Trivia Night.pyrapp");
        assert_eq!(file_name("A/B: \"C\"?."), "A-B- -C--.pyrapp");
        assert_eq!(file_name(" . "), "App.pyrapp");
        assert!(is_one("Trivia Night.PyrApp") && !is_one("pyrapp") && !is_one("a.pyrapp.exe"));
    }
}
