//! The Studio (0.17.0): apps, plugins and skins made inside Pyr. Blue: "We want people to be able to make an app within Pyr, we
//! also want plugins that change the way Pyr functions", "build it", "allow connect via mcp in the Studio".
//!
//! - `pyr_engine::studio`: the projects, on the disk, and the door an AI comes in by.
//! - `stage`: the project that's open, running. The window draws it, and an AI works on it.
//! - `running`, `page.js`: an app that runs, and what it sees as `pyr`. `apps`: those that are open from the Library.
//! - `crate::plugins::addon`, `plugins/script`: a plugin that runs.
//! - `share`: handing one to friends, to try.
//! - `pages`, `desk`, `little`, `boxes`, `code`: what it looks like. `ais`: letting one's own AI in.

pub mod ais;
pub mod apps;
mod boxes;
pub mod code;
pub mod desk;
pub mod disk;
pub mod last;
pub mod little;
pub mod pages;
pub mod running;
pub mod share;
pub mod stage;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;
use parking_lot::Mutex;
use pyr_engine::Engine;
use pyr_engine::state::AppState;
use pyr_engine::studio::{About, Project, Sent, Sort};
use pyr_proto::control::PluginSubmission;

use crate::app::{Act, PyrApp};
use crate::plugins::addon::Place;
use disk::Disk;
use running::{Around, Person, Running};
use stage::Stage;

/// What's on the left of a project's page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Side {
    #[default]
    Say,
    Code,
    Files,
}

/// A file that's open to be written in.
pub struct Open {
    pub path: String,
    pub text: String,
    /// As it is on the disk, and the project's turn it was read at.
    pub was: String,
    pub turn: u64,
    /// Written in since then.
    pub typed: Option<Instant>,
    /// What's in it couldn't be written: it's here and nowhere else.
    pub kept: bool,
}

/// What's typed in the editor and not written yet, by the name it's left under for when Pyr goes at once (`last`).
const TYPED: &str = "typed in the Studio";

/// What the thread for the disk hands back.
#[derive(Default)]
struct Back {
    /// The projects, and the number each was last sent in as.
    list: Option<Vec<(Project, Option<i64>)>>,
    opened: Option<Result<(Project, About), String>>,
    /// Of which project, which file, as of when, and what's in it.
    text: Option<(String, String, u64, Result<String, String>)>,
    /// The file that couldn't be written.
    unwritten: Option<String>,
    ais: Option<Vec<ais::Ai>>,
    connected: Vec<(&'static str, Result<(), String>)>,
    toasts: Vec<(String, bool)>,
}

pub struct Studio {
    pub config: PathBuf,
    disk: Disk,
    back: Arc<Mutex<Back>>,
    /// The projects, once they've been read (again each time the page is opened, and every few seconds while it is).
    pub list: Option<Vec<Project>>,
    pub sent: HashMap<String, i64>,
    asked: Option<Instant>,
    pub stage: Option<Arc<Stage>>,
    /// What the open project's played together by, while it is.
    plays: Option<String>,
    /// One's being opened.
    pub opening: bool,
    /// What's to be made, and what it's to be called.
    pub naming: Option<(Sort, String)>,
    pub side: Side,
    pub open: Option<Open>,
    asked_for: Option<(String, u64)>,
    /// What's being typed for the AI; for a plugin that's being tried, too.
    pub talk: String,
    pub typed: String,
    /// What a plugin that's tried has said there, and what's open from it.
    pub tried: little::Tried,
    /// The AIs on this PC, once they've been looked for, and the one that's being set up.
    pub ais: Option<Vec<ais::Ai>>,
    pub connecting: Option<&'static str>,
    pub connect_open: bool,
    pub just_connected: Option<&'static str>,
    pub publish: bool,
    pub contact: String,
    pub agree: bool,
    pub sends_before: Option<u64>,
    /// The project that's on its way there, till it's known what became of it.
    sending: Option<Project>,
    /// When it was last asked how what I've sent in stands, and whether the Studio was before me the last time.
    stands_asked: Option<Instant>,
    was_seen: bool,
    /// What's to go to the Library, once it's been read off the disk.
    pub outgoing: Arc<Mutex<Option<Box<PluginSubmission>>>>,
    pub deleting: Option<String>,
    /// Who to hand it to; and it, packed, on its way to them.
    pub share: Option<share::Share>,
    #[allow(clippy::type_complexity)]
    packed: Arc<Mutex<Option<(PathBuf, String, Vec<String>)>>>,
    /// A link in an app, that's to open in the browser if the person says so.
    /// (And since when that's asked.)
    pub link: Option<(String, Instant)>,
    pub toasts: Vec<(String, bool)>,
}

/// The projects, and what each was last sent in as.
fn listed(config: &Path) -> Vec<(Project, Option<i64>)> {
    pyr_engine::studio::list(config).into_iter().map(|p| (p.clone(), p.about().sent.last().map(|s| s.number))).collect()
}

impl Studio {
    pub fn new(config: &Path) -> Studio {
        Studio {
            config: config.to_path_buf(),
            disk: Disk::new(),
            back: Arc::default(),
            list: None,
            sent: HashMap::new(),
            asked: None,
            stage: None,
            plays: None,
            opening: false,
            naming: None,
            side: Side::default(),
            open: None,
            asked_for: None,
            talk: String::new(),
            typed: String::new(),
            tried: little::Tried::default(),
            ais: None,
            connecting: None,
            connect_open: false,
            just_connected: None,
            publish: false,
            contact: String::new(),
            agree: false,
            sends_before: None,
            sending: None,
            stands_asked: None,
            was_seen: false,
            outgoing: Arc::default(),
            deleting: None,
            share: None,
            packed: Arc::default(),
            link: None,
            toasts: Vec::new(),
        }
    }

