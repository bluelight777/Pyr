//! The project that's open in the Studio, running: what the window draws, and what an AI that's been let in works on
//! (`pyr_engine::studio::door`). The two are on threads of their own; what they share is here.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow, bail};
use eframe::egui::{self, Vec2, vec2};
use parking_lot::{Condvar, Mutex, MutexGuard};
use pyr_engine::studio::door::{self, News, Picture, Ran, Said};
use pyr_engine::studio::{About, Line, Looked, Project, Saved, Sort, Stepped, Who};
use pyr_proto::made::{Manifest, can_of};
use serde_json::{Value, json};

use super::disk::Disk;
use super::friends::{self, Friends};
use super::little::From;
use super::running::{self, Around, Asked, Running, Saves};
use crate::plugins::addon::{AddOn, AddonInfo, Code, Place, Request, Response, Widget};
use crate::webview::Mouse;

/// A file that's just changed may be the first of a few: it runs again once nothing has changed for this long.
const SETTLED: Duration = Duration::from_millis(350);
/// And with an AI at it, that writes one after another: eight files were eight beginnings, before the person's eyes.
const AN_AIS: Duration = Duration::from_millis(1200);
/// How long an AI's hand takes from one step to the next, and how long it's at each place it was to go through.
const A_MOVE: Duration = Duration::from_millis(5);
const A_CORNER: Duration = Duration::from_millis(20);
/// And with an AI that's said there's more to come: it's given this long for that, if it doesn't try it before.
const MORE: Duration = Duration::from_secs(90);
/// How long a page is given to say what it reads. (One that's busy says it later, to nobody.)
const SAYS: Duration = Duration::from_millis(500);
/// How big an app is while nobody has it on their screen.
const UNSEEN: Vec2 = vec2(960.0, 600.0);

/// Something the AI wants it to use, that the person hasn't said yes or no to yet.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub who: String,
    pub uses: Vec<String>,
    pub sites: Vec<String>,
    pub why: String,
}

/// A plugin's plugin.json with its panel where main.js makes one, and nothing else in it changed: its card in the Library shows where that is. (None: it says so already, or it
/// has none. Whoever made it was told to put that right by hand, and with a switch to say that it has a panel there was nowhere to say where.)
fn panel_as_made(text: &str, m: &Manifest, panels: &[String]) -> Option<String> {
    let says = if m.panel.is_empty() { "side" } else { m.panel.as_str() };
    let has = panels.first().filter(|_| m.uses("panel") && !panels.iter().any(|p| p == says))?;
    let want = Manifest { panel: has.clone(), ..m.clone() };
    let is = |t: &String| serde_json::from_str::<Manifest>(t).is_ok_and(|m| m == want);
    let put = || -> Option<String> {
        // (It's among what it uses too, by the same name.)
        let key = text.match_indices("\"panel\"").map(|(i, k)| i + k.len()).find(|i| text[*i..].trim_start().starts_with(':'));
        Some(match key {
            Some(i) => {
                let from = i + text[i..].find('"')?;
                let to = from + 1 + text[from + 1..].find('"')?;
                format!("{}\"{has}\"{}", &text[..from], &text[to + 1..])
            }
            None => {
                let end = text.rfind('}')?;
                format!("{},\n  \"panel\": \"{has}\"\n{}", text[..end].trim_end(), &text[end..])
            }
        })
    };
    put().filter(is).or_else(|| serde_json::to_string_pretty(&want).ok().map(|t| t + "\n"))
}

/// A plugin that's running in the Studio, and what it's said there.
pub struct Trying {
    pub addon: Option<Arc<AddOn>>,
    pub info: AddonInfo,
    pub errors: Vec<String>,
    pub log: Vec<String>,
    /// It's an AI's to try: nothing it saves is kept.
    pub apart: bool,
    /// Which start of it this is; and what it asked for as it started, till the window's seen to that.
    pub start: u64,
    pub first: Option<Response>,
    /// What's gone wrong and what it's written that an AI hasn't been told yet.
    pub fresh: (Vec<String>, Vec<String>),
}

/// A picture of what the window has in the project's place (`desk`): somebody wants one, or there it is (how big, and its pixels).
#[derive(Default)]
pub enum Photo {
    #[default]
    None,
    Wanted,
    Taken([u32; 2], Vec<u8>),
}

pub struct Now {
    pub project: Project,
    pub about: About,
    pub looked: Looked,
    pub manifest: Manifest,
    /// Its icon, by what's in it.
    pub icon: Option<(String, Arc<Vec<u8>>)>,
    pub files: Vec<(String, u64)>,
    pub running: Option<Running>,
    /// Who else has it open, that isn't anybody.
    pub friends: Friends,
    /// What it goes by between those who play it together: another name each time something in it has changed, so only the
    /// same ones speak to each other.
    pub plays: Option<String>,
    pub trying: Option<Trying>,
    /// What an AI has had it do, and what it answered: the window shows that too. (It said it had pressed a button, and nothing had opened.)
    pub tries: Vec<(From, Response)>,
    pub photo: Photo,
    /// It's before the person now: the Studio's page is up, and Pyr's window is.
    pub seen: bool,
    /// A skin's files, as they're to be worn while it's made (none: it isn't right yet), and what its skin.json says (none: it can't be read).
    pub skin: Option<Arc<Vec<(String, Vec<u8>)>>>,
    pub skin_is: Option<pyr_proto::skin::Manifest>,
    /// What an app asked of the window, for the window to do.
    pub asked: Vec<Asked>,
    pub ask: Option<Ask>,
    /// Since when they've had it before them.
    pub ask_shown: Option<Instant>,
    /// What they said, and to what, and when.
    answer: Option<(Ask, bool, Instant)>,
    /// A file changed, and it hasn't run since; and for how long nothing's to have changed before it does.
    changed: Option<Instant>,
    settles: Duration,
    /// An AI's at it: what it writes and tries runs apart from what the person has, and nothing it saves is kept. (`with`: it begins with a copy of what they have saved.)
    pub apart: bool,
    with: bool,
    /// When an AI last asked for anything of it.
    asked_at: Option<Instant>,
    /// It's on its way a step back or on; and what's on of it in this very Pyr has rested for that, and goes on once this has begun.
    going: bool,
    pub rested: bool,
    /// Which start this is, and which it last came to: while they differ, it's on its way.
    starts: u64,
    started: u64,
    /// When it was last noted that the person's doing something in it, and in which start of it.
    used: Option<(u64, Instant)>,
    /// There's a way back from what an AI last did; and one on again, once that's been gone.
    pub can_go_back: bool,
    pub can_go_on: bool,
    /// A step has left what's saved as it is, and what was saved back then is something else, and there yet: put aside, as this ([`Project::then`]).
    pub then: Option<i64>,
    /// As it was before what an AI's at now has been kept (that's what goes back with what they had saved); whether the person's changed something by hand since, which is to have a way
    /// back of its own; and when an AI last changed something.
    kept: bool,
    by_hand: bool,
    did: Option<Instant>,
    /// It's at something that it heard here, and will say when it's done with that.
    heard: bool,
    /// How often the person has gone back a step, or on.
    undone: u64,
    /// All of Pyr is to wear it, if it's a skin (its switch).
    pub wears: bool,
    around: Around,
    place: Place,
    /// How big the window has it; and how big that is.
    size: Vec2,
    window: Vec2,
    /// Which start of a skin all of Pyr has on (none: it isn't worn just now).
    pub worn: Option<u64>,
    /// Counted up with everything the window should look at anew (the code it shows, say).
    pub turn: u64,
}

impl Now {
    /// Which start of it is the one that's there.
    pub fn has_started(&self) -> u64 {
        self.started
    }

    /// Whose page of it that is: a pretend friend's, by their name, or ("") the person's own.
    pub fn page(&mut self, whose: &str) -> Option<&mut Running> {
        if whose.is_empty() { self.running.as_mut() } else { self.friends.page(whose) }
    }

    /// Every page of it there is, and whose that is.
    fn pages(&mut self) -> Vec<(String, &mut Running)> {
        let theirs = self.friends.all_mut().iter_mut().filter_map(|f| Some((f.name.clone(), f.run.as_mut()?)));
        self.running.as_mut().map(|r| (String::new(), r)).into_iter().chain(theirs).collect()
    }

    /// Each page of it that there's to be is there, and has had time to say what's wrong with it.
    fn all_settled(&self) -> bool {
        let together = self.manifest.uses("together");
        let has = |f: &friends::Friend| if together { f.run.as_ref().is_some_and(Running::settled) && !self.friends.is_away(&f.name) } else { true };
        self.running.as_ref().is_none_or(Running::settled) && !self.friends.is_away("") && self.friends.all().iter().all(has)
    }

    /// Whose an AI means: a pretend friend's, by their name, or ("") the person's own.
    fn whose(&self, who: Option<&str>) -> Result<String> {
        let who = who.unwrap_or_default().trim();
        let is = |w: &str| w.trim().eq_ignore_ascii_case(who);
        if let Some(f) = self.friends.all().iter().find(|f| is(&f.name)) {
            if f.run.is_none() {
                bail!("{} is only in the call: they have it open too once it uses `together`.", f.name);
            }
            return Ok(f.name.clone());
        }
        if ["", "me", "you", "the person", self.around.me.name.as_str()].into_iter().any(is) {
            return Ok(String::new());
        }
        let here: Vec<&str> = self.friends.all().iter().map(|f| f.name.as_str()).collect();
        bail!(if here.is_empty() { "There are no pretend friends here: studio_friends has some join.".to_string() } else { format!("There's no {who:?} here: it's {}, or nobody for the person's own.", here.join(", ")) })
    }

    /// What's gone wrong in it, in the person's own or in a pretend friend's.
    pub fn wrongs(&self) -> Vec<String> {
        let theirs = self.friends.all().iter().flat_map(|f| f.run.iter().flat_map(|r| r.errors.iter()).map(|e| as_theirs(&f.name, e)));
        self.running.iter().flat_map(|r| r.errors.iter().cloned()).chain(theirs).collect()
    }

    /// Nothing that runs of it saves anything from now on: what's on the disk is to be what it begins with next. What it had yet to put there is for whoever asked to put there, with
    /// none of this held: the window waits for it.
    #[must_use]
    fn hold(&mut self) -> Option<running::Left> {
        let left = self.running.as_mut().and_then(Running::hold);
        // (Asked for its panel as the files came back, one that had been undone saved over what had come back with them.)
        if let Some(a) = self.trying.as_mut().and_then(|t| t.addon.take()) {
            a.hold();
        }
        left
    }

    /// How it's gone since it was started.
    pub fn went(&self) -> Went {
        match (&self.running, &self.trying) {
            (Some(r), _) if r.over.is_some() => Went::Not,
            (Some(r), _) if !r.errors.is_empty() => Went::Wrong,
            (_, Some(t)) if !t.errors.is_empty() => if t.addon.is_none() { Went::Not } else { Went::Wrong },
            _ => Went::Well,
        }
    }
}

/// What was said in a pretend friend's page, for whoever's making it.
fn as_theirs(name: &str, what: &str) -> String {
    if name.is_empty() { what.to_string() } else { format!("As {name}: {what}") }
}

/// Whether it's all right as it is; and of a skin, whether its words can be read over its picture too.
fn looked_over(p: &Project) -> Looked {
    let mut l = p.look();
    if p.sort == Sort::Skin
        && let Ok(files) = p.all()
    {
        l.notes.extend(super::skins::over_its_picture(&files));
    }
    l
}

/// A change to what says what a project is.
fn in_manifest(what: impl FnOnce(&mut Manifest) + Send + 'static) -> impl FnOnce(&Project) -> Result<()> + Send + 'static {
    move |p| {
        let its = p.sort.manifest();
        let mut m: Manifest = serde_json::from_slice(&p.read(its)?).map_err(|e| anyhow!("{its} can't be read: {e}"))?;
        what(&mut m);
        p.write(its, (serde_json::to_string_pretty(&m)? + "\n").as_bytes())
    }
}

/// How it's gone since it was started: well, as far as anybody knows; with something wrong in it; or it doesn't run at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Went {
    Well,
    Wrong,
    Not,
}

pub struct Stage {
    ctx: egui::Context,
    /// Where an app's saves are, while it's being made: its own, never those of the one from the Library.
    saves: PathBuf,
    now: Mutex<Now>,
    disk: Disk,
    /// What the person has said and nobody's taken yet.
    words: Mutex<VecDeque<String>>,
    said: Condvar,
    answered: Condvar,
    pub door: Mutex<Option<door::Door>>,
}

/// What listening for a moment came to.
#[derive(Debug, PartialEq)]
enum Heard {
    Words(String),
    Nothing,
    /// Whoever listened isn't there any more.
    Gone,
}

/// What's been said next, if that's before `till`. (`here`: whether whoever listens still is. It's asked with nothing held: the window looks at the words too, in
/// the middle of a frame.)
fn hear(words: &Mutex<VecDeque<String>>, said: &Condvar, till: Instant, here: &dyn Fn() -> bool) -> Heard {
    let any = {
        let mut w = words.lock();
        if w.is_empty() {
            said.wait_until(&mut w, till);
        }
        !w.is_empty()
    };
    // (An AI that's gone meanwhile leaves them to whoever comes next.)
    if !here() {
        return Heard::Gone;
    }
    // (One that comes just as the wait ends is heard the next time: it's not to be taken, and then left out.)
    if !any {
        return Heard::Nothing;
    }
    words.lock().pop_front().map_or(Heard::Nothing, Heard::Words)
}

/// What an AI does so long after what it did last is something else: as it is by then can be come back to.
const ANOTHER: Duration = Duration::from_secs(300);
/// An AI that's asked for nothing this long is done with it, or stopped: it's the person's again. (It may think for minutes over a long file.)
const APART: Duration = door::DONE;
/// Both, for one that's at what it heard here: it says when it's done with that, so till then it's thinking. (Five minutes over a picture, and the half of its work was theirs, and what
/// Undo went back to.)
const HEARD: Duration = door::THINKS;
/// How often it's noted that the person's doing something in it.
pub const USE: Duration = Duration::from_secs(60);
/// Why something isn't begun on what it had saved, where that can't be put by first: it might write over the only copy there is.
const UNKEPT: &str = "couldn't be kept as it was, to come back to";
/// How long an AI waits for the way back from what it's about to do.
const KEEPS: Duration = Duration::from_secs(if cfg!(test) { 3 } else { 40 });

