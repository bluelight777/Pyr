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
mod draw;
pub mod friends;
pub mod last;
pub mod little;
pub mod pages;
pub mod running;
pub mod share;
pub mod skins;
pub mod stage;
mod still;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;
use parking_lot::Mutex;
use pyr_engine::Engine;
use pyr_engine::state::AppState;
use pyr_engine::studio::door::Guest;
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
    /// Which of those left for when Pyr goes at once (`last`) has what's typed in it.
    pub hand: u64,
}

/// One that's on its way to the Library, till it's known what became of it.
struct Sending {
    project: Project,
    /// How many had been sent by then, of whatever, as this was handed over (none: it's still being read off the disk).
    before: Option<u64>,
}

/// What's typed in the editor and not written yet, by the name it's left under for when Pyr goes at once (`last`).
const TYPED: &str = "typed in the Studio";

/// What the thread for the disk hands back.
#[derive(Default)]
struct Back {
    /// The projects, and the number each was last sent in as.
    list: Option<Vec<(Project, Option<i64>)>>,
    opened: Option<Result<(Project, About), String>>,
    /// A file that was read: its project, its name, the turn it was read at, how often what's typed had been handed over to be written by then, and what's in it.
    text: Option<(String, String, u64, u64, Result<String, String>)>,
    /// The files that couldn't be written: of which project, and what was to be in them.
    unwritten: Vec<(String, String, String)>,
    /// What was to be sent in couldn't be got ready, and why.
    unsent: Option<String>,
    ais: Option<Vec<ais::Ai>>,
    /// What came of clicking on one of them.
    brought: Vec<Came>,
    toasts: Vec<(String, bool)>,
    /// Projects that were left with something changed a moment before, once that's on the disk. (Whether it's to go on as it was here: what's in it is an AI's, half done.)
    left: Vec<(String, bool)>,
}

/// Which AI that was, and what came of the click on it, with the window that was opened for it, if one was.
type Came = (&'static str, Result<(ais::Brought, Option<crate::terminal::Window>), String>);

/// An AI that was clicked, on its way in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coming {
    pub name: &'static str,
    /// When that was, and since when what came of it has been known.
    clicked: Instant,
    since: Instant,
    /// What came of the click. (None yet: it's being seen to.)
    pub brought: Option<ais::Brought>,
    /// The window that was opened for it has closed.
    closed: bool,
}

impl Coming {
    fn new(name: &'static str) -> Coming {
        Coming { name, clicked: Instant::now(), since: Instant::now(), brought: None, closed: false }
    }

    /// It may well come yet. After this long it can be clicked again.
    pub fn on_its_way(&self) -> bool {
        !self.closed && self.brought != Some(ais::Brought::SetUp) && self.since.elapsed() < Duration::from_secs(60)
    }

    /// Whether that's the one that was clicked. (In a window of its own it came after that; and one that was there already has asked for something since. Another Claude Code of theirs, with
    /// nothing to do with this, was taken for the one that was on its way. An outside reader, Dec 26.)
    pub fn is(&self, g: &Guest) -> bool {
        g.who == self.name && if matches!(self.brought, Some(ais::Brought::Opened { .. })) { g.since >= self.clicked } else { g.last >= self.clicked }
    }