    /// Reads the projects again, if it's been a while (or `now`).
    pub fn refresh(&mut self, ctx: &egui::Context, now: bool) {
        if !now && self.asked.is_some_and(|t| t.elapsed() < Duration::from_secs(4)) {
            return;
        }
        self.asked = Some(Instant::now());
        let (config, back, ctx) = (self.config.clone(), self.back.clone(), ctx.clone());
        self.disk.does(move || {
            let l = listed(&config);
            back.lock().list = Some(l);
            ctx.request_repaint();
        });
    }

    /// Starts a new one, and opens it.
    pub fn make(&mut self, ctx: &egui::Context, sort: Sort, name: String, author: String) {
        self.opening = true;
        let (config, back, ctx) = (self.config.clone(), self.back.clone(), ctx.clone());
        self.disk.does(move || {
            let r = pyr_engine::studio::start(&config, sort, &name, &author).map(|p| (p.clone(), p.about())).map_err(|e| format!("{e:#}"));
            back.lock().opened = Some(r);
            ctx.request_repaint();
        });
    }

    pub fn open(&mut self, ctx: &egui::Context, id: &str) {
        self.opening = true;
        let (config, back, ctx, id) = (self.config.clone(), self.back.clone(), ctx.clone(), id.to_string());
        self.disk.does(move || {
            let r = pyr_engine::studio::open(&config, &id).map(|p| (p.clone(), p.about())).map_err(|e| format!("{e:#}"));
            back.lock().opened = Some(r);
            ctx.request_repaint();
        });
    }

    pub fn delete(&mut self, ctx: &egui::Context, id: &str) {
        let (config, back, ctx, id) = (self.config.clone(), self.back.clone(), ctx.clone(), id.to_string());
        self.disk.does(move || {
            let r = pyr_engine::studio::open(&config, &id).and_then(Project::delete);
            let mut b = back.lock();
            if let Err(e) = r {
                b.toasts.push((format!("{e:#}"), true));
            }
            b.list = Some(listed(&config));
            ctx.request_repaint();
        });
    }

    /// Closes the project that's open. What's been typed and not written yet is written first.
    pub fn close(&mut self) {
        self.write_open();
        if let Some(s) = self.stage.take() {
            s.shut();
            let running = s.now().running.take();
            if let Some(r) = running {
                r.close();
            }
        }
        (self.open, self.asked_for, self.publish, self.connect_open, self.asked) = (None, None, false, false, None);
        self.tried = little::Tried::default();
    }

    /// Which AI to let in.
    pub fn show_connect(&mut self, ctx: &egui::Context) {
        self.connect_open = true;
        self.look_for_ais(ctx);
    }