impl Stage {
    /// (`about`: what's known of it, read before by whoever may wait for the disk.)
    pub fn open(ctx: &egui::Context, project: Project, about: About, around: Around, place: Place) -> Arc<Stage> {
        let saves = project.dir.with_extension("saves.json");
        let unheard = about.unheard.iter().cloned().collect();
        let s = Arc::new(Stage {
            ctx: ctx.clone(),
            saves,
            disk: Disk::new(),
            now: Mutex::new(Now {
                looked: Looked { name: project.name.clone(), version: project.version.clone(), summary: project.summary.clone(), ..Default::default() },
                manifest: Manifest::default(),
                icon: None,
                files: Vec::new(),
                project,
                about,
                running: None,
                friends: Friends::default(),
                plays: None,
                trying: None,
                tries: Vec::new(),
                photo: Photo::None,
                seen: true,
                skin: None,
                skin_is: None,
                asked: Vec::new(),
                ask: None,
                ask_shown: None,
                answer: None,
                changed: None,
                settles: SETTLED,
                apart: false,
                with: false,
                asked_at: None,
                going: false,
                rested: false,
                starts: 0,
                started: 0,
                used: None,
                can_go_back: false,
                can_go_on: false,
                then: None,
                kept: false,
                by_hand: false,
                did: None,
                heard: false,
                undone: 0,
                wears: true,
                around,
                place,
                size: UNSEEN,
                window: vec2(1280.0, 800.0),
                worn: None,
                turn: 1,
            }),
            words: Mutex::new(unheard),
            said: Condvar::new(),
            answered: Condvar::new(),
            door: Mutex::new(None),
        });
        s.start();
        s
    }

    /// Whether it's on its way: its files are being read, or its script begun.
    pub fn starting(n: &Now) -> bool {
        n.started != n.starts || n.changed.is_some() || n.going
    }