    /// What's said meanwhile. (`there`: its program has found Pyr, and hasn't been told to work here.)
    pub fn words(&self, there: bool) -> String {
        use ais::Brought::*;
        let (name, long) = (self.name, self.since.elapsed().as_secs());
        match self.brought {
            None | Some(SetUp) => String::new(),
            Some(Opened { .. }) if self.closed => format!("{name}'s window closed before it had come in. Click on it to open it again."),
            Some(Opened { first: true }) if !there && long < 45 => format!("{name} is opening in a window of its own. The first time, it asks if you trust the folder Pyr gave it: choose “Yes, I trust this folder” there, and it comes in by itself."),
            Some(Opened { .. }) if long < 20 => format!("{name} is opening in a window of its own, and comes in by itself. It can touch the project that's open here, and nothing else."),
            // (It never comes where it's to sign in first, say, or is at its limit: "comes in by itself" was said for good.)
            Some(Opened { .. }) => format!("{name} hasn't come in yet. Look at its window{}: it says there what it's waiting for.", if cfg!(windows) { ", on the taskbar" } else { "" }),
            Some(Typed { .. }) if there || long < 20 => format!("{name} is open with the words typed in. Press Enter there."),
            // (It looks for programs like Pyr's as it starts, and at no other time.)
            Some(Typed { .. }) => format!("{name} is open with the words typed in: press Enter there. If it says it can't find Pyr, it was open before Pyr was added: right-click its icon by the clock, choose Quit, and click on it here again."),
        }
    }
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
    /// An app that's being made has the whole desk, with nothing beside it.
    pub big: bool,
    pub open: Option<Open>,
    /// What was typed in a file that couldn't be written, and isn't the one that's open: by its project and its name, for when it's opened again.
    left: HashMap<(String, String), String>,
    asked_for: Option<(String, u64)>,
    /// How many times what's been typed was handed over to be written.
    writes: u64,
    /// What's being typed for the AI; for a plugin that's being tried, too. (And what was, in projects that were left with it: it's theirs.)
    pub talk: String,
    talks: HashMap<String, String>,
    pub typed: String,
    /// What a plugin that's tried has said there, and what's open from it.
    pub tried: little::Tried,
    /// Since when a picture of the project's place in the window is on its way, for an AI.
    pub photo: Option<(Instant, egui::Rect, f32)>,
    /// All of Pyr's to wear the skin that's being made; which one it wears, as of which start of it; and what's been picked for it and isn't written yet.
    pub wear: bool,
    wore: skins::Wore,
    picks: skins::Picks,
    behind: skins::Behind,
    /// Whether the one that's among my skins is this very one: as of which start of it, and of when that one was put there.
    kept: Option<((u64, i64), bool)>,
    /// Which project was open the last time, and at which start of it; and those that were left with something changed that hadn't begun yet.
    own_at: Option<(String, u64)>,
    left_off: Vec<(String, bool)>,
    /// The project that was closed last, and the thread that what's still to be written of it is on.
    last: Option<(String, disk::Disk)>,
    /// The AIs on this PC, once they've been looked for, and the one that was clicked last.
    pub ais: Option<Vec<ais::Ai>>,
    pub coming: Option<Coming>,
    its_window: Option<crate::terminal::Window>,
    pub connect_open: bool,
    /// It was opened to have an AI begin: none was at work then.
    connect_waits: bool,
    pub publish: bool,
    pub contact: String,
    pub agree: bool,
    sending: Option<Sending>,
    /// What became of the last that was: which project it was, and why it didn't go, if it didn't.
    pub came: Option<(String, Result<(), String>)>,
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

/// A project with what's known of it, or why it isn't opened: with that not to be read just now, nothing that was said in it would have been kept.
fn known(p: anyhow::Result<Project>) -> Result<(Project, About), String> {
    let p = p.map_err(|e| format!("{e:#}"))?;
    let about = p.about();
    if about.unread {
        return Err(format!("{} can't be opened just now: something else on this PC has its notes open. Try again in a moment.", p.name));
    }
    Ok((p, about))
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
            big: false,
            open: None,
            left: HashMap::new(),
            asked_for: None,
            writes: 0,
            talk: String::new(),
            talks: HashMap::new(),
            typed: String::new(),
            tried: little::Tried::default(),
            photo: None,
            wear: true,
            wore: None,
            picks: Default::default(),
            behind: None,
            kept: None,
            own_at: None,
            left_off: Vec::new(),
            last: None,
            ais: None,
            coming: None,
            its_window: None,
            connect_open: false,
            connect_waits: false,
            publish: false,
            contact: String::new(),
            agree: false,
            sending: None,
            came: None,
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

    /// Starts a new one, and opens it. (A skin begins with the colors that are worn: with Pyr's own, all of Pyr was another as soon as it was named, before anybody had picked
    /// anything.)
    pub fn make(&mut self, ctx: &egui::Context, sort: Sort, name: String, author: String) {
        self.opening = true;
        let (config, back, ctx) = (self.config.clone(), self.back.clone(), ctx.clone());
        let worn = crate::theme::worn_palette().filter(|_| sort == Sort::Skin);
        self.disk.does(move || {
            let r = pyr_engine::studio::start(&config, sort, &name, &author).and_then(|p| {
                if let Some(colors) = worn {
                    skins::begins_with(&p, &colors)?;
                }
                Ok(p)
            });
            let r = known(r);
            back.lock().opened = Some(r);
            ctx.request_repaint();
        });
    }

    pub fn open(&mut self, ctx: &egui::Context, id: &str) {
        self.opening = true;
        let (config, back, ctx, id) = (self.config.clone(), self.back.clone(), ctx.clone(), id.to_string());
        // (One that was open a moment ago has something on its way to the disk yet, what was said last maybe: it's read once that's there, on the thread that writes it.)
        let disk = self.last.as_ref().filter(|l| l.0 == id).map_or(&self.disk, |l| &l.1);
        disk.does(move || {
            let r = known(pyr_engine::studio::open(&config, &id));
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

    /// Closes the project that's open. What's been typed or picked and not written yet is written first.
    pub fn close(&mut self) {
        let writes = self.writes;
        self.write_open();
        if let Some(s) = self.stage.take() {
            self.last = Some((s.now().project.id.clone(), s.its_disk()));
            self.write_picks(&s);
            {
                // (Changed a moment ago, it hasn't begun as it is now yet: one that's on in this very Pyr would've stayed as it was.)
                let n = s.now();
                if n.project.sort == Sort::Plugin && (!n.apart && (writes != self.writes || Stage::starting(&n)) || n.rested) {
                    let (back, id) = (self.back.clone(), (n.project.id.clone(), n.apart));
                    s.on_disk(move || back.lock().left.push(id));
                }
            }
            let talk = std::mem::take(&mut self.talk);
            if !talk.trim().is_empty() {
                self.talks.insert(s.now().project.id.clone(), talk);
            }
            s.shut();
            let (running, friends) = {
                let mut n = s.now();
                (n.running.take(), std::mem::take(&mut n.friends))
            };
            if let Some(r) = running {
                r.close();
            }
            drop(friends);
        }
        (self.open, self.asked_for, self.publish, self.connect_open, self.asked, self.coming) = (None, None, false, false, None, None);
        self.tried = little::Tried::default();
    }

    /// Which AI to let in.
    pub fn show_connect(&mut self, ctx: &egui::Context) {
        (self.connect_open, self.connect_waits) = (true, !self.guests().iter().any(|g| g.works));
        self.look_for_ais(ctx);
    }

    /// The AIs that are here.
    fn guests(&self) -> Vec<Guest> {
        self.stage.as_ref().and_then(|s| s.door.lock().as_ref().map(|d| d.guests())).unwrap_or_default()
    }

    /// Whether that box has been seen to: an AI has begun since. (It stayed till "Done" was pressed, over what the AI was making.)
    fn has_begun(&self, guests: &[Guest]) -> bool {
        self.connect_waits && guests.iter().any(|g| g.works)
    }

    /// Gets it ready to go to the Library (`outgoing`). One at a time.
    pub fn send(&mut self, ctx: &egui::Context, stage: &Arc<Stage>, me: String) {
        if self.sending.is_some() {
            return;
        }
        self.write_open();
        let (out, back, ctx, contact, p) = (self.outgoing.clone(), self.back.clone(), ctx.clone(), self.contact.clone(), stage.now().project.clone());
        (self.sending, self.came) = (Some(Sending { project: p.clone(), before: None }), None);
        // (On the thread that writes it: after what was typed a moment ago, never before.)
        stage.on_disk(move || {
            match p.submission(&me, &contact) {
                Ok(s) => *out.lock() = Some(Box::new(s)),
                Err(e) => back.lock().unsent = Some(format!("{e:#}")),
            }
            ctx.request_repaint();
        });
    }

    /// One's on its way there.
    pub fn sends(&self) -> bool {
        self.sending.is_some()
    }

    /// It's been handed over, `done` having gone before it.
    pub fn handed_over(&mut self, done: u64) {
        if let Some(s) = &mut self.sending {
            s.before = Some(done);
        }
    }

    /// What was sent in is noted with the project, by the number it was given, whether it's still open or not: a new version goes by that number. (That's of this
    /// one, however many tries it took: after one that failed, the next was never noted, and nothing of it could be sent again.)
    pub fn sent(&mut self, st: &AppState, acts: &mut Vec<Act>) {
        use pyr_engine::state::BugSend;
        if self.sending.as_ref().and_then(|s| s.before).is_none_or(|before| st.plugin_sends_done <= before) {
            return;
        }
        let Some(p) = self.sending.take().map(|s| s.project) else { return };
        let why = if let BugSend::Failed { message, .. } = &st.plugin_send { Err(message.clone()) } else { Ok(()) };
        self.came = Some((p.id.clone(), why));
        let Some(number) = st.plugin_sent.filter(|_| st.plugin_send == BugSend::Sent) else { return };
        let s = Sent { number, version: p.version.clone(), at: pyr_proto::now_ms() };
        self.sent.insert(p.id.clone(), number);
        match self.stage.as_ref().filter(|s| s.now().project.id == p.id) {
            Some(stage) => {
                let mut n = stage.now();
                n.about.sent.push(s);
                stage.keep_about(&n);
            }
            None => self.disk.does(move || {
                // (Without its number the next version of it would be another thing: that's waited for.)
                let mut a = p.about();
                for _ in 0..5 {
                    if a.unread {
                        a = p.about();
                    }
                }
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
        let came = !std::mem::replace(&mut self.was_seen, seen) && seen;
        if !seen {
            return;
        }
        let any = !self.sent.is_empty() || self.stage.as_ref().is_some_and(|s| !s.now().about.sent.is_empty());
        // (Thirty an hour is all the Library's server answers one place, whoever asks there.)
        if any && self.stands_asked.is_none_or(|t| t.elapsed() > Duration::from_secs(if came { 20 } else { 300 })) {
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
        let (back, ctx, path, writes) = (self.back.clone(), ctx.clone(), path.to_string(), self.writes);
        // (On the thread that writes it: what was typed last is in it.)
        s.on_disk(move || {
            let r = p.read(&path).map_err(|e| format!("{e:#}")).and_then(|b| String::from_utf8(b).map_err(|_| "It isn't text.".to_string()));
            back.lock().text = Some((p.id.clone(), path, turn, writes, r));
            ctx.request_repaint();
        });
    }

    /// Writes what's been typed in the open file, if anything has.
    pub fn write_open(&mut self) {
        let (Some(s), Some(o)) = (&self.stage, &mut self.open) else { return };
        if !(o.typed.take().is_some() | std::mem::take(&mut o.kept)) {
            return;
        }
        if o.text == o.was {
            // (Taken out again as it was typed. What was left to be written is nothing any more: it went over what an AI had done since, as Pyr closed.)
            last::done(TYPED);
            return;
        }
        self.writes += 1;
        let before = std::mem::replace(&mut o.was, o.text.clone());
        let (path, text, back, hand) = (o.path.clone(), o.text.clone(), self.back.clone(), o.hand);
        s.change(move |p| {
            // (An AI may have written in it while it was typed in. What the person has before them is what goes there, and what it wrote can be come back to. With nothing known of what
            // was there before, it had been empty, say, or couldn't be written the last time, that's kept too, and nothing's said: it may be their own.)
            let others = p.read(&path).is_ok_and(|now| now != before.as_bytes() && now != text.as_bytes());
            if others && p.keep().is_ok() && !before.is_empty() {
                back.lock().toasts.push((format!("{path} had been changed while you typed. It has what you typed now: Undo, under Say it, has it as it was."), false));
            }
            let r = p.write(&path, text.as_bytes());
            match r {
                // (Now it's there, and not when it was given to the thread for it, which may be at something long. What couldn't be is tried once more as Pyr goes.)
                Ok(()) => last::written(TYPED, hand),
                Err(_) => back.lock().unwritten.push((p.id.clone(), path, text)),
            }
            r
        });
    }

    /// What's typed in the open file and isn't on the disk is put by, for when it's opened again: another takes its place in the window.
    fn put_by(&mut self) {
        let Some(id) = self.stage.as_ref().map(|s| s.now().project.id.clone()) else { return };
        if let Some(o) = self.open.take_if(|o| o.typed.is_some() || o.kept) {
            self.leave(id, o.path, o.text);
        }
    }

    fn leave(&mut self, id: String, path: String, text: String) {
        self.toasts.push((format!("What you typed in {path} couldn't be written. It's kept: open {path} again, and it's there."), true));
        self.left.insert((id, path), text);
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

    /// One of them was clicked: it's brought in. (On a thread of its own. It waits for programs that aren't Pyr's, and what's typed is to be written meanwhile.)
    pub fn bring(&mut self, ctx: &egui::Context, ai: &ais::Ai) {
        let Some(exe) = crate::connector::connector() else { return };
        (self.coming, self.its_window) = (Some(Coming::new(ai.name)), None);
        let (config, back, ctx, ai) = (self.config.clone(), self.back.clone(), ctx.clone(), ai.clone());
        let name = ai.name;
        let made = std::thread::Builder::new().name("pyr-studio-ai".into()).spawn(move || {
            let args = crate::connector::args(&config);
            let r = ais::bring(&ai, &exe, &args, &config);
            let v = ais::here(&exe, &args);
            let mut b = back.lock();
            b.brought.push((ai.name, r));
            b.ais = Some(v);
            ctx.request_repaint();
        });
        if let Err(e) = made {
            self.back.lock().brought.push((name, Err(format!("{name} couldn't be opened: {e}"))));
        }
    }

    /// What came of it; and whether it's in.
    fn comes(&mut self, brought: Vec<Came>, guests: &[Guest]) {
        for (name, r) in brought {
            match r {
                Ok((how, window)) => {
                    if let Some(c) = self.coming.as_mut().filter(|c| c.name == name) {
                        (c.since, c.brought) = (Instant::now(), Some(how));
                        self.its_window = window;
                    }
                }
                Err(e) => {
                    // (Another may have been clicked since, and be on its way.)
                    self.coming.take_if(|c| c.name == name);
                    self.toasts.push((e, true));
                }
            }
        }
        if let Some(c) = self.coming.as_mut().filter(|_| self.its_window.as_ref().is_some_and(crate::terminal::Window::is_over)) {
            c.closed = true;
            self.its_window = None;
        }
        if let Some(c) = self.coming.take_if(|c| guests.iter().any(|g| g.works && c.is(g))) {
            self.its_window = None;
            if matches!(c.brought, Some(ais::Brought::Opened { .. })) {
                let config = self.config.clone();
                self.disk.does(move || ais::came(&config, c.name));
            }
        }
    }

    /// The graphics card was opened anew: what runs is drawn on it again.
    pub fn again(&self) {
        if let Some(s) = &self.stage {
            let n = s.now();
            n.running.iter().chain(n.friends.all().iter().filter_map(|f| f.run.as_ref())).for_each(Running::again);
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
        self.left_off.extend(b.left);
        if let Some(v) = b.ais {
            self.ais = Some(v);
        }
        if self.coming.is_some() || !b.brought.is_empty() {
            let guests = self.guests();
            self.comes(b.brought, &guests);
        }
        match b.opened {
            Some(Ok((p, about))) => {
                self.close();
                self.opening = false;
                if let Some((a, place)) = around.clone() {
                    (self.side, self.big) = (Side::Say, false);
                    (self.wear, self.picks, self.kept) = (true, Default::default(), None);
                    self.talk = self.talks.remove(&p.id).unwrap_or_default();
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
        if let Some(why) = b.unsent
            && let Some(s) = self.sending.take()
        {
            self.came = Some((s.project.id, Err(why)));
        }
        for (id, path, text) in b.unwritten {
            let here = self.stage.as_ref().is_some_and(|s| s.now().project.id == id);
            match self.open.as_mut().filter(|o| here && o.path == path) {
                // (It's in the window alone: it's written with whatever's typed next, or as the project's closed.)
                Some(o) => (o.was, o.kept) = (String::new(), true),
                // (Another file's open by now, or another project.)
                None => self.leave(id, path, text),
            }
        }
        // (It may have been asked for by the one that was open before.)
        let its = self.stage.as_ref().map(|s| s.now().project.id.clone());
        if let Some((id, path, turn, writes, r)) = b.text.filter(|t| its.as_ref() == Some(&t.0)) {
            // (Read before what's typed there was handed over to be written, and here only now: what's before them is newer. It took the place of that, and where it couldn't be
            // written, or they typed on, what they'd typed was gone.)
            let older = writes != self.writes && self.open.as_ref().is_some_and(|o| o.path == path);
            match r {
                _ if older => {}
                Ok(text) => {
                    // (What's been typed meanwhile isn't written over by what was there before, and nor is what couldn't be written.)
                    let typing = self.open.as_ref().is_some_and(|o| o.path == path && (o.typed.is_some() || o.kept));
                    if !typing {
                        self.put_by();
                        self.open = Some(match self.left.remove(&(id, path.clone())) {
                            Some(mine) if mine != text => Open { path, was: String::new(), text: mine, turn, typed: None, kept: true, hand: 0 },
                            _ => Open { path, was: text.clone(), text, turn, typed: None, kept: false, hand: 0 },
                        });
                    }
                }
                Err(e) => {
                    // (Another that's open stays.)
                    if self.open.as_ref().is_none_or(|o| o.path == path) {
                        self.put_by();
                        self.open = None;
                    } else {
                        self.asked_for = None;
                    }
                    self.toasts.push((e, true));
                }
            }
        }
        let Some(s) = self.stage.clone() else { return };
        s.step(around);
        {
            let mut n = s.now();
            n.seen = seen;
            let n = &mut *n;
            n.running.iter_mut().chain(n.friends.all_mut().iter_mut().filter_map(|f| f.run.as_mut())).for_each(|r| r.watched(seen));
        }
        // What's typed is written once the typing stops, and what an AI wrote meanwhile is read again.
        if let Some(o) = &self.open {
            match o.typed {
                Some(t) if t.elapsed() >= Duration::from_millis(500) => self.write_open(),
                Some(t) => ctx.request_repaint_after(Duration::from_millis(500) - t.elapsed()),
                // (Not with another on its way: this one, read again, was opened over the one that had just been clicked.)
                None if !o.kept && o.turn != s.now().turn && self.asked_for.as_ref().is_none_or(|a| a.0 == o.path) => {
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

/// Which project has begun as it is now: after each change, and the first time it's seen (it may have been mended since the one that's on in this very Pyr was started, or changed and
/// left at once). `was`: what was seen last; `now`: what there is (none: there's nothing of it that's the person's, and runs); `open`: one's open all the same.
fn begun(was: &mut Option<(String, u64)>, now: Option<(String, u64)>, open: bool) -> Option<String> {
    let new = now.as_ref().filter(|n| was.as_ref() != Some(n)).map(|n| n.0.clone());
    if now.is_some() || !open {
        *was = now;
    }
    new
}

impl PyrApp {
    /// A plugin that's on in this very Pyr is there as it is here, after each change that lets it start.
    fn studio_owns(&mut self) {
        let (mut now, mut rests) = (None, None);
        if let Some(s) = &self.studio.stage {
            let mut n = s.now();
            let (there, starts) = (!Stage::starting(&n), n.trying.as_ref().is_some_and(|t| t.addon.is_some()));
            now = (n.project.sort == Sort::Plugin && starts && !n.apart && there).then(|| (n.project.id.clone(), n.has_started()));
            // (Gone back to a version that doesn't start, or with an AI at it again already: the one that was on here stayed off, with its switch on, and nothing said so.)
            if there && std::mem::take(&mut n.rested) && now.is_none() {
                rests = Some(n.project.id.clone());
            }
        }
        if let Some(id) = rests.filter(|id| self.plugins.own_on(id)) {
            self.plugins.own_goes_on(&id);
        }
        let mut all = std::mem::take(&mut self.studio.left_off);
        all.extend(begun(&mut self.studio.own_at, now, self.studio.stage.is_some()).map(|id| (id, false)));
        for (id, as_it_was) in all.into_iter().filter(|(id, _)| self.plugins.own_on(id)).collect::<Vec<_>>() {
            if as_it_was { self.plugins.own_goes_on(&id) } else { self.plugins.start_own(&id) }
        }
    }

    /// The Studio's own page is before the person.
    pub(crate) fn studio_seen(&self) -> bool {
        use crate::plugins::{Page, Tab};
        self.ui.plugins_open && self.plugins.program_page.is_none() && self.plugins.page == Page::Plugins && self.plugins.tab == Tab::Studio
    }

    /// Each frame: the project that's open in the Studio goes on, whether its page is on the screen or not, and what it asked
    /// of Pyr is done.
    pub(crate) fn studio_step(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let engine = self.engine.clone();
        let st = engine.state();
        let seen = self.studio_seen() && window_up(ctx);
        let around = (seen || self.studio.stage.is_some()).then(|| (around(&st), Place { me: st.my_name.clone(), server: "Campfire".into(), channel: "general".into() }));
        self.studio.step(ctx, around, seen);
        self.studio_wears();
        self.studio_owns();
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
                // (With pretend friends it's played with them, and nobody in the call is in it.)
                let its = n.plays.as_deref().zip(n.running.as_mut()).filter(|_| !n.friends.any());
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

#[cfg(test)]
mod tests {
    use super::*;
    use pyr_engine::state::BugSend;

    fn studio(what: &str) -> (Studio, PathBuf) {
        let d = std::env::temp_dir().join(format!("pyr-studio-window-{what}-{}-{}", std::process::id(), pyr_proto::now_ms()));
        std::fs::create_dir_all(&d).unwrap();
        (Studio::new(&d), d)
    }

    fn soon(what: &str, mut f: impl FnMut() -> bool) {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < Duration::from_secs(10), "{what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The box that says how an AI's let in goes once one has begun, and only if that's what it was opened for: with one at work it's for another, and stays till it's closed.
    #[test]
    fn the_box_goes_once_an_ai_has_begun() {
        let (mut s, d) = studio("begun");
        let ai = |works: bool| Guest { id: 1, who: "Claude".into(), since: Instant::now(), listens: false, works, at_it: None, busy: false, last: Instant::now(), wrote: false, writes: false, listened: false, undone: 0 };
        s.connect_waits = true; // (As `show_connect` has it with none at work. That itself looks at the AIs on this PC.)
        assert!(!s.has_begun(&[]) && !s.has_begun(&[ai(false)]), "it's here, and hasn't been told to work");
        assert!(s.has_begun(&[ai(false), ai(true)]));
        s.connect_waits = false;
        assert!(!s.has_begun(&[ai(true)]));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// One that was clicked: what's said while it's on its way, that it's in once it works here (and only it), that its window opens small the next time, and that one that
    /// didn't come can be clicked again.
    #[test]
    fn one_that_was_clicked_comes_in() {
        use ais::Brought;
        let (mut s, d) = studio("clicked");
        std::fs::create_dir_all(pyr_engine::studio::dir(&d).join("_ai")).unwrap();
        let guest = |who: &str, works: bool| Guest { id: 1, who: who.into(), since: Instant::now(), listens: false, works, at_it: None, busy: false, last: Instant::now(), wrote: false, writes: false, listened: false, undone: 0 };
        let ago = |s: u64, brought: Brought| Coming { since: Instant::now() - Duration::from_secs(s), brought: Some(brought), ..Coming::new("Claude Code") };
        // (One of theirs that has nothing to do with this: it's been there since before that.)
        let theirs = guest("Claude Code", true);
        std::thread::sleep(Duration::from_millis(5));
        s.coming = Some(Coming::new("Claude Code"));
        assert!(s.coming.unwrap().on_its_way() && s.coming.unwrap().words(false).is_empty());
        s.comes(vec![("Claude Code", Ok((Brought::Opened { first: true }, None)))], &[]);
        assert!(s.coming.unwrap().words(false).contains("Yes, I trust this folder"));
        assert!(s.coming.unwrap().words(true).contains("comes in by itself") && !s.coming.unwrap().words(true).contains("trust"));
        assert!(!s.coming.unwrap().is(&theirs) && s.coming.unwrap().is(&guest("Claude Code", false)));
        s.comes(Vec::new(), std::slice::from_ref(&theirs));
        assert!(s.coming.is_some());
        // It says for no longer than it's likely that it comes in by itself, whether its program has found Pyr or not; and that its window's gone, if it is.
        for there in [false, true] {
            assert!(ago(30, Brought::Opened { first: false }).words(there).contains("Look at its window") && ago(50, Brought::Opened { first: true }).words(there).contains("Look at its window"));
        }
        let gone = Coming { closed: true, ..ago(3, Brought::Opened { first: false }) };
        assert!(gone.words(true).contains("closed") && !gone.on_its_way());
        assert!(!ago(3, Brought::Typed { new: true }).words(false).contains("Quit") && ago(30, Brought::Typed { new: true }).words(false).contains("choose Quit"));
        assert!(!ago(61, Brought::Opened { first: false }).on_its_way() && !ago(0, Brought::SetUp).on_its_way());
        // Another that's at work here isn't it, and neither is it while it only knows of Pyr.
        s.comes(Vec::new(), &[guest("Claude", true), guest("Claude Code", false)]);
        assert!(s.coming.is_some());
        s.comes(Vec::new(), &[guest("Claude Code", true)]);
        assert!(s.coming.is_none());
        soon("it's noted that it came", || pyr_engine::studio::dir(&d).join("_ai").join("claude-code.came").is_file());
        // One that was open already comes in by doing something here.
        s.coming = Some(Coming { brought: Some(Brought::Typed { new: false }), ..Coming::new("Claude Code") });
        s.comes(Vec::new(), std::slice::from_ref(&theirs));
        assert!(s.coming.is_some());
        s.comes(Vec::new(), &[Guest { last: Instant::now(), ..theirs }]);
        assert!(s.coming.is_none());
        // And one that couldn't be opened says why: that's no word on another.
        s.coming = Some(Coming::new("Claude Code"));
        s.comes(vec![("Codex", Err("Codex didn't take it.".into()))], &[]);
        assert!(s.coming.is_some() && s.toasts.pop().is_some());
        s.comes(vec![("Claude Code", Err("Claude Code didn't open: no".into()))], &[]);
        assert_eq!((s.coming, s.toasts.pop()), (None, Some(("Claude Code didn't open: no".to_string(), true))));
        let _ = std::fs::remove_dir_all(d);
    }

    /// What's sent in is noted with its project by the number it's given, also after a try that failed, and one that couldn't even be got ready. Sent and never noted,
    /// it stayed a draft, and its next version was refused as somebody else's.
    #[test]
    fn whats_sent_is_noted_however_many_tries_it_took() {
        let (mut s, d) = studio("sent");
        let p = pyr_engine::studio::start(&d, Sort::Skin, "Night", "Rae").unwrap();
        let (mut st, mut acts) = (AppState::default(), Vec::new());
        let sends = |s: &mut Studio, st: &AppState| {
            assert!(!s.sends());
            (s.sending, s.came) = (Some(Sending { project: p.clone(), before: None }), None);
            s.sent(st, &mut Vec::new());
            assert!(s.sends(), "it's not on its way yet, whatever was sent before it");
            s.handed_over(st.plugin_sends_done);
            s.sent(st, &mut Vec::new());
            assert!(s.sends() && s.came.is_none());
        };
        // One that can't even be got ready says why, and it's over.
        (s.sending, s.came) = (Some(Sending { project: p.clone(), before: None }), None);
        s.back.lock().unsent = Some("it isn't right".into());
        s.step(&egui::Context::default(), None, false);
        assert_eq!((s.came.take(), s.sends()), (Some((p.id.clone(), Err("it isn't right".into()))), false));
        sends(&mut s, &st);
        (st.plugin_send, st.plugin_sends_done) = (BugSend::Failed { not_collecting: false, message: "no line".into() }, 1);
        s.sent(&st, &mut acts);
        assert_eq!(s.came, Some((p.id.clone(), Err("no line".into()))));
        assert!(p.about().sent.is_empty() && acts.is_empty());
        // Again, while the first try's end is all there is to see: this one's its own.
        sends(&mut s, &st);
        (st.plugin_send, st.plugin_sends_done, st.plugin_sent) = (BugSend::Sent, 2, Some(41));
        s.sent(&st, &mut acts);
        assert_eq!((s.came.clone(), s.sent.get(&p.id)), (Some((p.id.clone(), Ok(()))), Some(&41)));
        soon("it's noted", || p.about().sent.last().is_some_and(|n| n.number == 41));
        assert_eq!(acts.len(), 1, "and how it stands is asked for");
        let _ = std::fs::remove_dir_all(d);
    }

    /// One that's on in this very Pyr is started anew for each start of the project, the first after it's opened too, and never twice for one; and for what was changed a moment before
    /// it was left, once that's on the disk.
    #[test]
    fn what_was_changed_is_what_begins() {
        let (mut was, is) = (None, |id: &str, n: u64| Some((id.to_string(), n)));
        assert_eq!(begun(&mut was, None, true), None, "it's on its way");
        assert_eq!(begun(&mut was, is("a", 1), true).as_deref(), Some("a"), "mended, perhaps, since it was last open");
        assert_eq!(begun(&mut was, is("a", 1), true), None);
        assert_eq!(begun(&mut was, None, true), None, "an AI's at it");
        assert_eq!(begun(&mut was, is("a", 1), true), None);
        assert_eq!(begun(&mut was, is("a", 3), true).as_deref(), Some("a"));
        assert_eq!(begun(&mut was, None, false), None, "closed");
        assert_eq!(begun(&mut was, is("a", 3), true).as_deref(), Some("a"));
        assert_eq!(begun(&mut was, is("b", 3), true).as_deref(), Some("b"));

        let (mut s, d) = studio("left-off");
        let p = pyr_engine::studio::start(&d, Sort::Plugin, "Night", "Rae").unwrap();
        let ctx = egui::Context::default();
        let around = Around { me: Person { id: "a".into(), name: "Rae".into(), talking: false, host: true }, call: Vec::new(), theme: Vec::new() };
        let opens = |s: &mut Studio| {
            s.stage = Some(Stage::open(&ctx, p.clone(), p.about(), around.clone(), Place::default()));
            soon("it's begun", || s.stage.as_ref().is_some_and(|s| !Stage::starting(&s.now())));
        };
        opens(&mut s);
        s.close();
        std::thread::sleep(Duration::from_millis(60));
        s.step(&ctx, None, false);
        assert!(s.left_off.is_empty(), "nothing had been changed");
        opens(&mut s);
        s.open = Some(Open { path: "main.js".into(), was: String::new(), text: "// mine".into(), turn: 0, typed: Some(Instant::now()), kept: false, hand: 0 });
        s.close();
        soon("it's to be started", || {
            s.step(&ctx, None, false);
            !s.left_off.is_empty()
        });
        assert_eq!((std::mem::take(&mut s.left_off), p.read("main.js").unwrap()), (vec![(p.id.clone(), false)], b"// mine".to_vec()));
        // Left right after a step back, with an AI writing again already: what's on here goes on as it was, and not as the half that's in the project.
        opens(&mut s);
        {
            let stage = s.stage.clone().unwrap();
            let mut n = stage.now();
            (n.rested, n.apart) = (true, true);
        }
        s.close();
        soon("it goes on", || {
            s.step(&ctx, None, false);
            !s.left_off.is_empty()
        });
        assert_eq!(s.left_off, [(p.id.clone(), true)]);
        let _ = std::fs::remove_dir_all(d);
    }

    /// What's typed in a file that can't be written isn't lost for whatever's opened next: another file, or another project. It's there as that file's opened again. And what's
    /// typed over what an AI has written meanwhile leaves a way back to that.
    #[test]
    fn whats_typed_and_cant_be_written_is_there_again() {
        let (mut s, d) = studio("left");
        let p = pyr_engine::studio::start(&d, Sort::App, "Night", "Rae").unwrap();
        let q = pyr_engine::studio::start(&d, Sort::App, "Day", "Rae").unwrap();
        // (Put in by hand, with a name no file of an app's can have: it can be read, and never written.)
        std::fs::write(p.dir.join("my game.js"), "let a = 1").unwrap();
        let ctx = egui::Context::default();
        let around = Around { me: Person { id: "a".into(), name: "Rae".into(), talking: false, host: true }, call: Vec::new(), theme: Vec::new() };
        let opens = |s: &mut Studio, p: &Project| {
            s.close();
            s.stage = Some(Stage::open(&ctx, p.clone(), p.about(), around.clone(), Place::default()));
        };
        let till = |s: &mut Studio, what: &str, f: &dyn Fn(&Studio) -> bool| {
            let is = |s: &Studio| (s.open.as_ref().map(|o| (o.path.clone(), o.turn, o.kept)), s.left.clone(), s.asked_for.clone(), s.stage.as_ref().map(|s| s.now().turn), s.toasts.clone());
            let t = Instant::now();
            loop {
                s.step(&ctx, None, false);
                if f(s) {
                    break;
                }
                assert!(t.elapsed() < Duration::from_secs(10), "{what}: {:?}", is(s));
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        let types = |s: &mut Studio, text: &str| {
            let o = s.open.as_mut().unwrap();
            (o.text, o.typed) = (text.into(), Some(Instant::now()));
        };
        let at = |s: &Studio, path: &str| s.open.as_ref().is_some_and(|o| o.path == path);
        opens(&mut s, &p);
        s.read(&ctx, "my game.js");
        till(&mut s, "it's open", &|s| at(s, "my game.js"));
        types(&mut s, "let a = 1 // all evening");
        let older = (p.id.clone(), "my game.js".to_string(), 0, s.writes, Ok("let a = 1".to_string()));
        // On to another file, as the window does it. (With this one read again just before: what was read then doesn't take the place of what's typed.)
        s.write_open();
        s.back.lock().text = Some(older);
        s.step(&ctx, None, false);
        assert!(s.open.as_ref().is_some_and(|o| o.text.ends_with("all evening")));
        s.read(&ctx, "index.html");
        till(&mut s, "the other's open, and it's said", &|s| at(s, "index.html") && !s.left.is_empty());
        assert!(s.toasts.iter().any(|t| t.1 && t.0.contains("What you typed in my game.js couldn't be written")), "{:?}", s.toasts);
        s.read(&ctx, "my game.js");
        till(&mut s, "it's there again", &|s| s.open.as_ref().is_some_and(|o| o.path == "my game.js" && o.text.ends_with("all evening") && o.kept));
        // On to another project: it's this one's, and there as it's come back to; and nothing of it is in the other.
        opens(&mut s, &q);
        s.read(&ctx, "index.html");
        till(&mut s, "the other project's", &|s| at(s, "index.html") && s.left.contains_key(&(p.id.clone(), "my game.js".into())));
        assert!(!s.open.as_ref().unwrap().kept);
        opens(&mut s, &p);
        s.read(&ctx, "my game.js");
        till(&mut s, "still there", &|s| s.open.as_ref().is_some_and(|o| o.path == "my game.js" && o.text.ends_with("all evening")));
        assert!(s.left.is_empty());
        // Typed in while an AI writes in it: what's typed goes there, and Undo has what the AI wrote.
        opens(&mut s, &q);
        s.read(&ctx, "index.html");
        till(&mut s, "it's open again", &|s| at(s, "index.html"));
        let mine = format!("{}<!-- mine -->", s.open.as_ref().unwrap().text);
        types(&mut s, &mine);
        q.write("index.html", b"<p>an AI's").unwrap();
        s.write_open();
        soon("it's written", || q.read("index.html").is_ok_and(|b| b == mine.as_bytes()));
        till(&mut s, "it's said", &|s| s.toasts.iter().any(|t| t.0.contains("changed while you typed")));
        assert!(q.back(|| ()).unwrap().went);
        assert_eq!(q.read("index.html").unwrap(), b"<p>an AI's");
        let _ = std::fs::remove_dir_all(d);
    }

    /// Typed and taken out again: what was left to be written, should Pyr close at once, is nothing any more. (It was written over what an AI had made of the file since.)
    #[test]
    fn whats_typed_and_taken_out_again_is_never_written() {
        let (mut s, d) = studio("typed");
        let p = pyr_engine::studio::start(&d, Sort::Skin, "Night", "Rae").unwrap();
        let ctx = egui::Context::default();
        let around = Around { me: Person { id: "a".into(), name: "Rae".into(), talking: false, host: true }, call: Vec::new(), theme: Vec::new() };
        s.stage = Some(Stage::open(&ctx, p.clone(), p.about(), around, Place::default()));
        let was = String::from_utf8(p.read("skin.json").unwrap()).unwrap();
        let (q, text) = (p.clone(), format!("{was} x"));
        let hand = last::keep(TYPED, move || q.write("skin.json", text.as_bytes()).unwrap());
        s.open = Some(Open { path: "skin.json".into(), text: was.clone(), was: was.clone(), turn: 1, typed: Some(Instant::now()), kept: false, hand });
        s.write_open();
        p.write("skin.json", format!("{was}\n").as_bytes()).unwrap();
        last::write_all();
        assert_eq!(String::from_utf8(p.read("skin.json").unwrap()).unwrap(), format!("{was}\n"));
        // What's still there as it's written is on the disk, and off that list only then.
        let q = p.clone();
        let hand = last::keep(TYPED, move || q.write("skin.json", b"{}").unwrap());
        let o = s.open.as_mut().unwrap();
        (o.text, o.typed, o.hand) = (format!("{was}\n\n"), Some(Instant::now()), hand);
        s.write_open();
        soon("it's written", || p.read("skin.json").is_ok_and(|b| b == format!("{was}\n\n").as_bytes()));
        // What was being typed to an AI is this project's, and there when it's come back to.
        s.talk = "make it blue".into();
        s.close();
        assert!(s.talk.is_empty() && s.talks.get(&p.id).is_some_and(|t| t == "make it blue"));
        last::write_all();
        assert_eq!(p.read("skin.json").unwrap(), format!("{was}\n\n").as_bytes());
        let _ = std::fs::remove_dir_all(d);
    }
}

/// Someone, as an app's told of them: the same each time, and nothing that says who they are anywhere else.
fn person_id(uid: &str) -> String {
    pyr_proto::release::sha256_hex(format!("an app's own {uid}").as_bytes())[..16].to_string()
}