    /// Gets it ready to go to the Library (`outgoing`).
    pub fn send(&mut self, ctx: &egui::Context, stage: &Arc<Stage>, author: String) {
        self.write_open();
        let (out, back, ctx, contact, p) = (self.outgoing.clone(), self.back.clone(), ctx.clone(), self.contact.clone(), stage.now().project.clone());
        self.sending = Some(p.clone());
        // (On the thread that writes it: after what was typed a moment ago, never before.)
        stage.on_disk(move || {
            match p.submission(&author, &contact) {
                Ok(s) => *out.lock() = Some(Box::new(s)),
                Err(e) => back.lock().toasts.push((format!("{e:#}"), true)),
            }
            ctx.request_repaint();
        });
    }

    /// What was sent in is noted with the project, by the number it was given, whether it's still open or not: a new version goes by that number.
    pub fn sent(&mut self, st: &AppState, acts: &mut Vec<Act>) {
        let Some(before) = self.sends_before else { return };
        if self.sending.is_none() || st.plugin_sends_done <= before {
            return;
        }
        let Some(p) = self.sending.take() else { return };
        let Some(number) = st.plugin_sent.filter(|_| st.plugin_send == pyr_engine::state::BugSend::Sent) else { return };
        let s = Sent { number, version: p.version.clone(), at: pyr_proto::now_ms() };
        self.sent.insert(p.id.clone(), number);
        match self.stage.as_ref().filter(|s| s.now().project.id == p.id) {
            Some(stage) => {
                let mut n = stage.now();
                n.about.sent.push(s);
                stage.keep_about(&n);
            }
            None => self.disk.does(move || {
                let mut a = p.about();
                a.sent.push(s);
                if let Err(e) = p.keep_about(&a) {
                    tracing::warn!("the Studio couldn't note what was sent in: {e:#}");
                }
            }),
        }
        acts.push(Act::MySubmissions);
    }

    /// How what I've sent in stands is asked for as I come to the Studio, and now and then while I'm there.
    fn how_it_stands(&mut self, seen: bool, acts: &mut Vec<Act>) {
        let came = seen && !std::mem::replace(&mut self.was_seen, seen);
        if !seen {
            return;
        }
        let any = !self.sent.is_empty() || self.stage.as_ref().is_some_and(|s| !s.now().about.sent.is_empty());
        if any && self.stands_asked.is_none_or(|t| t.elapsed() > Duration::from_secs(if came { 10 } else { 120 })) {
            self.stands_asked = Some(Instant::now());
            acts.push(Act::MySubmissions);
        }
    }

    /// Has a file read, to be written in.
    pub fn read(&mut self, ctx: &egui::Context, path: &str) {
        let Some(s) = &self.stage else { return };
        let (p, turn) = {
            let n = s.now();
            (n.project.clone(), n.turn)
        };
        if self.asked_for.as_ref().is_some_and(|(a, t)| a == path && *t == turn) {
            return;
        }
        self.asked_for = Some((path.to_string(), turn));
        let (back, ctx, path) = (self.back.clone(), ctx.clone(), path.to_string());
        // (On the thread that writes it: what was typed last is in it.)
        s.on_disk(move || {
            let r = p.read(&path).map_err(|e| format!("{e:#}")).and_then(|b| String::from_utf8(b).map_err(|_| "It isn't text.".to_string()));
            back.lock().text = Some((p.id.clone(), path, turn, r));
            ctx.request_repaint();
        });
    }

    /// Writes what's been typed in the open file, if anything has.
    pub fn write_open(&mut self) {
        let (Some(s), Some(o)) = (&self.stage, &mut self.open) else { return };
        if (o.typed.take().is_some() || std::mem::take(&mut o.kept)) && o.text != o.was {
            o.was = o.text.clone();
            last::done(TYPED);
            let (path, text, back) = (o.path.clone(), o.text.clone(), self.back.clone());
            s.change(move |p| {
                let r = p.write(&path, text.as_bytes());
                if r.is_err() {
                    back.lock().unwritten = Some(path);
                }
                r
            });
        }
    }

    /// Looks for the AIs that are here.
    pub fn look_for_ais(&mut self, ctx: &egui::Context) {
        let Some(exe) = crate::connector::connector() else {
            self.ais = Some(Vec::new());
            return;
        };
        let (args, back, ctx) = (crate::connector::args(&self.config), self.back.clone(), ctx.clone());
        self.disk.does(move || {
            let v = ais::here(&exe, &args);
            back.lock().ais = Some(v);
            ctx.request_repaint();
        });
    }