    pub fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock()
    }

    /// Lets an AI in from now on. (It's told where by a file: on the thread for the disk.)
    pub fn let_in(self: &Arc<Self>, config: &std::path::Path) {
        let (me, config) = (Arc::downgrade(self), config.to_path_buf());
        self.disk.does(move || {
            // (It holds on to the project only as long as the Studio does.)
            let Some(s) = me.upgrade().filter(|s| s.door.lock().is_none()) else { return };
            let ctx = s.ctx.clone();
            match door::Door::open(&config, Arc::new(Through(me)), move || ctx.request_repaint()) {
                Ok(d) => *s.door.lock() = Some(d),
                Err(e) => s.now.lock().asked.push(Asked::Pyrs(format!("No AI can be let in: {e:#}"))),
            }
        });
    }

    /// Shows any AI that's in out, and lets no more in.
    pub fn shut(&self) {
        let door = self.door.lock().take();
        self.disk.does(move || drop(door));
    }

    /// The person's at it, and not an AI: from here on what's saved in it is more and more their own (`Project::used`).
    pub fn is_used(&self) {
        self.notes_use(&mut self.now.lock());
    }

    /// (Once a minute.)
    fn notes_use(&self, n: &mut Now) {
        if n.apart || n.used.is_some_and(|(start, t)| start == n.started && t.elapsed() < USE) {
            return;
        }
        n.used = Some((n.started, Instant::now()));
        let p = n.project.clone();
        self.disk.does(move || p.used(Saved::Run));
    }

    /// It's the person's again, if it was apart for an AI: from the start, with what they have saved.
    fn theirs(self: &Arc<Self>) {
        let (wrote, apart, p) = {
            let mut n = self.now.lock();
            let wrote = n.did.take().is_some();
            // (With nothing done and nothing tried there's nothing to hand over: what's kept is for whoever's about to write its first, and it may be thinking over what it heard here
            // still. An outside reader, Dec 26.)
            if !wrote && !n.apart {
                return;
            }
            // (Whatever it does after this has a way back of its own. Told more in a window of its own, it was undone together with what they'd been happy with.)
            (n.kept, n.by_hand, n.heard, n.with) = (false, false, false, false);
            n.friends.ais_leave();
            (wrote, std::mem::take(&mut n.apart), n.project.clone())
        };
        if wrote {
            let me = Arc::downgrade(self);
            self.disk.does(move || {
                p.is_done();
                let (can_go_back, can_go_on) = (!p.ways_back().is_empty(), p.can_go_on());
                if let Some(s) = me.upgrade() {
                    let mut n = s.now.lock();
                    if !n.going {
                        (n.can_go_back, n.can_go_on) = (can_go_back, can_go_on);
                    }
                }
            });
        }
        if apart {
            self.start();
        }
    }

    /// Apart from what the person has, for an AI. True: it wasn't yet, and it's been started for that; or it's only just begun again, with what was written a moment ago.
    fn put_apart(self: &Arc<Self>) -> bool {
        let (is, waits) = {
            let mut n = self.now.lock();
            if n.project.sort == Sort::Skin {
                return false;
            }
            let is = std::mem::replace(&mut n.apart, true);
            // (Something's just been written, and till that's begun it's the person's own that runs: what was pressed then was pressed in that, and saved.)
            (is, Stage::starting(&n) || n.running.as_ref().is_some_and(Running::keeps))
        };
        if !is {
            self.start();
        }
        if !is || waits {
            self.until(Duration::from_secs(14), |n| (!Stage::starting(n) && n.running.as_ref().is_none_or(Running::settled)).then_some(()));
        }
        !is || waits
    }

    /// Runs it from the start, as its files are now: they're read and looked over, and a script begun, on the thread for
    /// that, and the window has it once it's there.
    fn start(self: &Arc<Self>) {
        let (project, turn, was) = {
            let mut n = self.now.lock();
            n.changed = None;
            n.starts += 1;
            // (What the one before has yet to save is there first.)
            if let Some(r) = &mut n.running {
                r.flush();
            }
            (n.project.clone(), n.starts, (n.apart, n.with))
        };
        let me = Arc::downgrade(self);
        self.disk.does(move || {
            let Some(s) = me.upgrade().filter(|s| s.now.lock().starts == turn) else { return };
            let mut project = project;
            project.again();
            let mut files = project.most_of_it();
            // (Apart if it was as this was asked for, too: with an AI done in the moment between, what it had written ran on what they had saved. The next start's on its way then.)
            let apart_now = |n: &Now| if n.apart { (true, n.with) } else { was };
            let (apart, with) = apart_now(&s.now.lock());
            // (What's saved goes with the ways back from this before it begins on that: `Project::begins_on`. Where it can't, this doesn't begin on it.)
            let unkept = if apart { None } else { project.begins_on(Saved::Run, &files, &running::digest(&files)).err() };
            if let Some(e) = &unkept {
                tracing::warn!("what {} had saved couldn't be kept, so it isn't begun on that: {e:#}", project.id);
            }
            let (can_go_back, can_go_on) = (!project.ways_back().is_empty(), project.can_go_on());
            // (Also the first time it's opened here: it's known on the disk.)
            let then = project.then();
            let trying = (project.sort == Sort::Plugin).then(|| {
                let source = files.iter().find(|(p, _)| p == "main.js").map(|(_, b)| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
                let ctx = s.ctx.clone();
                let m: Manifest = files.iter().find(|(p, _)| p == project.sort.manifest()).and_then(|(_, b)| serde_json::from_slice(b).ok()).unwrap_or_default();
                let code = Code::Script { name: project.name.clone(), file: "main.js".into(), source, uses: m.uses.clone() };
                // (Tried apart, it keeps nothing: what an app does. What it begins with is a copy then.)
                let copy = s.saves.with_extension("try");
                let _ = std::fs::remove_file(&copy);
                let copied = apart && with && std::fs::copy(&s.saves, &copy).is_ok();
                let saves = if !apart { Some(s.saves.clone()).filter(|_| unkept.is_none()) } else { copied.then_some(copy) };
                let mut t = match AddOn::run(&project.id, code, saves, Arc::new(move || ctx.request_repaint())) {
                    Ok(a) => {
                        let first = a.first().unwrap_or_default();
                        let log = first.log.iter().map(|l| l.text.clone()).collect();
                        let its = files.iter_mut().find(|(p, _)| p == project.sort.manifest());
                        if let Some((path, bytes)) = its
                            && let Some(t) = std::str::from_utf8(bytes).ok().and_then(|t| panel_as_made(t, &m, &a.info.panels))
                            // (An AI may have written it while the script began: what it put there was gone again, and it had been told it was written.)
                            && project.read(path).is_ok_and(|now| now == *bytes)
                            && project.write(path, t.as_bytes()).is_ok()
                        {
                            *bytes = t.into_bytes();
                        }
                        Trying { errors: Vec::new(), info: a.info.clone(), addon: Some(Arc::new(a)), log, apart, start: turn, first: Some(first), fresh: Default::default() }
                    }
                    Err(e) => Trying { addon: None, info: AddonInfo::default(), errors: vec![e], log: Vec::new(), apart, start: turn, first: None, fresh: Default::default() },
                };
                if let Some(e) = &unkept {
                    t.errors.push(format!("What it had saved {UNKEPT}, so it runs without that, and what it saves now isn't kept: {e:#}"));
                }
                t.fresh = (t.errors.clone(), t.log.clone());
                t
            });
            let (looked, its) = (looked_over(&project), project.files().unwrap_or_default());
            let saves = if unkept.is_none() { Saves::read(&s.saves) } else { Saves::left(UNKEPT) };
            let manifest: Manifest = files.iter().find(|(p, _)| p == project.sort.manifest()).and_then(|(_, b)| serde_json::from_slice(b).ok()).unwrap_or_default();
            let plays = (project.sort == Sort::App).then(|| running::goes_by(&manifest.name, &files));
            // (A picture that's there before skin.json names it is no reason not to wear the rest: an AI writes one after the other, and it was "not right" in between.)
            let unused: Vec<&str> = looked.problems.iter().filter_map(|p| super::skins::unused(p)).collect();
            let skin = (project.sort == Sort::Skin && looked.problems.len() == unused.len()).then(|| Arc::new(files.iter().filter(|(p, _)| !unused.contains(&p.as_str())).cloned().collect::<Vec<_>>()));
            let skin_is = (project.sort == Sort::Skin).then(|| files.iter().find(|(p, _)| p == project.sort.manifest()).and_then(|(_, b)| serde_json::from_slice(b).ok())).flatten();
            let mut n = s.now.lock();
            (n.skin, n.skin_is, n.tries) = (skin, skin_is, Vec::new());
            n.manifest = manifest.clone();
            n.icon = files.iter().find(|(p, _)| !p.is_empty() && *p == manifest.icon).map(|(_, b)| (pyr_proto::release::sha256_hex(b)[..16].to_string(), Arc::new(b.clone())));
            if project.sort == Sort::App {
                // (An AI may be at it by now, or have been till a moment ago.)
                let (apart, with) = if apart { (apart, with) } else { apart_now(&n) };
                let n = &mut *n;
                match &mut n.running {
                    Some(r) if r.keeps() && !apart && unkept.is_none() => r.anew(&s.ctx, &files, manifest, None),
                    // (Tried apart, it begins with nothing each time: not with what it saved as it was tried before.)
                    Some(r) if !r.keeps() && apart => r.anew(&s.ctx, &files, manifest, Some(if with { saves.had } else { json!({}) })),
                    its => {
                        // (What the person's own has yet to save is saved, and it's there once it's theirs again.)
                        if let Some(r) = its.take() {
                            r.close();
                        }
                        let saves = if !apart { saves } else { Saves::nowhere(if with { saves.had } else { json!({}) }) };
                        *its = Some(Running::start(&s.ctx, &files, manifest, n.friends.around("", &n.around), saves, s.disk.clone(), n.friends.each(n.size, n.manifest.uses("together"))));
                    }
                }
                n.friends.begin(&s.ctx, &files, &n.manifest, &n.around, &s.disk, n.size, false);
            }
            // (Not while a step's on its way: that was read before it.)
            let still = !n.going;
            if still {
                n.then = then;
            }
            (n.project, n.looked, n.files, n.trying, n.can_go_back, n.can_go_on, n.plays) = (project, looked, its, trying, can_go_back && still, can_go_on && still, plays);
            n.started = turn;
            n.turn += 1;
            drop(n);
            s.ctx.request_repaint();
        });
    }

    /// Each frame (and whenever an AI waits for something of it): what it's said is taken in, and it runs again once what
    /// changed has settled.
    pub fn step(self: &Arc<Self>, around: Option<(Around, Place)>) {
        let mut now = self.now.lock();
        let n = &mut *now;
        if let Some((a, p)) = around {
            (n.around, n.place) = (a, p);
        }
        // (With a pretend friend there it's between them alone: nothing of it goes to anybody's.)
        let asked = if n.friends.any() {
            n.friends.step(&self.ctx, n.running.as_mut(), &n.around)
        } else if let Some(r) = &mut n.running {
            r.around(n.around.clone());
            r.step()
        } else {
            Vec::new()
        };
        n.asked.extend(asked);
        if n.running.as_mut().is_some_and(|r| r.keeps() && r.been_used()) {
            self.notes_use(n);
        }
        // (An AI that was told what to do in a window of its own never listens here, and one that was stopped in the middle can't: it's still on the line. It was theirs no more,
        // with what they had in it gone at its next start.)
        if n.apart && n.asked_at.is_some_and(|t| t.elapsed() > if n.heard { HEARD } else { APART }) {
            drop(now);
            return self.theirs();
        }
        match n.changed {
            Some(t) if t.elapsed() >= n.settles => {
                drop(now);
                self.start();
            }
            Some(t) => self.ctx.request_repaint_after(n.settles - t.elapsed().min(n.settles)),
            None => {}
        }
    }

    pub fn its_disk(&self) -> Disk {
        self.disk.clone()
    }

    /// Something for the thread its files are written on, after whatever's to be written already.
    pub fn on_disk(&self, what: impl FnOnce() + Send + 'static) {
        let ctx = self.ctx.clone();
        self.disk.does(move || {
            what();
            ctx.request_repaint();
        });
    }

    /// Does something with its files on the thread for the disk, and runs it again. What went wrong is said in the window (and then there's nothing to run again:
    /// what's in the editor isn't read over by what's still on the disk).
    pub fn change(self: &Arc<Self>, what: impl FnOnce(&Project) -> Result<()> + Send + 'static) {
        self.changes(true, what);
    }

    /// (`by_hand`: it's the person's own doing, and not what they said yes to for an AI.)
    fn changes(self: &Arc<Self>, by_hand: bool, what: impl FnOnce(&Project) -> Result<()> + Send + 'static) {
        let (p, me) = (self.now.lock().project.clone(), self.clone());
        self.disk.does(move || match what(&p) {
            Ok(()) => me.touched(by_hand),
            Err(e) => {
                me.now.lock().asked.push(Asked::Pyrs(format!("{e:#}")));
                me.ctx.request_repaint();
            }
        });
    }

    /// Takes a file out of it. (As it was is kept first: Undo has it back. What there's no keeping, a film say, goes all the same.)
    pub fn take_out(self: &Arc<Self>, path: String) {
        let me = self.clone();
        self.change(move |p| {
            let kept = p.keep();
            p.remove(&path)?;
            let undo = match kept {
                Ok(_) => " Undo, under Say it, has it back.",
                Err(e) => {
                    tracing::info!("the Studio couldn't keep a way back: {e:#}");
                    ""
                }
            };
            me.now.lock().asked.push(Asked::Done(format!("{path} is out.{undo}")));
            Ok(())
        });
    }

    /// Puts a file in it, in place of the one of its name (that's kept first). `own`: what it's called on the PC; `its`: what it can be called here. Where that's
    /// another name, the same file again goes where it went before, and a different one that comes to the same name gets one of its own.
    pub fn put_in(self: &Arc<Self>, own: &str, its: String, bytes: impl FnOnce() -> Result<Vec<u8>> + Send + 'static) {
        let (me, own) = (self.clone(), own.to_string());
        self.change(move |p| {
            let bytes = bytes()?;
            let name = if own == its {
                its
            } else {
                let before = me.now.lock().about.names.get(&own).cloned();
                let name = before.unwrap_or_else(|| free_name(&its, |n| p.read(n).is_ok()));
                let mut n = me.now.lock();
                if n.about.names.insert(own, name.clone()).is_none() {
                    me.keep_about(&n);
                }
                name
            };
            if p.read(&name).is_ok_and(|was| was != bytes) {
                p.keep()?;
            }
            p.write(&name, &bytes)
        });
    }

    /// How big it's drawn, for when it's started.
    pub fn sized(&self, size: Vec2) {
        self.now.lock().size = size;
    }

    pub fn window_is(&self, size: Vec2) {
        self.now.lock().window = size;
    }

    /// Something changed in it: it runs again in a moment. (`by_hand`: by the person's.)
    fn touched(&self, by_hand: bool) {
        let mut n = self.now.lock();
        (n.changed, n.settles) = (Some(Instant::now()), SETTLED);
        // (What an AI does after that has a way back of its own: with none, what they'd done by hand went with what it did. What it's done till now is as it was: a switch flipped
        // while it was at it, and what they had saved went with no way back at all. An outside reader, Dec 26.)
        n.by_hand |= by_hand;
        n.turn += 1;
        self.ctx.request_repaint_after(SETTLED);
    }

    /// So many pretend friends have it open too from now on. (`ais`: an AI has them join, and they go when it's done.)
    pub fn friends(self: &Arc<Self>, many: usize, ais: bool) {
        let mut n = self.now.lock();
        let n = &mut *n;
        let there = n.friends.all().len();
        // (An AI sends away those it had join, and none of the person's own.)
        let go: Vec<String> = n.friends.all().iter().rev().filter(|f| !ais || f.is_ais()).take(there.saturating_sub(many)).map(|f| f.name.clone()).collect();
        go.iter().for_each(|name| n.friends.leaves(name));
        let me = n.around.me.name.clone();
        let came = (there..many).filter_map(|_| n.friends.joins(&me, ais)).count();
        self.friends_are(n);
        if came > 0 {
            self.friends_begin();
        }
    }

    /// One of them goes.
    pub fn friend_leaves(&self, name: &str) {
        let mut n = self.now.lock();
        n.friends.leaves(name);
        self.friends_are(&mut n);
    }

    /// The person's own knows of them from the next step on; and with none left, that there's nobody but who's really there.
    fn friends_are(&self, n: &mut Now) {
        let any = n.friends.any();
        if let Some(r) = &mut n.running {
            r.at_least(if any { friends::LEAST } else { Vec2::ZERO });
            if !any {
                r.with(vec![running::Person { host: true, ..n.around.me.clone() }]);
            }
        }
        self.ctx.request_repaint();
    }

    /// Those who've just joined have their page: its files are read on the thread for that. (The others' go on as they are.)
    fn friends_begin(self: &Arc<Self>) {
        let me = Arc::downgrade(self);
        self.disk.does(move || {
            let Some(s) = me.upgrade() else { return };
            // (With a start on its way, they begin with that.)
            let p = Some(s.now.lock()).filter(|n| !Stage::starting(n)).map(|n| n.project.clone());
            let Some(files) = p.map(|p| p.most_of_it()) else { return };
            let mut now = s.now.lock();
            let n = &mut *now;
            if Stage::starting(n) {
                return;
            }
            // (Changed since, and nobody's said so: they'd have another version of it, and those don't play together.)
            if n.plays.as_deref() != Some(&running::goes_by(&n.manifest.name, &files)) {
                drop(now);
                return s.start();
            }
            n.friends.begin(&s.ctx, &files, &n.manifest, &n.around, &s.disk, n.size, true);
            s.ctx.request_repaint();
        });
    }

    pub fn run_again(self: &Arc<Self>) {
        if self.now.lock().apart { self.theirs() } else { self.start() }
        self.ctx.request_repaint();
    }

    fn line(&self, n: &mut Now, who: Who, text: String) {
        // (The same thing done again and again is one line, and says how often.)
        if let Some(last) = n.about.talk.last_mut().filter(|l| who == Who::Did && l.who == Who::Did) {
            let (what, times) = last.text.rsplit_once(" ×").and_then(|(w, t)| Some((w.to_string(), t.parse::<u32>().ok()?))).unwrap_or((last.text.clone(), 1));
            if what == text {
                last.text = format!("{text} ×{}", times + 1);
                last.at = pyr_proto::now_ms();
                self.keep_about(n);
                return;
            }
        }
        n.about.talk.push(Line { at: pyr_proto::now_ms(), who, text });
        self.keep_about(n);
        self.ctx.request_repaint();
    }

    pub fn keep_about(&self, n: &Now) {
        let (p, a) = (n.project.clone(), n.about.clone());
        self.disk.does(move || {
            if let Err(e) = p.keep_about(&a) {
                tracing::warn!("the Studio couldn't keep what was said: {e:#}");
            }
        });
    }

    /// The person says something to the AI.
    pub fn tell(&self, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        {
            let mut n = self.now.lock();
            // (Till one has heard it: the project may be left before there is one.)
            n.about.unheard.push(text.to_string());
            self.line(&mut n, Who::Me, text.to_string());
        }
        self.words.lock().push_back(text.to_string());
        self.said.notify_all();
    }

    /// Whether what they said is still waiting for an AI to hear it.
    pub fn waits(&self) -> bool {
        !self.words.lock().is_empty()
    }

    /// The person's answer to what it asked to use.
    pub fn may(self: &Arc<Self>, yes: bool) {
        let Some(ask) = self.now.lock().ask.take() else { return };
        if yes {
            let ask = ask.clone();
            self.changes(false, in_manifest(move |m| {
                ask.uses.iter().for_each(|u| m.set_uses(u, true));
                // (A site is no use without the internet: that's what was said yes to.)
                if !ask.sites.is_empty() {
                    m.set_uses("internet", true);
                }
                for s in ask.sites {
                    if !m.sites.contains(&s) {
                        m.sites.push(s);
                    }
                }
            }));
        }
        let mut n = self.now.lock();
        let what: Vec<&str> = ask.uses.iter().map(|u| can_of(u).map_or(u.as_str(), |c| c.label)).collect();
        let what = if what.is_empty() { ask.sites.join(", ") } else { what.join(", ") };
        self.line(&mut n, Who::Me, format!("{}: {what}", if yes { "Yes" } else { "No" }));
        n.answer = Some((ask, yes, Instant::now()));
        self.answered.notify_all();
    }

    /// Changes what says what it is.
    pub fn change_manifest(self: &Arc<Self>, what: impl FnOnce(&mut Manifest) + Send + 'static) {
        self.change(in_manifest(what));
    }

    /// Goes back to how it was before the last thing an AI was asked for. (With what was saved then, if what's undone has only just begun on that: `Project::back`.)
    /// (False: one's on its way, or there's none.)
    pub fn back(self: &Arc<Self>) -> bool {
        self.goes("Went back a step", true, |n| n.can_go_back, |p, hold| p.back(hold))
    }

    /// As it was before that, again.
    pub fn on(self: &Arc<Self>) -> bool {
        self.goes("Put it back", true, |n| n.can_go_on, |p, hold| p.on(hold))
    }

    /// What was saved back then comes back too, once a step has left that as it is: only they know which of the two they want.
    pub fn saved_then(self: &Arc<Self>) -> bool {
        let Some(at) = self.now.lock().then else { return false };
        self.goes("Brought back what was saved then", false, |n| n.then.is_some(), move |p, hold| p.saved_then(at, hold).map(|()| Stepped { went: true, saves: true }))
    }

    /// (`step`: its files are others after it.)
    fn goes(self: &Arc<Self>, said: &'static str, step: bool, can: impl FnOnce(&Now) -> bool, what: impl FnOnce(&Project, &dyn Fn()) -> Result<Stepped> + Send + 'static) -> bool {
        {
            let mut n = self.now.lock();
            // (Pressed twice it went two steps, before the first had even been seen.)
            if n.going || !can(&n) {
                return false;
            }
            (n.can_go_back, n.can_go_on, n.going, n.rested, n.then) = (false, false, true, true, None);
            // (What an AI writes after this has a way back of its own.)
            (n.apart, n.kept, n.by_hand, n.did) = (false, false, false, None);
            // (The friends it had join were there for what's undone now.)
            n.friends.ais_leave();
            self.friends_are(&mut n);
        }
        let me = self.clone();
        self.change(move |p| {
            let r = what(p, &|| {
                let left = me.now.lock().hold();
                if let Some(left) = left {
                    left.put();
                }
            });
            // (Else it's as it was. If that's an AI's, half done, it's theirs now.)
            if let Ok(Stepped { went: true, saves }) = r {
                let mut n = me.now.lock();
                n.undone += u64::from(step);
                // (What was saved comes back or stays, by what fits: that's said, or a list that's as it was an hour ago is a riddle.)
                me.line(&mut n, Who::Did, if step && saves { format!("{said}, with what was saved then") } else { said.into() });
            }
            // (Also where it couldn't be done. What's running of it may save nothing any more: begun again it does. It went on as if all were well, and what was done in it after
            // that was lost.)
            let then = p.then();
            let mut n = me.now.lock();
            (n.going, n.changed, n.then) = (false, Some(Instant::now()), then);
            drop(n);
            r.map(drop)
        });
        true
    }

    /// As it is now, to come back to from what an AI does next, before any of that's written: it's waited for. (After whatever's on its way to the disk: with a start going on there, what
    /// the last version had been given of the person's was kept with this one, and with none in the end.)
    fn keeps(&self, p: &Project) -> Result<()> {
        let (p, (tell, kept), late) = (p.clone(), std::sync::mpsc::channel(), Arc::new(AtomicBool::new(false)));
        let too_late = late.clone();
        self.disk.does(move || {
            // (Not once it's been given up on: by then there's the half of an AI's in it.)
            if !too_late.load(Ordering::Acquire) {
                _ = tell.send(p.keep());
            }
        });
        let r = kept.recv_timeout(KEEPS).map_err(|_| anyhow!("the disk is busy with something else")).and_then(|r| r);
        // (Then the next thing it writes tries again.)
        if let Err(e) = &r {
            late.store(true, Ordering::Release);
            self.now.lock().kept = false;
            tracing::warn!("the Studio couldn't keep a way back: {e:#}");
        }
        r
    }

    /// What went wrong in a plugin's answer, and what it wrote in its console, with the rest of that. (`fresh`: an AI's still to be told.)
    pub fn noted(&self, r: &std::result::Result<Response, String>, fresh: bool) {
        let mut n = self.now.lock();
        let Some(t) = &mut n.trying else { return };
        let (wrong, log): (Option<String>, Vec<String>) = match r {
            Ok(r) => {
                let at = || r.at.as_deref().and_then(|w| w.lines().find_map(|l| crate::plugins::addon::place_in(l, "main.js")));
                (r.error.as_ref().map(|e| at().map_or(e.clone(), |at| format!("{e} ({at})"))), r.log.iter().map(|l| l.text.clone()).collect())
            }
            Err(e) => (Some(e.clone()), Vec::new()),
        };
        let kept = |v: &mut Vec<String>, more: Vec<String>, most: usize| {
            v.extend(more);
            let over = v.len().saturating_sub(most);
            v.drain(..over);
        };
        let wrong: Vec<String> = wrong.into_iter().collect();
        if fresh {
            kept(&mut t.fresh.0, wrong.clone(), 20);
            kept(&mut t.fresh.1, log.clone(), 20);
        }
        kept(&mut t.errors, wrong, 100);
        kept(&mut t.log, log, 200);
    }

    /// Has a plugin do something, on whichever thread asks, and waits for its answer. (`tries`: it's an AI's try; `from`: what the window's to make of that; `then`: as if it were then.)
    fn ask_script(&self, tries: bool, request: Request, from: From, then: Option<i64>) -> Result<Response> {
        let (addon, place) = {
            let n = self.now.lock();
            let t = n.trying.as_ref().ok_or_else(|| anyhow!("It isn't a plugin."))?;
            // (Never in the person's own, which is there again as soon as another AI listens, or they press "Start it again": "clear" was their list's. An outside reader, Dec 26.)
            if tries && !t.apart {
                bail!("It's still starting: ask it again in a moment.");
            }
            (t.addon.clone().ok_or_else(|| anyhow!("It didn't start: {}", t.errors.join(" ")))?, n.place.clone())
        };
        let r = addon.ask_then(request, place, then).recv_timeout(Duration::from_secs(8)).map_err(|_| anyhow!("It didn't answer."))?;
        self.noted(&r, false);
        if let Ok(r) = &r {
            let mut n = self.now.lock();
            let over = (n.tries.len() + 1).saturating_sub(20);
            n.tries.drain(..over);
            // (What it's to be woken for at another time than this isn't rung for in this one.)
            let r = if then.is_some() { Response { timers: Vec::new(), cancel: Vec::new(), ..r.clone() } } else { r.clone() };
            n.tries.push((from, r));
            self.ctx.request_repaint();
        }
        r.map_err(|e| anyhow!("{e}"))
    }

    /// What the window has of a plugin or a skin that's being made, as a picture. The window draws it, so the project has to be before the person.
    fn photo(self: &Arc<Self>) -> Result<Picture> {
        self.until(Duration::from_secs(5), |n| (!Stage::starting(n)).then_some(()));
        self.now.lock().photo = Photo::Wanted;
        self.ctx.request_repaint();
        let taken = self.until(Duration::from_secs(3), |n| match std::mem::take(&mut n.photo) {
            Photo::Taken(size, pixels) => Some((size, pixels)),
            p => {
                n.photo = p;
                None
            }
        });
        self.now.lock().photo = Photo::None;
        let (size, pixels) = taken.ok_or_else(|| anyhow!("There's no picture of it just now: the person has another page of Pyr open, or its window's away. (It can be tried all the same.)"))?;
        running::png(size, &pixels).ok_or_else(|| anyhow!("No picture could be made of it."))
    }

    /// A skin as Pyr wears it: in the person's own window, or in one this big; or a part of that picture, nearer.
    fn worn(self: &Arc<Self>, size: Option<(u32, u32)>, part: Option<[f32; 4]>) -> Result<Picture> {
        for _ in 0..3 {
            self.until(Duration::from_secs(5), |n| (!Stage::starting(n)).then_some(()));
            self.ctx.request_repaint();
            // (Its colors are Pyr's own by then: it has them on in the next frame.)
            let there = self.until(Duration::from_secs(3), |n| (n.skin.is_none() || n.worn == Some(n.started)).then_some(()));
            let (files, window, wrong, start) = {
                let n = self.now.lock();
                (n.skin.clone(), n.window, n.looked.problems.join(" "), n.started)
            };
            let files = files.ok_or_else(|| anyhow!("It isn't right yet, so Pyr doesn't wear it: {wrong}"))?;
            there.ok_or_else(|| anyhow!("Pyr isn't wearing it just now, so there's no picture of it: the person has \"Wear it\" off in the Studio, or Pyr's window is away."))?;
            let (dots, pixels) = super::skins::as_worn(&self.ctx, &files, size.unwrap_or((window.x.round() as u32, window.y.round() as u32)), part);
            // (Taken off, or changed, while it was drawn, it has the half of its colors of another.)
            if self.now.lock().worn == Some(start) {
                return running::png(dots, &pixels).ok_or_else(|| anyhow!("No picture could be made of it."));
            }
        }
        bail!("It's changing all the time, or being put on and taken off, so no picture of it came to be: look again in a moment.")
    }

    /// Waits till `f` says it's come to something (the app is stepped meanwhile), `most` at the longest.
    fn until<T>(self: &Arc<Self>, most: Duration, mut f: impl FnMut(&mut Now) -> Option<T>) -> Option<T> {
        let t = Instant::now();
        // (Whoever waits for something of it wants it as it's written by now, though more was to come.)
        {
            let mut n = self.now.lock();
            n.settles = n.settles.min(AN_AIS);
        }
        loop {
            self.step(None);
            if let Some(v) = f(&mut self.now.lock()) {
                return Some(v);
            }
            if t.elapsed() > most {
                return None;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
    }
}

/// What the door has hold of: the Stage, for as long as the window has it.
struct Through(std::sync::Weak<Stage>);

impl Through {
    fn stage(&self) -> Result<Arc<Stage>> {
        self.0.upgrade().ok_or_else(|| anyhow!("The Studio was closed."))
    }

    /// Does something in the app that's running for an AI, and gives it a moment. (`whose`: in a pretend friend's.)
    fn does(&self, after: Duration, whose: Option<&str>, what: impl FnOnce(&mut Running)) -> Result<()> {
        let s = self.stage()?;
        {
            let mut n = s.now.lock();
            let whose = n.whose(whose)?;
            let r = n.page(&whose).ok_or_else(|| anyhow!("It isn't an app that's running."))?;
            // (What saves is the person's own, and nobody's to press in but them.)
            if r.keeps() {
                bail!("It's still starting: try again in a moment.");
            }
            what(r);
        }
        s.until(after, |_| None::<()>);
        Ok(())
    }
}

/// What a plugin drew, in the names `pyr` has for them.
fn drawn(w: &Widget) -> Value {
    match w {
        Widget::Heading { text } => json!({ "heading": text }),
        Widget::Text { text, dim: true } => json!({ "dim": text }),
        Widget::Text { text, .. } => json!({ "text": text }),
        Widget::Button { id, label } => json!({ "action": id, "label": label }),
        Widget::Input { id, hint, value } => json!({ "input": id, "hint": hint, "value": value }),
        Widget::Row { widgets } => json!({ "row": widgets.iter().map(drawn).collect::<Vec<_>>() }),
        Widget::Divider => json!("divider"),
        Widget::Choice { id, among, value } => json!({ "choice": id, "among": among, "value": value }),
        Widget::Toggle { id, label, on } => json!({ "toggle": id, "label": label, "on": on }),
        Widget::Bar { label, value, most } => json!({ "bar": label, "value": value, "most": most }),
        Widget::Unknown => json!("something Pyr doesn't draw"),
    }
}

/// When an AI says it's to be: "2026-12-31 23:59:50" by this PC's own clock, or with where that is after it; or in ms since 1970.
fn moment(v: &Value) -> Result<i64> {
    use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, TimeZone};
    if let Some(n) = v.as_f64() {
        return Ok(n as i64);
    }
    let s = v.as_str().unwrap_or_default().trim();
    if let Ok(t) = DateTime::parse_from_rfc3339(s) {
        return Ok(t.timestamp_millis());
    }
    let s = s.replacen('T', " ", 1);
    let day = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok().and_then(|d| d.and_hms_opt(0, 0, 0));
    let t = ["%Y-%m-%d %H:%M:%S%.f", "%Y-%m-%d %H:%M"].iter().find_map(|f| NaiveDateTime::parse_from_str(&s, f).ok()).or_else(|| day(&s));
    t.and_then(|t| Local.from_local_datetime(&t).earliest()).map(|t| t.timestamp_millis()).ok_or_else(|| anyhow!("`now` is a time like \"2026-12-31 23:59:50\"."))
}

/// What a plugin answered, as an AI's told of it.
fn told(r: &Response) -> Value {
    json!({
        "says": r.say, "error": r.error, "where": r.at, "log": r.log, "toasts": r.toasts, "pings": r.pings.iter().map(|p| &p.text).collect::<Vec<_>>(),
        "timers": r.timers, "holds_the_ping": r.hold, "closes": r.close, "opens": r.open, "draws": r.panel.as_ref().map(|p| p.widgets.iter().map(drawn).collect::<Vec<_>>()),
    })
}

impl door::Studio for Through {
    fn open(&self) -> Option<Project> {
        self.0.upgrade().map(|s| s.now.lock().project.clone())
    }

    /// (One that's told what to do in a window of its own never listens here, and what it did couldn't be undone. An outside reader, Dec 26.)
    fn before(&self) -> Result<()> {
        let s = self.stage()?;
        let p = {
            let mut n = s.now.lock();
            // (The first thing it writes after it's heard something: what's been saved while it thought is to come back too.)
            if n.kept && !n.by_hand && n.did.is_some_and(|t| t.elapsed() < if n.heard { HEARD } else { ANOTHER }) {
                return Ok(());
            }
            (n.kept, n.by_hand) = (true, false);
            n.project.clone()
        };
        s.keeps(&p)
    }

    fn changed(&self, did: &str) {
        let Ok(s) = self.stage() else { return };
        let mut n = s.now.lock();
        (n.changed, n.did, n.settles) = (Some(Instant::now()), Some(Instant::now()), AN_AIS);
        // (What it writes begins on nothing of the person's: a version that starts with an empty list had written over theirs in a second.)
        if n.project.sort != Sort::Skin {
            (n.apart, n.with, n.asked_at) = (true, false, n.did);
        }
        s.line(&mut n, Who::Did, did.to_string());
        n.turn += 1;
        s.ctx.request_repaint_after(AN_AIS);
    }

    fn more_comes(&self) {
        if let Ok(s) = self.stage() {
            s.now.lock().settles = MORE;
        }
    }

    fn unheard(&self) -> Vec<String> {
        self.stage().map(|s| s.words.lock().iter().cloned().collect()).unwrap_or_default()
    }

    fn news(&self) -> News {
        let Ok(s) = self.stage() else { return News::default() };
        // (What its page has said by now.)
        s.step(None);
        let said = !s.words.lock().is_empty();
        let mut n = s.now.lock();
        let n = &mut *n;
        n.asked_at = Some(Instant::now());
        let (mut errors, mut log, mut in_use) = (Vec::new(), Vec::new(), false);
        for (name, r) in n.pages() {
            let (e, l, used) = r.news();
            errors.extend(e.iter().map(|e| as_theirs(&name, e)));
            log.extend(l.iter().map(|l| as_theirs(&name, l)));
            in_use |= used;
        }
        if let Some(t) = &mut n.trying {
            (errors, log) = std::mem::take(&mut t.fresh);
        }
        News { errors, log, said, in_use, ..News::default() }
    }

    fn theirs(&self) {
        if let Ok(s) = self.stage() {
            s.theirs();
        }
    }

    fn looked(&self, p: &Project) -> Looked {
        looked_over(p)
    }

    fn draws(&self, svg: &str, path: &str, long: Option<u32>) -> Result<Vec<u8>> {
        let s = self.stage()?;
        let most = if s.now.lock().project.sort == Sort::Skin { pyr_proto::skin::MAX_FILE } else { pyr_proto::made::MAX_FILE };
        super::draw::drawn(&s.ctx, svg, path, long.unwrap_or(super::draw::WIDE), most)
    }

    fn seen(&self) -> bool {
        self.stage().is_ok_and(|s| s.now.lock().seen)
    }

    fn wears(&self) -> bool {
        self.stage().is_ok_and(|s| s.now.lock().wears)
    }

    fn undone(&self) -> u64 {
        self.stage().map_or(0, |s| s.now.lock().undone)
    }

    fn window(&self) -> Option<(u32, u32)> {
        let w = self.stage().ok()?.now.lock().window;
        Some((w.x.round() as u32, w.y.round() as u32))
    }

    fn near(&self, size: Option<(u32, u32)>, part: [f32; 4]) -> Result<Picture> {
        let s = self.stage()?;
        if s.now.lock().project.sort != Sort::Skin {
            bail!("Only a skin can be looked at nearer. An app can be looked at in another size, `width` and `height`.");
        }
        s.worn(size, Some(part))
    }

    fn tries(&self) -> bool {
        self.stage().is_ok_and(|s| {
            s.now.lock().asked_at = Some(Instant::now());
            s.put_apart()
        })
    }

    fn run(&self, saved: bool) -> Ran {
        let Ok(s) = self.stage() else { return Ran::default() };
        {
            let mut n = s.now.lock();
            (n.apart, n.with, n.asked_at) = (n.project.sort != Sort::Skin, saved, Some(Instant::now()));
        }
        s.start();
        // (Everybody's, and whose it was where it's a pretend friend's.)
        let all = |n: &mut Now| {
            let pages: Vec<(String, Ran)> = n.pages().into_iter().map(|(name, r)| (name, r.ran())).collect();
            let of = |f: &dyn Fn(&Ran) -> &Vec<String>| pages.iter().flat_map(|(name, r)| f(r).iter().map(|l| as_theirs(name, l)).collect::<Vec<_>>()).collect();
            Ran { running: !pages.is_empty() && pages.iter().all(|p| p.1.running), errors: of(&|r| &r.errors), log: of(&|r| &r.log), busy: pages.iter().any(|p| p.1.busy) }
        };
        let ran = s.until(Duration::from_secs(14), |n| match (&n.running, &n.trying) {
            _ if Stage::starting(n) => None,
            (Some(_), _) => n.all_settled().then(|| all(n)),
            (_, Some(t)) => Some(Ran { running: t.addon.is_some(), errors: t.errors.clone(), log: t.log.clone(), busy: false }),
            _ => Some(Ran::default()),
        })
        .unwrap_or_else(|| {
            // (With what's known of why: a loop that never ends is found out on the way, and was told to nobody.)
            all(&mut s.now.lock())
        });
        // (That's all of it told.)
        let mut n = s.now.lock();
        n.pages().into_iter().for_each(|(_, r)| _ = r.news());
        _ = n.trying.as_mut().map(|t| std::mem::take(&mut t.fresh));
        drop(n);
        ran
    }

    fn look(&self, size: Option<(u32, u32)>, many: u32, every: Duration, whose: Option<&str>) -> Result<Vec<Picture>> {
        let s = self.stage()?;
        let sort = s.now.lock().project.sort;
        if sort != Sort::App {
            let (t, skin) = (Instant::now(), sort == Sort::Skin);
            if whose.is_some() {
                bail!("Only an app has pretend friends, to be looked at as they have it.");
            }
            return (0..many).map(|i| {
                s.until((every * i).saturating_sub(t.elapsed()), |_| None::<()>);
                let at = t.elapsed().as_millis() as u64;
                Ok(Picture { at, ..if skin { s.worn(size, None)? } else { s.photo()? } })
            }).collect();
        }
        // (What was written a moment ago is to be in it.)
        let there = s.until(Duration::from_secs(14), |n| (!Stage::starting(n) && n.running.is_some() && n.all_settled()).then_some(()));
        // (With its page off the window nothing's drawn of it, and the last there is may be from long ago. It's drawn for this: one that comes now, or, if nothing's
        // moved in it for a moment, the last.)
        let (whose, before) = {
            let mut n = s.now.lock();
            let whose: Vec<String> = match whose {
                Some(w) if w.eq_ignore_ascii_case("all") => n.pages().into_iter().map(|p| p.0).collect(),
                w => vec![n.whose(w)?],
            };
            let mut these: Vec<(String, &mut Running)> = n.pages().into_iter().filter(|p| whose.contains(&p.0)).collect();
            if let Some((name, r)) = these.iter().find(|(_, r)| there.is_none() || !r.ran().running) {
                let wrong = r.ran().errors;
                bail!("Its page hasn't come to its end{}, so there's nothing of it to see: {}", if name.is_empty() { String::new() } else { format!(", as {name} has it") }, if wrong.is_empty() { "it's still loading".to_string() } else { wrong.join(" ") });
            }
            if these.is_empty() {
                bail!("It isn't running.");
            }
            if size.is_some() && these.iter().any(|(_, r)| r.in_use()) {
                bail!("The person's using it just now, and in another size it would jump under their hands: look at it as it is, or in another size a little later.");
            }
            let before: Vec<u64> = these.iter_mut().map(|(_, r)| {
                r.as_big(size);
                r.looked_at(true)
            }).collect();
            (whose, before)
        };
        let of_each = |n: &mut Now, is: &dyn Fn(&Running, u64) -> bool| whose.iter().zip(&before).all(|(w, b)| n.page(w).is_none_or(|r| is(r, *b))).then_some(());
        if size.is_some() {
            // (In another size it has itself to lay out first, and that may take it a few pictures.)
            s.until(Duration::from_secs(3), |n| of_each(n, &|r, _| r.is_as_big()));
            s.until(Duration::from_millis(300), |_| None::<()>);
        } else {
            s.until(Duration::from_millis(700), |n| of_each(n, &|r, before| r.pictures() > before));
        }
        // (All of them in the one size: made bigger and smaller again for each, it began anew each time, and the person's clicks went nowhere.)
        let (t, mut these) = (Instant::now(), Vec::new());
        for i in 0..many.min((door::PICTURES / whose.len() as u32).max(1)) {
            s.until((every * i).saturating_sub(t.elapsed()), |n| n.running.is_none().then_some(()));
            let (mut n, at) = (s.now.lock(), t.elapsed().as_millis() as u64);
            these.extend(whose.iter().filter_map(|w| n.page(w).and_then(|r| Some((at, w.clone(), r.scale(), r.pixels()?)))));
        }
        let wrong: Vec<String> = {
            let mut n = s.now.lock();
            whose.iter().flat_map(|w| {
                let Some(r) = n.page(w) else { return Vec::new() };
                r.looked_at(false);
                r.as_big(None);
                r.ran().errors
            }).collect()
        };
        // (Made into files once the window can have what it waits for again.)
        let all: Vec<Picture> = these.into_iter().filter_map(|(at, of, scale, (size, pixels))| Some(Picture { at, of, scale, ..running::png(size, &pixels)? })).collect();
        if all.is_empty() {
            bail!("There's no picture of it yet: {}", wrong.join(" "));
        }
        Ok(all)
    }

    fn press(&self, at: &[(i32, i32)], after: Duration, whose: Option<&str>) -> Result<()> {
        let (Some(first), Some(last)) = (at.first(), at.last()) else { return Ok(()) };
        if at.len() == 1 {
            return self.does(after, whose, |r| r.press(first.0, first.1));
        }
        // (As a hand does it: down, and on from place to place, with a moment for each. All of it at once is one long step to a page, and nothing it was over on the way knows of it.)
        self.does(Duration::ZERO, whose, |r| r.drags(Mouse::Down, *first))?;
        for w in at.windows(2) {
            for p in running::between(w[0], w[1]) {
                std::thread::sleep(A_MOVE);
                self.does(Duration::ZERO, whose, |r| r.drags(Mouse::Move, p))?;
            }
            // (A page is told where the mouse is once for each picture: gone on from at once, every corner of what's drawn was cut.)
            std::thread::sleep(A_CORNER);
        }
        self.does(after, whose, |r| r.drags(Mouse::Up, *last))
    }

    fn keys(&self, what: &str, after: Duration, whose: Option<&str>) -> Result<bool> {
        let mut words = false;
        self.does(after, whose, |r| words = r.type_keys(what))?;
        Ok(words)
    }

    fn types(&self, text: &str, after: Duration, whose: Option<&str>) -> Result<()> {
        self.does(after, whose, |r| r.types(text))
    }

    fn whats_at(&self, at: (i32, i32), whose: Option<&str>) -> Option<String> {
        let s = self.stage().ok()?;
        let (whose, question) = {
            let mut n = s.now.lock();
            let whose = n.whose(whose).ok()?;
            let r = n.page(&whose).filter(|r| !r.keeps())?;
            (whose, r.asks_whats_at(at))
        };
        s.until(SAYS, |n| n.page(&whose).and_then(|r| r.under(question)))
    }

    fn finds(&self, words: &str, whose: Option<&str>) -> Result<((i32, i32), String)> {
        let s = self.stage()?;
        let (whose, question) = {
            let mut n = s.now.lock();
            let whose = n.whose(whose)?;
            let r = n.page(&whose).ok_or_else(|| anyhow!("It isn't an app that's running."))?;
            if r.keeps() {
                bail!("It's still starting: try again in a moment.");
            }
            (whose, r.asks_where(words))
        };
        let there = s.until(SAYS * 2, |n| n.page(&whose).and_then(|r| r.found(question))).ok_or_else(|| anyhow!("Its page doesn't answer: it's busy with something."))?;
        there.map_err(|all| anyhow!("There's nothing on its screen now that reads {words:?}.{}", if all.is_empty() { " Nor is there anything to press by a name: give `x` and `y`, by a picture.".to_string() } else { format!(" What there is to press: {all}.") }))
    }

    fn reads(&self, whose: Option<&str>) -> Vec<door::Reads> {
        let Ok(s) = self.stage() else { return Vec::new() };
        let asked: Vec<(String, u64)> = {
            let mut n = s.now.lock();
            let one = if whose.is_some_and(|w| w.eq_ignore_ascii_case("all")) { None } else { n.whose(whose).ok() };
            n.pages().into_iter().filter(|(name, _)| one.as_ref().is_none_or(|o| o == name)).map(|(name, r)| (name, r.asks_what_it_reads())).collect()
        };
        let says = |n: &mut Now| -> Vec<door::Reads> {
            asked.iter().filter_map(|(of, q)| n.page(of)?.reads(*q).map(|(text, sounds)| door::Reads { of: of.clone(), text, sounds })).collect()
        };
        s.until(SAYS, |n| Some(says(n)).filter(|r| r.len() == asked.len())).unwrap_or_else(|| says(&mut s.now.lock()))
    }

    fn pretend(&self) -> Vec<String> {
        self.stage().map(|s| s.now.lock().friends.all().iter().map(|f| f.name.clone()).collect()).unwrap_or_default()
    }

    fn friends(&self, many: Option<u32>, leaves: Option<&str>, back: Option<&str>) -> Result<Vec<door::Friend>> {
        let s = self.stage()?;
        {
            let mut n = s.now.lock();
            n.asked_at = Some(Instant::now());
            if n.project.sort != Sort::App {
                bail!("Only an app can be tried with pretend friends.");
            }
        }
        // (What was written a moment ago may be what it uses.)
        s.until(Duration::from_secs(14), |n| (!Stage::starting(n)).then_some(()));
        if !["together", "call"].iter().any(|u| s.now.lock().manifest.uses(u)) {
            bail!("It uses neither `together` nor `call`, so it'd know nothing of them. Ask the person whether it may first (studio_ask_to_use).");
        }
        if let Some(m) = many.filter(|m| *m as usize > friends::MOST) {
            bail!("{m} is more than there can be: {} at the most.", friends::MOST);
        }
        s.put_apart();
        if let Some(m) = many {
            s.friends(m as usize, true);
        }
        // (By name: told how many there were to be, the last to have come went, and which that was it was told by nobody.)
        if let Some(l) = leaves {
            let l = s.now.lock().whose(Some(l))?;
            if l.is_empty() {
                bail!("That's the person themselves: `back` has them close it and open it again.");
            }
            s.friend_leaves(&l);
        }
        if let Some(b) = back {
            let mut n = s.now.lock();
            let b = n.whose(Some(b))?;
            if !n.friends.any() {
                bail!("There's nobody here yet who'd see that: have somebody join first.");
            }
            n.friends.leaves_and_comes_back(&b);
        }
        // (Whoever's joined has it open by then, and whoever left is back.)
        s.until(Duration::from_secs(14), |n| (!Stage::starting(n) && n.all_settled()).then_some(()));
        let n = s.now.lock();
        let together = n.manifest.uses("together");
        let mut there = if n.friends.any() { n.friends.people("", &n.around.me) } else { vec![running::Person { host: true, ..n.around.me.clone() }] };
        // (In the order they're shown in, on the screen and in pictures of all of them.)
        there.sort_by_key(|p| n.friends.all().iter().position(|f| f.name == p.name).map_or(0, |i| i + 1));
        // (In no call, and with no name: it's still somebody.)
        Ok(there.into_iter().map(|p| door::Friend { host: p.host && together, in_call: !together, name: p.name }).collect())
    }

    fn ask_plugin(&self, what: &Value) -> Result<Value> {
        let s = self.stage()?;
        if s.until(Duration::from_secs(5), |n| (!Stage::starting(n)).then_some(())).is_none() {
            bail!("It's still starting: ask it again in a moment.");
        }
        let word = |k: &str| what.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let (r, from) = match word("do").as_str() {
            "command" => (Request::Command { name: word("name").trim_start_matches('/').to_lowercase(), args: word("args") }, From::Command),
            "button" => (Request::Button { id: word("name") }, From::Opens),
            "menu" => (Request::Menu { id: word("name"), message: what.get("message").cloned().unwrap_or_else(|| json!({ "id": 1, "from": "Mara", "text": "Game night on Friday?", "at": pyr_proto::now_ms() })) }, From::Opens),
            "panel" => (Request::PanelAt { at: Some(word("name")).filter(|w| !w.is_empty()).unwrap_or_else(|| "side".into()) }, From::Draw),
            "event" => (Request::Did { id: word("name"), value: what.get("value").cloned().unwrap_or(Value::Null), values: what.get("values").cloned().unwrap_or_else(|| json!({})) }, From::Box),
            "timer" => (Request::Timer { id: word("name"), carry: what.get("carry").cloned().unwrap_or(Value::Null) }, From::Woken),
            "ping" => (Request::Ping { ping: what.get("ping").cloned().unwrap_or_else(|| json!({ "from": "Mara", "server": "Campfire", "channel": "general", "mention": false })) }, From::Woken),
            other => bail!("`do` is command, button, menu, panel, event, timer or ping, not {other:?}."),
        };
        let then = what.get("now").filter(|v| !v.is_null()).map(moment).transpose()?;
        Ok(told(&s.ask_script(true, r, from, then)?))
    }

    fn say(&self, text: &str) {
        if let Ok(s) = self.stage() {
            let text: String = text.trim().chars().take(4000).collect();
            if !text.is_empty() {
                s.line(&mut s.now.lock(), Who::Ai, text);
            }
        }
    }

    fn listen(&self, most: Duration, here: &dyn Fn() -> bool) -> Option<String> {
        let till = Instant::now() + most;
        loop {
            let s = self.stage().ok()?;
            // (A little at a time: the window may let go of the project meanwhile.)
            match hear(&s.words, &s.said, till.min(Instant::now() + Duration::from_millis(500)), here) {
                Heard::Gone => return None,
                Heard::Words(t) => {
                    let p = {
                        let mut n = s.now.lock();
                        if let Some(i) = n.about.unheard.iter().position(|u| *u == t) {
                            n.about.unheard.remove(i);
                            s.keep_about(&n);
                        }
                        (n.kept, n.by_hand, n.heard) = (true, false, true);
                        // (Unless another's in the middle of something: that's yet to be theirs.)
                        if !n.apart {
                            n.did = None;
                        }
                        n.project.clone()
                    };
                    // (As it is now, to come back to. Where it can't be kept, that's tried again before anything's written.)
                    let _ = s.keeps(&p);
                    // (That may have been longer than whoever listened waits for an answer: it's for the next one, then, and not for nobody.)
                    if !here() {
                        s.words.lock().push_front(t.clone());
                        let mut n = s.now.lock();
                        n.about.unheard.insert(0, t);
                        s.keep_about(&n);
                        return None;
                    }
                    return Some(t);
                }
                Heard::Nothing if Instant::now() >= till => return None,
                Heard::Nothing => {}
            }
        }
    }

    fn may_use(&self, who: &str, uses: &[String], sites: &[String], why: &str, most: Duration) -> Said {
        let Ok(s) = self.stage() else { return Said::No };
        let mut n = s.now.lock();
        let ask = Ask { who: who.to_string(), uses: uses.to_vec(), sites: sites.to_vec(), why: why.trim().chars().take(300).collect() };
        let till = Instant::now() + most;
        // What's been put to them stays as it is till they've said yes or no to it: nothing takes its place under their finger.
        // (The same question asked again goes on waiting for its answer.)
        loop {
            if let Some((_, yes, _)) = n.answer.take_if(|(a, ..)| *a == ask) {
                return if yes { Said::Yes } else { Said::No };
            }
            // (An answer to another's question is there for them a moment yet: they've to wake up first.)
            let anothers = n.answer.as_ref().is_some_and(|(.., at)| at.elapsed() < Duration::from_secs(2));
            if n.ask.is_none() && !anothers {
                (n.answer, n.ask_shown) = (None, None);
                n.ask = Some(ask.clone());
                s.ctx.request_repaint();
            }
            if Instant::now() >= till {
                return Said::Waiting;
            }
            s.answered.wait_until(&mut n, if anothers { till.min(Instant::now() + Duration::from_millis(100)) } else { till });
        }
    }
}

/// A name like this one that nothing else in it has: cover.png, cover-2.png...
fn free_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let (stem, end) = name.rsplit_once('.').map_or((name, String::new()), |(s, e)| (s, format!(".{e}")));
    (1..100).map(|n| if n == 1 { name.to_string() } else { format!("{stem}-{n}{end}") }).find(|n| !taken(n)).unwrap_or_else(|| name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// While an AI listens, whether it's still there is asked with nothing held that the window waits for: it looks at the same words in every frame, and with that
    /// held it stood still for half of each second. What's said is heard at once; one that's gone leaves it to the next.
    #[test]
    fn listening_holds_nothing_the_window_waits_for() {
        let (words, said) = (Arc::new(Mutex::new(VecDeque::new())), Arc::new(Condvar::new()));
        let in_a_moment = || Instant::now() + Duration::from_millis(40);
        let looks = |there: bool| {
            let words = words.clone();
            move || {
                assert!(words.try_lock().is_some(), "the window would wait for this");
                there
            }
        };
        assert_eq!(hear(&words, &said, in_a_moment(), &looks(true)), Heard::Nothing);
        words.lock().push_back("make it blue".to_string());
        assert_eq!(hear(&words, &said, in_a_moment(), &looks(false)), Heard::Gone);
        assert_eq!(hear(&words, &said, in_a_moment(), &looks(true)), Heard::Words("make it blue".into()));
        let (w, s) = (words.clone(), said.clone());
        let says = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            w.lock().push_back("and big".into());
            s.notify_all();
        });
        let t = Instant::now();
        assert_eq!(hear(&words, &said, t + Duration::from_secs(5), &looks(true)), Heard::Words("and big".into()));
        assert!(t.elapsed() < Duration::from_secs(1), "{:?}", t.elapsed());
        says.join().unwrap();
        // Said just as the wait ends, between one look and the next: it's there for the next one that listens. (It was taken, and told to nobody.)
        let late = || {
            words.lock().push_back("and round".to_string());
            true
        };
        assert_eq!(hear(&words, &said, in_a_moment(), &late), Heard::Nothing);
        assert_eq!(hear(&words, &said, in_a_moment(), &looks(true)), Heard::Words("and round".into()));
    }

    /// An AI that's told what to do in a window of its own never listens here: as it was before it began can be come back to all the same, in one step; and what it's told
    /// here has a way back of its own.
    #[test]
    fn what_an_ai_does_can_be_undone_whether_it_listened_or_not() {
        let d = std::env::temp_dir().join(format!("pyr-stage-before-{}-{}", std::process::id(), pyr_proto::now_ms()));
        std::fs::create_dir_all(&d).unwrap();
        let p = pyr_engine::studio::start(&d, Sort::Skin, "Night", "Rae").unwrap();
        let around = Around { me: running::Person { id: "a".into(), name: "Rae".into(), talking: false, host: true }, call: Vec::new(), theme: Vec::new() };
        let s = Stage::open(&egui::Context::default(), p.clone(), p.about(), around, Place::default());
        let its = Through(Arc::downgrade(&s));
        let was = p.read("skin.json").unwrap();
        let writes = |text: &str| {
            door::Studio::before(&its).unwrap();
            p.write("skin.json", text.as_bytes()).unwrap();
            door::Studio::changed(&its, "Changed skin.json");
        };
        writes("{ \"a\": 1 }");
        writes("{ \"a\": 2 }");
        assert_eq!(p.ways_back().len(), 1, "one step for all it did");
        assert!(p.back(|| ()).unwrap().went);
        assert_eq!(p.read("skin.json").unwrap(), was);
        // Told something here, there's a way back to how it was then; and what it does after that, once it's listened again, has another.
        s.tell("make it blue");
        assert_eq!(listens(&its, Duration::from_secs(5)).as_deref(), Some("make it blue"));
        let n = p.ways_back().len();
        writes("{ \"a\": 3 }");
        assert_eq!(p.ways_back().len(), n);
        assert_eq!(listens(&its, Duration::from_millis(20)), None);
        writes("{ \"a\": 4 }");
        assert!(p.back(|| ()).unwrap().went);
        assert_eq!(p.read("skin.json").unwrap(), b"{ \"a\": 3 }");
        drop(s);
        let _ = std::fs::remove_dir_all(d);
    }

    fn at(what: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pyr-stage-{what}-{}-{}", std::process::id(), pyr_proto::now_ms()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// (As the door has it: what it was at is theirs, and then it listens.)
    fn listens(its: &Through, most: Duration) -> Option<String> {
        door::Studio::theirs(its);
        door::Studio::listen(its, most, &|| true)
    }

    fn rae() -> Around {
        Around { me: running::Person { id: "a".into(), name: "Rae".into(), talking: false, host: true }, call: Vec::new(), theme: Vec::new() }
    }

    /// An AI tries what it's made: apart from what the person has, with nothing of theirs touched, in another size too, and it's told what goes wrong in it and what it
    /// writes after it's begun, once. Listened to again, or with the AI gone, the person has it as they had it.
    #[test]
    fn an_ai_tries_what_it_made() {
        use door::Studio as _;
        if !crate::webview::can() {
            println!("no web view here: not tried");
            return;
        }
        let _one = crate::webview::ONE.lock().unwrap_or_else(|e| e.into_inner());
        let d = at("tries");
        let p = pyr_engine::studio::start(&d, Sort::App, "Tries", "Rae").unwrap();
        let page = |more: &str| format!(r#"<!doctype html><body style="margin:0;background:#123"><script>
            pyr.saved.n = (pyr.saved.n || 0) + 1
            console.log(`time ${{pyr.saved.n}}`)
            addEventListener('resize', () => console.log(`${{innerWidth}} x ${{innerHeight}}`))
            addEventListener('keydown', e => {{ if (e.key === 'b') throw new Error('b went wrong'); if (e.key === 'r') location.reload(); console.log('key ' + e.key) }})
            {more}
        </script>"#);
        p.write("index.html", page("").as_bytes()).unwrap();
        let s = Stage::open(&egui::Context::default(), p.clone(), p.about(), rae(), Place::default());
        s.sized(vec2(300.0, 200.0));
        let its = Through(Arc::downgrade(&s));
        let (now, once) = (Duration::ZERO, 1);
        let has = |n: &str| std::fs::read_to_string(&s.saves).is_ok_and(|t| t.contains(&format!("\"n\":{n}")));
        // (One that's just begun may be told how big it is once more.)
        let but_size = |log: Vec<String>| log.into_iter().filter(|l| l != "300 x 200").collect::<Vec<_>>();
        s.until(Duration::from_secs(40), |_| has("1").then_some(())).expect("the person's own is saved");
        // What it presses is pressed in one of its own, that's begun for that; and then in that one.
        assert!(its.tries() && s.now.lock().apart && !its.tries());
        assert_eq!(but_size(its.news().log), ["time 1"], "with nothing saved");
        let n = its.news();
        assert_eq!(News { log: but_size(n.log), ..n }, News::default(), "it's been told all of that");
        let big = its.look(Some((640, 400)), 3, Duration::from_millis(60), None).unwrap();
        assert!(big.len() == 3 && big.iter().all(|p| (p.w, p.h) == (640, 400)) && big[2].at >= 110, "{:?}", big.iter().map(|p| p.at).collect::<Vec<_>>());
        // (What it wrote as it was made that big may come a moment after the pictures of it do.)
        let (mut log, t) = (its.news().log, Instant::now());
        while !log.iter().any(|l| l == "640 x 400") && t.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(20));
            log.extend(its.news().log);
        }
        assert_eq!(log.iter().filter(|l| *l == "640 x 400").count(), 1, "it's been made that big once");
        let as_it_was = |n: &mut Now| n.running.as_ref().and_then(|r| r.pixels()).filter(|(z, _)| z[0] < 640).map(|_| ());
        s.until(Duration::from_secs(5), as_it_was).expect("it's as big again as the person has it");
        its.keys("a b", Duration::from_millis(350), None).unwrap();
        let n = its.news();
        assert!(n.errors.len() == 1 && n.errors[0].contains("b went wrong") && n.log.contains(&"key a".to_string()) && !n.in_use, "{n:?}");
        assert_eq!(its.news(), News::default());
        // One that begins itself again is on its way, and no loop, however long ago the app was begun.
        s.now.lock().running.as_mut().unwrap().long_ago();
        its.keys("r", now, None).unwrap();
        its.look(None, once, now, None).unwrap();
        // Nothing's saved as it begins, each time; or what's there is a copy of the person's.
        for _ in 0..2 {
            let ran = its.run(false);
            assert!(ran.running && !ran.busy && but_size(ran.log.clone()) == ["time 1"], "{ran:?}");
        }
        assert_eq!(but_size(its.run(true).log), ["time 2"]);
        std::thread::sleep(Duration::from_millis(900));
        assert!(has("1"), "the person's own was written over");
        // One that never comes to its end is still at it, and what's known of why is said.
        p.write("index.html", b"<!doctype html><script>console.log('so far'); while (true) {}</script>").unwrap();
        let ran = its.run(false);
        assert!(!ran.running && ran.busy && ran.errors.iter().any(|e| e.contains("a loop")), "{ran:?}");
        assert!(its.look(None, once, now, None).err().is_some_and(|e| e.to_string().contains("hasn't come to its end")));
        // The person's again, as they had it, once they're listened to.
        p.write("index.html", page("").as_bytes()).unwrap();
        s.tell("nice");
        assert_eq!(listens(&its, Duration::from_secs(5)).as_deref(), Some("nice"));
        s.until(Duration::from_secs(14), |n| n.running.as_ref().filter(|r| r.ran().log.first().is_some_and(|l| l == "time 2")).map(|_| ())).expect("it has what was theirs");
        // What it writes begins apart too, till it's gone. A yes to what it asks for, or a switch the person flips meanwhile, doesn't end that under it.
        its.changed("Changed index.html");
        s.may(true);
        s.change(|_| Ok(()));
        // (Pressed at once, before that's begun: it waits, and says that it's only just begun. It was pressed in the person's own, that ran on till then, and saved.)
        assert!(its.keys("a", now, None).is_err_and(|e| e.to_string().contains("still starting")));
        assert!(its.tries() && s.now.lock().running.as_ref().is_some_and(|r| r.settled() && !r.keeps()));
        assert!(s.now.lock().apart && !its.tries());
        its.theirs();
        s.until(Duration::from_secs(10), |_| has("3").then_some(())).expect("and it's theirs again");
        assert!(its.press(&[(5, 5)], now, None).is_err() && its.keys("a", now, None).is_err(), "nobody presses in the person's own");
        // One that was stopped in the middle, and is on the line still.
        assert!(its.tries());
        s.now.lock().asked_at = Instant::now().checked_sub(APART + Duration::from_secs(1));
        s.step(None);
        assert!(!s.now.lock().apart);
        drop(s);
        let _ = std::fs::remove_dir_all(d);
    }

    /// Alone, somebody who's making a game for several has pretend friends open it too: they hear one another, whoever's had it open longest is the host till they leave, and an AI
    /// looks at, and presses keys in, whichever it wants. Those it had join go with it; those the person did stay; and what's theirs goes on as somebody joins.
    #[test]
    fn its_tried_with_pretend_friends() {
        use door::Studio as _;
        if !crate::webview::can() {
            println!("no web view here: not tried");
            return;
        }
        let _one = crate::webview::ONE.lock().unwrap_or_else(|e| e.into_inner());
        let d = at("friends");
        let p = pyr_engine::studio::start(&d, Sort::App, "Together", "Rae").unwrap();
        p.write("app.json", br#"{ "name": "Together", "version": "1.0", "uses": ["call"] }"#).unwrap();
        p.write("index.html", br#"<!doctype html><style>button, input { position: absolute; left: 200px; width: 80px; height: 30px }</style><body style="margin:0;background:#123">
            <p style="margin:0">Round <b>1</b></p><button style="top:150px">Go</button><input aria-label="Your guess" style="top:100px"><script>
            document.querySelector('button').onclick = () => { document.querySelector('b').textContent = '2'; const a = new AudioContext(), o = a.createOscillator(); o.connect(a.destination); o.start(); o.stop(a.currentTime + .01) }
            document.querySelector('input').oninput = e => console.log(`guess ${e.target.value}`)
            const both = pyr.together, heard = []
            const who = () => { try { return pyr.together.people.map(p => p.name + (p.host ? '*' : '')).join(' ') } catch { return 'alone' } }
            const say = () => console.log(`${who()} / ${pyr.call.map(p => p.name).join(' ')} / ${heard.join(' ')}`)
            pyr.on('call', say)
            try { pyr.on('people', say); pyr.on('heard', (d, from) => { heard.push(`${from.name}:${d.key}`); say() }) } catch {}
            addEventListener('keydown', e => e.key === 'x' ? nobody() : e.target.localName !== 'input' && pyr.together.send({ key: e.key }))
            for (const [on, says] of [['pointerdown', 'down'], ['pointermove', 'held'], ['pointerup', 'up']]) addEventListener(on, e => { const all = on === 'pointermove' && e.getCoalescedEvents?.() || []; if (on !== 'pointermove' || e.buttons) for (const at of all.length ? all : [e]) console.log(`${says} ${Math.round(at.clientX)} ${Math.round(at.clientY)}`) })
            console.log('begun')
        </script>"#).unwrap();
        let s = Stage::open(&egui::Context::default(), p.clone(), p.about(), rae(), Place::default());
        s.sized(vec2(300.0, 200.0));
        let its = Through(Arc::downgrade(&s));
        let mut log: Vec<String> = Vec::new();
        let mut hears = |what: &[&str]| {
            let t = Instant::now();
            while !what.iter().all(|w| log.iter().any(|l| l == w)) {
                // (Four browsers at once, beside whatever else there is.)
                assert!(t.elapsed() < Duration::from_secs(60), "{what:?}: {log:?}");
                std::thread::sleep(Duration::from_millis(20));
                log.extend(its.news().log);
            }
            std::mem::take(&mut log)
        };
        let there = |f: &[door::Friend]| f.iter().map(|f| format!("{}{}{}", f.name, if f.host { "*" } else { "" }, if f.in_call { " (in the call)" } else { "" })).collect::<Vec<_>>();
        // Only in the call, till it's played together.
        assert_eq!(there(&its.friends(Some(1), None, None).unwrap()), ["Rae (in the call)", "Mara (in the call)"]);
        hears(&["alone / Rae Mara / "]);
        assert!(its.keys("a", Duration::ZERO, Some("Mara")).is_err_and(|e| e.to_string().contains("only in the call")));
        p.write("app.json", br#"{ "name": "Together", "version": "1.0", "uses": ["call", "together"] }"#).unwrap();
        assert!(its.run(false).running);
        assert_eq!(there(&its.friends(Some(2), None, None).unwrap()), ["Rae*", "Mara", "Theo"]);
        hears(&["Rae* Mara Theo / Rae Mara Theo / ", "As Mara: Mara Rae* Theo / Mara Rae Theo / "]);
        // What one says the others hear, and not themselves.
        its.keys("a", Duration::from_millis(200), Some("mara")).unwrap();
        its.keys("b", Duration::from_millis(200), None).unwrap();
        let log = hears(&["Rae* Mara Theo / Rae Mara Theo / Mara:a", "As Theo: Theo Rae* Mara / Theo Rae Mara / Mara:a Rae:b", "As Mara: Mara Rae* Theo / Mara Rae Theo / Rae:b"]);
        assert!(!log.iter().any(|l| l == "begun"), "nobody began again: {log:?}");
        // Whoever leaves and comes back is no longer the one who's had it open longest.
        assert_eq!(there(&its.friends(None, None, Some("me")).unwrap()), ["Rae", "Mara*", "Theo"]);
        let log = hears(&["begun", "As Mara: Mara* Theo / Mara Rae Theo / Rae:b", "As Mara: Mara* Theo Rae / Mara Rae Theo / Rae:b"]);
        assert!(!log.iter().any(|l| l.starts_with("As Mara: begun")), "{log:?}");
        // Each of them is looked at, at the same moment, as wide as it's laid out for them; and what goes wrong in one is theirs.
        let all = its.look(None, 9, Duration::from_millis(60), Some("all")).unwrap();
        assert_eq!(all.iter().map(|p| p.of.as_str()).collect::<Vec<_>>(), ["", "Mara", "Theo", "", "Mara", "Theo"]);
        assert!(all[0].at == all[2].at && all[3].at >= 50 && all.iter().all(|p| if p.of.is_empty() { (p.w, p.h) == (300, 200) } else { p.w >= 640 && p.h >= 400 }), "{:?}", all.iter().map(|p| (p.at, p.w, p.h)).collect::<Vec<_>>());
        assert_eq!(its.look(Some((640, 400)), 1, Duration::ZERO, Some("Theo")).unwrap().iter().map(|p| (p.of.as_str(), p.w)).collect::<Vec<_>>(), [("Theo", 640)]);
        assert!(its.look(None, 1, Duration::ZERO, Some("Otto")).err().is_some_and(|e| e.to_string().contains("Mara, Theo")));
        // Something's drawn in one: down at the first place, through the others, and up at the last.
        its.press(&[(20, 20), (60, 20), (60, 50)], Duration::from_millis(200), Some("Mara")).unwrap();
        let log = hears(&["As Mara: up 60 50"]);
        let way: Vec<&str> = log.iter().filter_map(|l| l.strip_prefix("As Mara: ")).filter(|l| l.starts_with("down") || l.starts_with("held")).collect();
        assert!(way.first() == Some(&"down 20 20") && way.len() >= 4 && way.contains(&"held 60 20"), "{way:?}");
        its.keys("x", Duration::from_millis(300), Some("Theo")).unwrap();
        let t = Instant::now();
        while s.now().wrongs().is_empty() {
            assert!(t.elapsed() < Duration::from_secs(10));
            s.step(None);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(its.news().errors.iter().any(|e| e.starts_with("As Theo: ") && e.contains("nobody is not defined")));
        // What's under a press is told by what it is, and what each of them reads by itself, with what it's sounded; and words are typed as words.
        assert_eq!((its.whats_at((230, 165), Some("Mara")).as_deref(), its.whats_at((230, 115), Some("Mara")).as_deref()), (Some("button \"Go\""), Some("box \"Your guess\"")));
        assert!(its.whats_at((5, 380), Some("Mara")).unwrap().starts_with("the page itself"));
        let all: Vec<(String, String)> = its.reads(Some("all")).into_iter().map(|r| (r.of, r.text)).collect();
        assert_eq!(all, ["", "Mara", "Theo"].map(|w| (w.to_string(), "Round 1\nGo".to_string())));
        // (By what's written on it, too: that's where it's pressed.)
        assert_eq!(its.finds("go", Some("Mara")).unwrap(), ((240, 165), "button \"Go\"".to_string()));
        assert_eq!(its.finds("your guess", Some("Mara")).unwrap().1, "box \"Your guess\"");
        assert!(its.finds("Round", Some("Mara")).is_ok_and(|(_, what)| what.starts_with("p \"Round 1\"")));
        let none = its.finds("Stop", Some("Mara")).unwrap_err().to_string();
        assert!(none.contains("nothing on its screen now that reads \"Stop\"") && none.contains("button \"Go\", box \"Your guess\""), "{none}");
        its.press(&[(230, 165)], Duration::from_millis(300), Some("Mara")).unwrap();
        let r = |w: &str| { let r = its.reads(Some(w)).remove(0); (r.of, r.text, r.sounds) };
        assert_eq!((r("Mara"), r("Mara").2, r("Theo")), (("Mara".into(), "Round 2\nGo".into(), 1), 0, ("Theo".into(), "Round 1\nGo".into(), 0)));
        its.press(&[(230, 115)], Duration::from_millis(200), Some("Mara")).unwrap();
        its.types("a cat Enter", Duration::from_millis(200), Some("Mara")).unwrap();
        hears(&["As Mara: guess a cat Enter"]);
        assert!(its.keys("ArrowLeft", Duration::ZERO, Some("Mara")).is_ok_and(|words| !words) && its.keys("so it is", Duration::ZERO, Some("Mara")).is_ok_and(|words| words));
        // One goes, by name. The person can't be sent away.
        assert!(its.friends(Some(4), None, None).is_err() && its.friends(None, Some("me"), None).is_err() && its.pretend() == ["Mara", "Theo"]);
        assert_eq!(there(&its.friends(None, Some("mara"), None).unwrap()), ["Rae", "Theo*"]);
        // Theirs again: the AI's friends are gone with it, and the one the person has join stays, and doesn't begin it again.
        its.theirs();
        s.until(Duration::from_secs(40), |n| (!Stage::starting(n) && n.running.as_ref().is_some_and(|r| r.settled() && r.keeps())).then_some(())).expect("it's theirs");
        assert!(its.pretend().is_empty());
        std::thread::sleep(Duration::from_millis(100));
        its.news();
        s.friends(1, false);
        let joins = |s: &Arc<Stage>| s.until(Duration::from_secs(40), |n| (!Stage::starting(n) && n.friends.any() && n.all_settled()).then_some(())).expect("they've joined");
        joins(&s);
        let log = hears(&["Rae* Mara / Rae Mara / ", "As Mara: Mara Rae* / Mara Rae / "]);
        assert!(!log.iter().any(|l| l == "begun") && s.now().running.as_ref().unwrap().keeps(), "{log:?}");
        assert!(its.tries());
        its.friends(Some(2), None, None).unwrap();
        its.theirs();
        assert_eq!(its.pretend(), ["Mara"]);
        joins(&s);
        hears(&["Rae* Mara / Rae Mara / ", "As Mara: Mara Rae* / Mara Rae / "]);
        // With nobody there any more it's as it was: alone, and in no call.
        s.friend_leaves("Mara");
        assert_eq!(hears(&["Rae* /  / "]), ["Rae* / Rae Mara / ", "Rae* /  / "]);
        drop(s);
        let _ = std::fs::remove_dir_all(d);
    }

    /// What an AI did is taken back as far as the person was last at it, and no further. What they had saved comes back with that where its version has just begun on it, and nowhere
    /// else: also once the project's been closed since.
    #[test]
    fn undo_takes_what_it_did_and_no_more() {
        use door::Studio as _;
        const LONG: Duration = Duration::from_secs(20);
        const FORGETS: &str = "for (const k of Object.keys(pyr.saved)) delete pyr.saved[k]";
        fn ready(s: &Arc<Stage>) {
            s.until(LONG, |n| (!Stage::starting(n) && n.trying.as_ref().is_some_and(|t| t.addon.is_some())).then_some(())).expect("it runs");
        }
        fn add(s: &Arc<Stage>) -> String {
            ready(s);
            s.ask_script(false, Request::Command { name: "add".into(), args: String::new() }, From::Command, None).unwrap().say.unwrap()
        }
        fn goes(s: &Arc<Stage>, how: impl FnOnce(&Arc<Stage>)) {
            let was = s.now().has_started();
            how(s);
            s.until(LONG, |n| (n.started > was && !Stage::starting(n)).then_some(())).expect("it begins again");
        }
        fn writes(s: &Arc<Stage>, p: &Project, text: &str) {
            let its = Through(Arc::downgrade(s));
            its.before().unwrap();
            p.write("main.js", text.as_bytes()).unwrap();
            its.changed("Changed main.js");
        }
        let d = at("undo");
        let p = pyr_engine::studio::start(&d, Sort::Plugin, "Undo", "Rae").unwrap();
        p.write("plugin.json", br#"{ "name": "Undo", "version": "1.0", "uses": ["commands", "saves"] }"#).unwrap();
        // (Each adds one when it's asked to, and says which it is; some begin by forgetting all there was.)
        let script = |v: &str, first: &str| format!("{first}\npyr.command('add', 'Adds one', () => {{ pyr.saved.n = (pyr.saved.n || 0) + 1; return '{v} ' + pyr.saved.n }})");
        p.write("main.js", script("one", "").as_bytes()).unwrap();
        let s = Stage::open(&egui::Context::default(), p.clone(), p.about(), rae(), Place::default());
        let its = Through(Arc::downgrade(&s));
        assert_eq!((add(&s), add(&s)), ("one 1".into(), "one 2".into()));
        // Told what to do in a window of its own, it writes, and says it's done: that runs on what they've saved, and forgets it.
        writes(&s, &p, &script("two", FORGETS));
        its.theirs();
        assert_eq!(add(&s), "two 1");
        // Then they want more, and it's at that yet. Undo takes that away alone; and the next one what it did before, with what they had by then.
        writes(&s, &p, &script("three", ""));
        assert_eq!(add(&s), "three 1");
        goes(&s, |s| assert!(s.back()));
        assert_eq!(add(&s), "two 1");
        goes(&s, |s| assert!(s.back()));
        assert_eq!(add(&s), "one 3");
        goes(&s, |s| assert!(s.on()));
        assert_eq!(add(&s), "two 1");
        goes(&s, |s| assert!(s.back()));
        assert_eq!(add(&s), "one 4");
        // Pressed twice, it's one step.
        goes(&s, |s| assert!(s.on() && !s.on()));
        assert_eq!(add(&s), "two 1");
        goes(&s, |s| assert!(s.back()));
        assert_eq!(add(&s), "one 5", "with what was done in it when it was gone back to");
        // What they change by hand between two things it writes has a way back.
        writes(&s, &p, &script("four", ""));
        let mine = script("mine", "");
        s.change({
            let mine = mine.clone();
            move |p| p.write("main.js", mine.as_bytes())
        });
        s.until(LONG, |n| n.by_hand.then_some(())).unwrap();
        writes(&s, &p, &script("five", ""));
        ready(&s);
        goes(&s, |s| assert!(s.back()));
        assert_eq!((p.read("main.js").unwrap(), add(&s)), (mine.into_bytes(), "mine 6".into()));
        // (That had never run on what they have saved till now.)
        goes(&s, |s| assert!(s.back()));
        assert_eq!(add(&s), "one 7");
        // Where it can't be done, for something in its way: it's all as it was, and goes on saving.
        // (One that forgets what they had: with all of that there yet, there's nothing to bring back that anything could be in the way of.)
        writes(&s, &p, &script("six", FORGETS));
        its.theirs();
        assert_eq!(add(&s), "six 1");
        let in_the_way = p.dir.with_extension("undo.new");
        std::fs::create_dir(&in_the_way).unwrap();
        goes(&s, |s| assert!(s.back()));
        assert_eq!(add(&s), "six 1", "(it forgets as it begins)");
        assert!(std::fs::read_to_string(p.saves()).unwrap().contains('1') && !s.now().asked.is_empty(), "and it's said");
        std::fs::remove_dir(&in_the_way).unwrap();
        goes(&s, |s| assert!(s.back()));
        assert_eq!(add(&s), "one 8");
        // Left while it was at it (Pyr was closed, say): what it had written is theirs the next time, and what they had before comes back from it all the same: also when that's
        // been left once more since. (It had written the same file a moment before, so that was one line, "×2", and wasn't on the disk.)
        writes(&s, &p, &script("seven", ""));
        its.theirs();
        assert_eq!(add(&s), "seven 9");
        writes(&s, &p, &script("eight", FORGETS));
        assert_eq!(add(&s), "eight 1");
        assert!(s.now().about.talk.last().unwrap().text.ends_with("×2"));
        let again = || Stage::open(&egui::Context::default(), p.clone(), p.about(), rae(), Place::default());
        drop(s);
        let s = again();
        assert_eq!((add(&s), add(&s)), ("eight 1".into(), "eight 2".into()));
        drop(s);
        let s = again();
        assert_eq!(add(&s), "eight 1");
        let its = Through(Arc::downgrade(&s));
        assert_eq!(its.undone(), 0);
        goes(&s, |s| assert!(s.back()));
        assert_eq!(add(&s), "seven 10");
        // (All they'd had by then is in what they have now, and more: that stays.)
        goes(&s, |s| assert!(s.back()));
        assert_eq!(add(&s), "one 11");
        assert_eq!(its.undone(), 2);
        // They've typed the next wish while it was at this one, and the disk's busy with a start as it listens: each version has the way back from it, with what they had saved.
        writes(&s, &p, &script("nine", FORGETS));
        s.tell("and ten");
        s.disk.does(|| std::thread::sleep(Duration::from_millis(400)));
        assert_eq!(listens(&its, Duration::from_secs(5)).as_deref(), Some("and ten"));
        assert_eq!(add(&s), "nine 1");
        writes(&s, &p, &script("ten", ""));
        its.theirs();
        assert_eq!(add(&s), "ten 2");
        goes(&s, |s| assert!(s.back()));
        assert_eq!(add(&s), "nine 1", "(it forgets as it begins)");
        goes(&s, |s| assert!(s.back()));
        assert_eq!(add(&s), "one 12");
        // They flip a switch while it's at it, and what it wrote begins by forgetting all they had: that comes back with Undo all the same. (It was gone for good.)
        writes(&s, &p, &script("ten and a half", FORGETS));
        s.change(|_| Ok(()));
        s.until(LONG, |n| n.by_hand.then_some(())).unwrap();
        its.theirs();
        assert_eq!(add(&s), "ten and a half 1");
        goes(&s, |s| assert!(s.back()));
        assert_eq!(add(&s), "one 13");
        // With the disk at something for longer than it's waited for, that's said, for nothing to be written; and nothing's kept late, with who knows whose half in it.
        let ways = p.ways_back().len();
        s.disk.does(|| std::thread::sleep(KEEPS + Duration::from_millis(700)));
        assert!(its.before().unwrap_err().to_string().contains("busy") && !s.now().kept);
        s.disk.does({
            let p = p.clone();
            let late = script("late", "");
            move || p.write("main.js", late.as_bytes()).unwrap()
        });
        goes(&s, Stage::start);
        assert_eq!(p.ways_back().len(), ways);
        assert_eq!(add(&s), "late 14");
        s.change({
            let one = script("one", "");
            move |p| p.write("main.js", one.as_bytes())
        });
        s.until(LONG, |n| n.by_hand.then_some(())).unwrap();
        ready(&s);
        // It's done just as what it wrote is being started: that start is one of its tries still, and what they have saved isn't touched before it's been kept.
        assert_eq!(add(&s), "one 15");
        writes(&s, &p, &script("on its way", FORGETS));
        s.disk.does(|| std::thread::sleep(Duration::from_millis(300)));
        s.start();
        its.theirs();
        assert_eq!(add(&s), "on its way 1");
        // (Pressed by the person, and that's noted, once a minute.)
        let noted = || std::fs::read_to_string(p.dir.with_extension("back").join(format!("{}.run.json", p.ways_back().last().unwrap()))).unwrap();
        assert!(noted().contains("\"used\":0"), "{}", noted());
        for _ in 0..3 {
            s.is_used();
        }
        s.until(LONG, |_| noted().contains("\"used\":1").then_some(())).expect("it's noted");
        let (tell, done) = std::sync::mpsc::channel();
        s.disk.does(move || _ = tell.send(()));
        done.recv_timeout(LONG).unwrap();
        assert!(noted().contains("\"used\":1"), "{}", noted());
        goes(&s, |s| assert!(s.back()));
        assert_eq!(add(&s), "one 16");
        // Where what they have saved can't be kept first, for something in its way, it's left alone, and that's said.
        writes(&s, &p, &script("kept out", FORGETS));
        let in_the_way = p.dir.with_extension("back").join(format!("{}.saves", p.ways_back().last().unwrap()));
        std::fs::create_dir_all(in_the_way.join("a")).unwrap();
        its.theirs();
        assert_eq!((add(&s), add(&s)), ("kept out 1".into(), "kept out 2".into()));
        assert!(std::fs::read_to_string(p.saves()).unwrap().contains("16"));
        assert!(s.now().trying.as_ref().unwrap().errors[0].contains("couldn't be kept as it was"), "{:?}", s.now().trying.as_ref().unwrap().errors);
        std::fs::remove_dir_all(&in_the_way).unwrap();
        goes(&s, Stage::run_again);
        assert_eq!((add(&s), s.now().went()), ("kept out 1".into(), Went::Well));
        goes(&s, |s| assert!(s.back()));
        assert_eq!(add(&s), "one 17");
        // What they said is there for the next that listens, where whoever heard it has gone by the time it could be told.
        s.tell("and purple");
        let asked = std::cell::Cell::new(0);
        let here = || {
            asked.set(asked.get() + 1);
            asked.get() < 2
        };
        assert_eq!(its.listen(Duration::from_secs(5), &here), None);
        assert_eq!((s.now().about.unheard.clone(), s.waits()), (vec!["and purple".to_string()], true));
        assert_eq!(listens(&its, Duration::from_secs(5)).as_deref(), Some("and purple"));
        // They've used what it made for a while, and go back a step: what's saved stays as it is, and what was saved back then is theirs to have back too. (Its ten minutes, over at once.)
        writes(&s, &p, &script("twelve", FORGETS));
        its.theirs();
        assert_eq!((add(&s), add(&s)), ("twelve 1".into(), "twelve 2".into()));
        let one = std::fs::read_to_string(p.dir.with_extension("back").join(format!("{}.saves", p.ways_back().last().unwrap()))).unwrap();
        let since = p.dir.with_extension("back").join(format!("{}.run.json", p.ways_back().last().unwrap()));
        std::fs::write(&since, "{\"at\":1,\"used\":10}").unwrap();
        goes(&s, |s| assert!(s.back()));
        assert_eq!((add(&s), s.now().then.is_some()), ("one 3".into(), true));
        goes(&s, |s| assert!(s.saved_then()));
        assert!(std::fs::read_to_string(p.saves()).unwrap() == one && !one.contains('3'), "{one}");
        assert!(s.now().then.is_some(), "and that's to be had back again");
        goes(&s, |s| assert!(s.saved_then()));
        assert_eq!(add(&s), "one 4");
        // With more to come that goes with it, it isn't begun: not till that's there, or somebody wants something of it.
        writes(&s, &p, &script("half of twelve", ""));
        its.more_comes();
        let was = s.now().has_started();
        std::thread::sleep(AN_AIS + Duration::from_millis(200));
        s.step(None);
        {
            let n = s.now();
            assert!(n.has_started() == was && Stage::starting(&n));
        }
        assert_eq!(add(&s), "half of twelve 1");
        // One that's thinking over what it heard here is waited for longer than one that was told in a window of its own.
        writes(&s, &p, &script("eleven", ""));
        for (heard, there) in [(true, true), (false, false)] {
            {
                let mut n = s.now();
                (n.heard, n.asked_at) = (heard, Instant::now().checked_sub(APART + Duration::from_secs(1)));
            }
            s.step(None);
            assert_eq!(s.now().apart, there);
        }
        drop(s);
        let _ = std::fs::remove_dir_all(d);
    }

    /// Of a plugin too: its tries keep nothing, what it draws comes in the names `pyr` has for it, it's as if it were another time if that's asked for, and what it writes in
    /// its console when the window has it do something isn't lost.
    #[test]
    fn an_ai_tries_a_plugin() {
        use door::Studio as _;
        let d = at("tries-plugin");
        let p = pyr_engine::studio::start(&d, Sort::Plugin, "Tries", "Rae").unwrap();
        p.write("plugin.json", br#"{ "name": "Tries", "version": "1.0", "author": "Rae", "uses": ["panel", "saves", "chat"], "panel": "channels" }"#).unwrap();
        p.write("main.js", br#"
            console.log('begun')
            pyr.panel('channels', () => { console.log('drawn'); const d = new Date(pyr.now); return [pyr.dim('It is'), pyr.heading(`${d.getMonth() + 1}/${d.getDate()} ${d.getHours()}:${d.getMinutes()}`), pyr.row(pyr.action('wish', 'Say it'), pyr.toggle('loud', 'Loud', true))] }, { every: 60 })
            pyr.on('wish', () => { pyr.saved.n = (pyr.saved.n || 0) + 1; pyr.say(`wish ${pyr.saved.n}`) })
            pyr.on('midnight', () => { pyr.say('to everyone'); pyr.after(5, 'later') })
        "#).unwrap();
        std::fs::write(p.saves(), "{\"n\":7}").unwrap();
        let s = Stage::open(&egui::Context::default(), p.clone(), p.about(), rae(), Place::default());
        let its = Through(Arc::downgrade(&s));
        let ran = its.run(false);
        assert!(ran.running && ran.log == ["begun"] && ran.errors.is_empty(), "{ran:?}");
        assert_eq!(s.now().went(), Went::Well);
        let what = |v: Value| its.ask_plugin(&v).unwrap();
        let r = what(json!({ "do": "panel", "name": "channels", "now": "2026-12-31 23:59" }));
        assert_eq!(r["draws"], json!([{ "dim": "It is" }, { "heading": "12/31 23:59" }, { "row": [{ "action": "wish", "label": "Say it" }, { "toggle": "loud", "label": "Loud", "on": true }] }]));
        assert_eq!(r["log"][0]["text"], "drawn");
        assert!(its.ask_plugin(&json!({ "do": "panel", "name": "channels", "now": "midnight" })).is_err());
        assert_eq!(what(json!({ "do": "event", "name": "wish" }))["says"], "wish 1", "it begins with nothing of the person's");
        assert_eq!(what(json!({ "do": "event", "name": "wish" }))["says"], "wish 2");
        let r = what(json!({ "do": "timer", "name": "midnight" }));
        assert!(r["says"].is_null() && r["log"][0]["text"].as_str().unwrap().contains("wasn't sent"), "{r}");
        assert_eq!(std::fs::read_to_string(p.saves()).unwrap(), "{\"n\":7}");
        assert_eq!(its.run(true).log, ["begun"]);
        assert_eq!(what(json!({ "do": "event", "name": "wish" }))["says"], "wish 8", "a copy of what they have");
        assert_eq!((std::fs::read_to_string(p.saves()).unwrap(), its.news()), ("{\"n\":7}".to_string(), News::default()));
        // What the window's had it do is told as well; and what an AI's had it do is there for the window to show.
        s.noted(&Ok(Response { log: vec![crate::plugins::addon::LogLine { kind: "log".into(), text: "from the window".into() }], error: Some("and wrong".into()), ..Default::default() }), true);
        assert_eq!((its.news(), its.news()), (News { errors: vec!["and wrong".into()], log: vec!["from the window".into()], ..Default::default() }, News::default()));
        assert_eq!(s.now.lock().tries.iter().map(|t| t.0).collect::<Vec<_>>(), [From::Box]);
        assert_eq!(s.now().went(), Went::Wrong);
        // Theirs again: with what they had. (Half a minute for it: it writes what they had to the disk, and beside a build it failed at five seconds.)
        its.theirs();
        s.until(Duration::from_secs(30), |n| (!Stage::starting(n)).then_some(())).unwrap();
        // (Asked in that moment, it's no try: another AI had listened between this one's being put apart and its question.)
        assert!(its.ask_plugin(&json!({ "do": "event", "name": "wish" })).unwrap_err().to_string().contains("still starting"));
        let addon = s.now.lock().trying.as_ref().unwrap().addon.clone().unwrap();
        let r = addon.ask(Request::Did { id: "wish".into(), value: Value::Null, values: json!({}) }, Place::default()).recv_timeout(Duration::from_secs(30)).unwrap().unwrap();
        assert_eq!(r.say.as_deref(), Some("wish 8"));
        // Where its panel is it needn't be told twice.
        p.write("plugin.json", br#"{ "name": "Tries", "version": "1.0", "uses": ["panel"] }"#).unwrap();
        p.write("main.js", b"pyr.panel('window', () => [])").unwrap();
        assert!(its.run(false).running);
        let (went, m) = { let n = s.now(); (n.went(), n.manifest.clone()) };
        assert_eq!((went, m.panel.as_str()), (Went::Well, "window"));
        assert_eq!(serde_json::from_slice::<Manifest>(&p.read("plugin.json").unwrap()).unwrap(), m);
        // One that asks for what it doesn't say it uses doesn't start: it isn't said to be all there, nor sent to anybody.
        p.write("main.js", b"pyr.button('x', { icon: 'plus', tip: 'y' }, () => [])").unwrap();
        assert!(!its.run(false).running);
        assert_eq!(s.now().went(), Went::Not);
        drop((addon, s));
        let _ = std::fs::remove_dir_all(d);
    }

    /// Where main.js makes its panel is written in plugin.json, and nothing else in that is touched.
    #[test]
    fn its_panel_is_said_to_be_where_its_made() {
        let at = |text: &str, panels: &[&str]| panel_as_made(text, &serde_json::from_str(text).unwrap(), &panels.iter().map(|p| p.to_string()).collect::<Vec<_>>());
        let was = "{\n  \"name\": \"A\",  \"uses\": [\"panel\"],\n  \"version\": \"1.0\"\n}\n";
        assert_eq!(at(was, &["channels"]).unwrap(), was.replace("\"1.0\"\n}", "\"1.0\",\n  \"panel\": \"channels\"\n}"));
        let says = "{ \"uses\": [\"panel\", \"chat\"], \"panel\" : \"side\", \"name\": \"A\" }";
        assert_eq!(at(says, &["window", "channels"]).unwrap(), says.replace("\"side\"", "\"window\""));
        let empty = "{ \"name\": \"panel\", \"panel\": \"\", \"uses\": [\"panel\"] }";
        assert_eq!(at(empty, &["channels"]).unwrap(), empty.replace("\"\"", "\"channels\""));
        for (text, panels) in [(was, &["side"][..]), (was, &[]), (says, &["window", "side"]), ("{ \"name\": \"A\" }", &["channels"])] {
            assert_eq!(at(text, panels), None);
        }
    }

    #[test]
    fn a_moment_is_read_however_its_written() {
        let ms = |s: &str| moment(&json!(s)).ok();
        assert_eq!(ms("2026-12-31T23:59:50Z"), Some(1_798_761_590_000));
        assert_eq!(moment(&json!(1_798_761_590_000i64)).ok(), Some(1_798_761_590_000));
        assert!(ms("2026-12-31 23:59:50").is_some() && ms("2026-12-31 23:59:50") == ms("2026-12-31T23:59:50") && ms("2026-12-31 23:59").unwrap() + 50_000 == ms("2026-12-31 23:59:50").unwrap());
        assert_eq!(ms("2027-01-01").unwrap(), ms("2026-12-31 23:59:50").unwrap() + 10_000);
        assert!(ms("midnight").is_none() && ms("").is_none());
    }

    #[test]
    fn a_made_up_name_takes_nobodys_place() {
        let there = ["Muller.png", "Muller-2.png", "README"];
        let free = |n: &str| free_name(n, |n| there.contains(&n));
        assert_eq!((free("Muller.png"), free("cover.png"), free("README")), ("Muller-3.png".into(), "cover.png".into(), "README-2".into()));
    }
}