    pub fn connect(&mut self, ctx: &egui::Context, ai: &ais::Ai) {
        let Some(exe) = crate::connector::connector() else { return };
        self.connecting = Some(ai.name);
        let (args, back, ctx, ai) = (crate::connector::args(&self.config), self.back.clone(), ctx.clone(), ai.clone());
        self.disk.does(move || {
            let r = ais::connect(&ai, &exe, &args);
            let mut b = back.lock();
            b.connected.push((ai.name, r));
            b.ais = Some(ais::here(&exe, &args));
            ctx.request_repaint();
        });
    }

    /// The graphics card was opened anew: what runs is drawn on it again.
    pub fn again(&self) {
        if let Some(s) = &self.stage {
            s.now().running.iter().for_each(Running::again);
        }
    }

    /// Takes in what the thread for the disk handed back. `seen`: the Studio's page is on the screen.
    pub fn step(&mut self, ctx: &egui::Context, around: Option<(Around, Place)>, seen: bool) {
        let b = std::mem::take(&mut *self.back.lock());
        if let Some(l) = b.list {
            self.sent = l.iter().filter_map(|(p, n)| Some((p.id.clone(), (*n)?))).collect();
            self.list = Some(l.into_iter().map(|p| p.0).collect());
        }
        self.toasts.extend(b.toasts);
        if let Some(v) = b.ais {
            self.ais = Some(v);
        }
        for (name, r) in b.connected {
            self.connecting = None;
            match r {
                Ok(()) => self.just_connected = Some(name),
                Err(e) => self.toasts.push((e, true)),
            }
        }
        match b.opened {
            Some(Ok((p, about))) => {
                self.close();
                self.opening = false;
                if let Some((a, place)) = around.clone() {
                    self.side = if p.sort == Sort::Skin { Side::Files } else { Side::Say };
                    let s = Stage::open(ctx, p, about, a, place);
                    // (An AI may come in as soon as one's open: that's the switch's to say, and it's on till it's turned off.)
                    s.let_in(&self.config);
                    self.stage = Some(s);
                }
            }
            Some(Err(e)) => {
                self.opening = false;
                self.toasts.push((e, true));
            }
            None => {}
        }
        if let Some(path) = b.unwritten
            && let Some(o) = self.open.as_mut().filter(|o| o.path == path)
        {
            // (It's in the window alone: it's written with whatever's typed next, or as the project's closed.)
            (o.was, o.kept) = (String::new(), true);
        }
        // (It may have been asked for by the one that was open before.)
        let its = self.stage.as_ref().map(|s| s.now().project.id.clone());
        if let Some((_, path, turn, r)) = b.text.filter(|t| its.as_ref() == Some(&t.0)) {
            match r {
                Ok(text) => {
                    // (What's been typed meanwhile isn't written over by what was there before, and nor is what couldn't be written.)
                    let typing = self.open.as_ref().is_some_and(|o| o.path == path && (o.typed.is_some() || o.kept));
                    if !typing {
                        self.open = Some(Open { path, was: text.clone(), text, turn, typed: None, kept: false });
                    }
                }
                Err(e) => {
                    self.open = None;
                    self.toasts.push((e, true));
                }
            }
        }
        let Some(s) = self.stage.clone() else { return };
        s.step(around);
        {
            let mut n = s.now();
            if let Some(r) = &mut n.running {
                r.watched(seen);
            }
        }
        // What's typed is written once the typing stops, and what an AI wrote meanwhile is read again.
        if let Some(o) = &self.open {
            match o.typed {
                Some(t) if t.elapsed() >= Duration::from_millis(500) => self.write_open(),
                Some(t) => ctx.request_repaint_after(Duration::from_millis(500) - t.elapsed()),
                None if !o.kept && o.turn != s.now().turn => {
                    let path = o.path.clone();
                    self.read(ctx, &path);
                }
                None => {}
            }
        }
    }
}

/// Pyr's window is there to be looked at: it isn't minimized, nor down by the clock.
pub fn window_up(ctx: &egui::Context) -> bool {
    let up = !ctx.input(|i| i.viewport().minimized.unwrap_or(false));
    #[cfg(windows)]
    let up = up && !crate::tray::window_hidden();
    up
}

/// How things are around a project that runs: who I am, who's in the call with me, and the skin's colors.
pub fn around(st: &AppState) -> Around {
    let mut call = Vec::new();
    if let Some(c) = &st.call {
        if let Some(s) = st.server(&c.server_key) {
            for v in s.voice_in(c.channel_id) {
                let p = Person { id: person_id(&v.user_id), name: s.member_name(&v.user_id), talking: c.speaking.contains(&v.session), host: false };
                if v.user_id == st.my_uid { call.insert(0, p) } else { call.push(p) }
            }
        }
    }
    Around { me: Person { id: person_id(&st.my_uid), name: st.my_name.clone(), talking: false, host: false }, call, theme: running::colors() }
}

/// Keeps an app in step with the others' who have it open too, if it's one that's played together: who they are, and what
/// they've said to it. `was`: what it went by the last time; `now`: what it goes by, and it (none: it isn't open).
pub fn together(engine: &Engine, st: &AppState, was: &mut Option<String>, now: Option<(&str, &mut Running)>) {
    let now = now.filter(|(_, r)| r.manifest.uses("together"));
    if was.as_deref() != now.as_ref().map(|n| n.0) {
        if let Some(w) = was.take() {
            engine.play_open(&w, false);
        }
        if let Some((name, _)) = &now {
            engine.play_open(name, true);
            *was = Some(name.to_string());
        }
    }
    let Some((name, r)) = now else { return };
    let players = engine.players(name);
    let server = st.call.as_ref().and_then(|c| st.server(&c.server_key));
    let called = |uid: &str| if uid == st.my_uid { st.my_name.clone() } else { server.map_or_else(|| st.name_of(uid), |s| s.member_name(uid)) };
    let people: Vec<Person> = players.iter().map(|p| Person { id: person_id(&p.uid), name: called(&p.uid), talking: false, host: p.host }).collect();
    r.with(people.clone());
    for (from, data) in engine.play_heard(name) {
        if let Some(i) = players.iter().position(|p| p.session == from) {
            r.heard(&data, &people[i]);
        }
    }
}

/// An app says something to the others', or to one of them (by the id it knows them by).
pub fn says(engine: &Engine, name: &str, data: &str, to: Option<&str>) {
    match to {
        None => engine.play_say(name, data, None),
        Some(id) => {
            if let Some(p) = engine.players(name).into_iter().find(|p| person_id(&p.uid) == id) {
                engine.play_say(name, data, Some(&p.uid));
            }
        }
    }
}

impl PyrApp {
    /// Each frame: the project that's open in the Studio goes on, whether its page is on the screen or not, and what it asked
    /// of Pyr is done.
    pub(crate) fn studio_step(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        use crate::plugins::{Page, Tab};
        let engine = self.engine.clone();
        let st = engine.state();
        let seen = self.ui.plugins_open && self.plugins.program_page.is_none() && self.plugins.page == Page::Plugins && self.plugins.tab == Tab::Studio && window_up(ctx);
        let around = (seen || self.studio.stage.is_some()).then(|| (around(&st), Place { me: st.my_name.clone(), server: "Campfire".into(), channel: "general".into() }));
        self.studio.step(ctx, around, seen);
        self.studio.sent(&st, acts);
        self.studio.how_it_stands(seen, acts);
        self.studio_sends(&st, acts);
        self.studio_boxes(ctx, &st);
        let stage = self.studio.stage.clone();
        let (mut asked, mut name) = (Vec::new(), String::new());
        match &stage {
            Some(s) => {
                let mut n = s.now();
                let n = &mut *n;
                name = n.project.name.clone();
                let its = n.plays.as_deref().zip(n.running.as_mut());
                together(&engine, &st, &mut self.studio.plays, its);
                asked = std::mem::take(&mut n.asked);
            }
            None => together(&engine, &st, &mut self.studio.plays, None),
        }
        let plays = self.studio.plays.clone();
        for a in asked {
            self.app_asked(a, &name, plays.as_deref(), true, acts);
        }
    }
}

/// Someone, as an app's told of them: the same each time, and nothing that says who they are anywhere else.
fn person_id(uid: &str) -> String {
    pyr_proto::release::sha256_hex(format!("an app's own {uid}").as_bytes())[..16].to_string()
}
