//! The project that's open in the Studio, running: what the window draws, and what an AI that's been let in works on
//! (`pyr_engine::studio::door`). The two are on threads of their own; what they share is here.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow, bail};
use eframe::egui::{self, Vec2, vec2};
use parking_lot::{Condvar, Mutex, MutexGuard};
use pyr_engine::studio::door::{self, News, Picture, Ran, Said};
use pyr_engine::studio::{About, Line, Looked, Project, Sort, Who};
use pyr_proto::made::{Manifest, can_of};
use serde_json::{Value, json};

use super::disk::Disk;
use super::running::{self, Around, Asked, Running};
use crate::plugins::addon::{AddOn, AddonInfo, Code, Place, Request, Response};

/// A file that's just changed may be the first of a few: it runs again once nothing has changed for this long.
const SETTLED: Duration = Duration::from_millis(350);
/// And with an AI at it, that writes one after another: eight files were eight beginnings, before the person's eyes.
const AN_AIS: Duration = Duration::from_millis(1200);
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

/// What's said to whoever makes a plugin whose panel isn't where its plugin.json says it is: its card in the Library would show
/// it somewhere it isn't.
fn elsewhere(m: &Manifest, panels: &[String]) -> Option<String> {
    let says = if m.panel.is_empty() { "side" } else { m.panel.as_str() };
    let has = panels.first().filter(|_| m.uses("panel") && !panels.iter().any(|p| p == says))?;
    Some(format!("plugin.json says its panel is at \"{says}\", and main.js makes one for \"{has}\": make them the same."))
}

/// A plugin that's running in the Studio, and what it's said there.
pub struct Trying {
    pub addon: Option<Arc<AddOn>>,
    pub info: AddonInfo,
    pub errors: Vec<String>,
    pub log: Vec<String>,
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
    /// What it goes by between those who play it together: another name each time something in it has changed, so only the
    /// same ones speak to each other.
    pub plays: Option<String>,
    pub trying: Option<Trying>,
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
    /// It's run with nothing saved, for an AI that's trying things out: nothing the person has saved is touched.
    pub apart: bool,
    /// Which start this is, and which it last came to: while they differ, it's on its way.
    starts: u64,
    started: u64,
    /// There's a way back from what an AI last did; and one on again, once that's been gone.
    pub can_go_back: bool,
    pub can_go_on: bool,
    /// As it was before what an AI's at now has been kept; and when one last changed something.
    kept: bool,
    did: Option<Instant>,
    around: Around,
    place: Place,
    /// How big the window has it.
    size: Vec2,
    /// Counted up with everything the window should look at anew (the code it shows, say).
    pub turn: u64,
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
                plays: None,
                trying: None,
                asked: Vec::new(),
                ask: None,
                ask_shown: None,
                answer: None,
                changed: None,
                settles: SETTLED,
                apart: false,
                starts: 0,
                started: 0,
                can_go_back: false,
                can_go_on: false,
                kept: false,
                did: None,
                around,
                place,
                size: UNSEEN,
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
        n.started != n.starts || n.changed.is_some()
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

    /// Runs it from the start, as its files are now: they're read and looked over, and a script begun, on the thread for
    /// that, and the window has it once it's there.
    fn start(self: &Arc<Self>) {
        let (project, turn) = {
            let mut n = self.now.lock();
            n.changed = None;
            n.starts += 1;
            (n.project.clone(), n.starts)
        };
        let me = Arc::downgrade(self);
        self.disk.does(move || {
            let Some(s) = me.upgrade().filter(|s| s.now.lock().starts == turn) else { return };
            let mut project = project;
            project.again();
            let looked = project.look();
            let its = project.files().unwrap_or_default();
            let files = project.most_of_it();
            let (can_go_back, can_go_on) = (!project.ways_back().is_empty(), project.can_go_on());
            let trying = (project.sort == Sort::Plugin).then(|| {
                let source = files.iter().find(|(p, _)| p == "main.js").map(|(_, b)| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
                let ctx = s.ctx.clone();
                let m: Manifest = files.iter().find(|(p, _)| p == project.sort.manifest()).and_then(|(_, b)| serde_json::from_slice(b).ok()).unwrap_or_default();
                let code = Code::Script { name: project.name.clone(), file: "main.js".into(), source, uses: m.uses.clone() };
                match AddOn::run(&project.id, code, Some(s.saves.clone()), Arc::new(move || ctx.request_repaint())) {
                    Ok(a) => {
                        let log = a.first().unwrap_or_default().log.into_iter().map(|l| l.text).collect();
                        Trying { errors: elsewhere(&m, &a.info.panels).into_iter().collect(), info: a.info.clone(), addon: Some(Arc::new(a)), log }
                    }
                    Err(e) => Trying { addon: None, info: AddonInfo::default(), errors: vec![e], log: Vec::new() },
                }
            });
            let saved = running::saved(&s.saves);
            let manifest: Manifest = files.iter().find(|(p, _)| p == project.sort.manifest()).and_then(|(_, b)| serde_json::from_slice(b).ok()).unwrap_or_default();
            let plays = (project.sort == Sort::App).then(|| running::goes_by(&manifest.name, &files));
            let mut n = s.now.lock();
            n.manifest = manifest.clone();
            n.icon = files.iter().find(|(p, _)| !p.is_empty() && *p == manifest.icon).map(|(_, b)| (pyr_proto::release::sha256_hex(b)[..16].to_string(), Arc::new(b.clone())));
            if project.sort == Sort::App {
                let n = &mut *n;
                match &mut n.running {
                    // (Tried apart, it begins with nothing each time: not with what it saved as it was tried before.)
                    Some(r) if r.keeps() && !n.apart => r.anew(&s.ctx, &files, manifest),
                    its => {
                        // (What the person's own has yet to save is saved, and it's there once it's theirs again.)
                        if let Some(r) = its.take() {
                            r.close();
                        }
                        let saves = (!n.apart).then(|| (s.saves.clone(), saved));
                        *its = Some(Running::start(&s.ctx, &files, manifest, n.around.clone(), saves, s.disk.clone(), n.size));
                    }
                }
            }
            (n.project, n.looked, n.files, n.trying, n.can_go_back, n.can_go_on, n.plays) = (project, looked, its, trying, can_go_back, can_go_on, plays);
            n.started = turn;
            n.turn += 1;
            drop(n);
            s.ctx.request_repaint();
        });
    }

    /// Each frame (and whenever an AI waits for something of it): what it's said is taken in, and it runs again once what
    /// changed has settled.
    pub fn step(self: &Arc<Self>, around: Option<(Around, Place)>) {
        let mut n = self.now.lock();
        if let Some((a, p)) = around {
            if let Some(r) = &mut n.running {
                r.around(a.clone());
            }
            (n.around, n.place) = (a, p);
        }
        if let Some(r) = &mut n.running {
            let asked = r.step();
            n.asked.extend(asked);
        }
        match n.changed {
            Some(t) if t.elapsed() >= n.settles => {
                drop(n);
                self.start();
            }
            Some(t) => self.ctx.request_repaint_after(n.settles - t.elapsed().min(n.settles)),
            None => {}
        }
    }

    /// Something for the thread its files are written on, after whatever's to be written already.
    pub fn on_disk(&self, what: impl FnOnce() + Send + 'static) {
        self.disk.does(what);
    }

    /// Does something with its files on the thread for the disk, and runs it again. What went wrong is said in the window (and then there's nothing to run again:
    /// what's in the editor isn't read over by what's still on the disk).
    pub fn change(self: &Arc<Self>, what: impl FnOnce(&Project) -> Result<()> + Send + 'static) {
        let (p, me) = (self.now.lock().project.clone(), self.clone());
        self.disk.does(move || match what(&p) {
            Ok(()) => me.touch(),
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
                Ok(()) => " Undo, under Say it, has it back.",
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

    /// Something changed in it, by the person's hand: it runs again in a moment.
    pub fn touch(&self) {
        let mut n = self.now.lock();
        (n.changed, n.settles, n.apart) = (Some(Instant::now()), SETTLED, false);
        n.turn += 1;
        self.ctx.request_repaint_after(SETTLED);
    }

    pub fn run_again(self: &Arc<Self>) {
        self.now.lock().apart = false;
        self.start();
        self.ctx.request_repaint();
    }

    fn line(&self, n: &mut Now, who: Who, text: String) {
        // (The same thing done again and again is one line, and says how often.)
        if let Some(last) = n.about.talk.last_mut().filter(|l| who == Who::Did && l.who == Who::Did) {
            let (what, times) = last.text.rsplit_once(" ×").and_then(|(w, t)| Some((w.to_string(), t.parse::<u32>().ok()?))).unwrap_or((last.text.clone(), 1));
            if what == text {
                last.text = format!("{text} ×{}", times + 1);
                last.at = pyr_proto::now_ms();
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
            self.change_manifest(move |m| {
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
            });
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
        self.change(move |p| {
            let its = p.sort.manifest();
            let mut m: Manifest = serde_json::from_slice(&p.read(its)?).map_err(|e| anyhow!("{its} can't be read: {e}"))?;
            what(&mut m);
            p.write(its, (serde_json::to_string_pretty(&m)? + "\n").as_bytes())
        });
    }

    /// Goes back to how it was before the last thing an AI was asked for.
    pub fn back(self: &Arc<Self>) {
        let me = self.clone();
        self.change(move |p| {
            if p.back()? {
                me.line(&mut me.now.lock(), Who::Did, "Went back a step".into());
            }
            Ok(())
        });
    }

    /// As it was before that, again.
    pub fn on(self: &Arc<Self>) {
        let me = self.clone();
        self.change(move |p| {
            if p.on()? {
                me.line(&mut me.now.lock(), Who::Did, "Put it back".into());
            }
            Ok(())
        });
    }

    /// Has a plugin do something, on whichever thread asks, and waits for its answer.
    fn ask_script(&self, request: Request) -> Result<Response> {
        let (addon, place) = {
            let n = self.now.lock();
            let t = n.trying.as_ref().ok_or_else(|| anyhow!("It isn't a plugin."))?;
            (t.addon.clone().ok_or_else(|| anyhow!("It didn't start: {}", t.errors.join(" ")))?, n.place.clone())
        };
        let r = addon.ask(request, place).recv_timeout(Duration::from_secs(8)).map_err(|_| anyhow!("It didn't answer."))?.map_err(|e| anyhow!("{e}"));
        let mut n = self.now.lock();
        if let Some(t) = &mut n.trying {
            match &r {
                Ok(r) => {
                    t.log.extend(r.log.iter().map(|l| l.text.clone()));
                    if let Some(e) = &r.error {
                        let at = r.at.as_deref().and_then(|w| w.lines().find_map(|l| crate::plugins::addon::place_in(l, "main.js")));
                        t.errors.push(at.map_or(e.clone(), |at| format!("{e} ({at})")));
                    }
                }
                Err(e) => t.errors.push(e.to_string()),
            }
            let (e, l) = (t.errors.len().saturating_sub(100), t.log.len().saturating_sub(200));
            t.errors.drain(..e);
            t.log.drain(..l);
        }
        r
    }

    /// Waits till `f` says it's come to something (the app is stepped meanwhile), `most` at the longest.
    fn until<T>(self: &Arc<Self>, most: Duration, mut f: impl FnMut(&mut Now) -> Option<T>) -> Option<T> {
        let t = Instant::now();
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
}

/// What a plugin answered, as an AI's told of it.
fn told(r: &Response) -> Value {
    json!({
        "says": r.say, "error": r.error, "where": r.at, "log": r.log, "toasts": r.toasts, "pings": r.pings.iter().map(|p| &p.text).collect::<Vec<_>>(),
        "timers": r.timers, "holds_the_ping": r.hold, "closes": r.close, "opens": r.open, "draws": r.panel.as_ref().map(|p| format!("{:?}", p.widgets)),
    })
}

impl door::Studio for Through {
    fn open(&self) -> Option<Project> {
        self.0.upgrade().map(|s| s.now.lock().project.clone())
    }

    /// (One that's told what to do in a window of its own never listens here, and what it did couldn't be undone. An outside reader, Dec 26.)
    fn before(&self) {
        let Ok(s) = self.stage() else { return };
        let p = {
            let mut n = s.now.lock();
            if n.kept && n.did.is_none_or(|t| t.elapsed() < ANOTHER) {
                return;
            }
            n.kept = true;
            n.project.clone()
        };
        if let Err(e) = p.keep() {
            tracing::warn!("the Studio couldn't keep a way back: {e:#}");
        }
    }

    fn changed(&self, did: &str) {
        let Ok(s) = self.stage() else { return };
        let mut n = s.now.lock();
        (n.changed, n.did, n.settles) = (Some(Instant::now()), Some(Instant::now()), AN_AIS);
        s.line(&mut n, Who::Did, did.to_string());
        n.turn += 1;
        s.ctx.request_repaint_after(AN_AIS);
    }

    fn news(&self) -> News {
        let Ok(s) = self.stage() else { return News::default() };
        // (What its page has said by now.)
        s.step(None);
        let said = !s.words.lock().is_empty();
        let (errors, log, in_use) = s.now.lock().running.as_mut().map(Running::news).unwrap_or_default();
        News { errors, log, said, in_use }
    }

    fn run(&self, apart: bool) -> Ran {
        let Ok(s) = self.stage() else { return Ran::default() };
        s.now.lock().apart = apart;
        s.start();
        let ran = s.until(Duration::from_secs(14), |n| match (&n.running, &n.trying) {
            _ if Stage::starting(n) => None,
            (Some(r), _) => r.settled().then(|| r.ran()),
            (_, Some(t)) => Some(Ran { running: t.addon.is_some(), errors: t.errors.clone(), log: t.log.clone(), busy: false }),
            _ => Some(Ran::default()),
        })
        .unwrap_or_else(|| {
            // (With what's known of why: a loop that never ends is found out on the way, and was told to nobody.)
            s.now.lock().running.as_ref().map(Running::ran).unwrap_or_default()
        });
        // (That's all of it told.)
        _ = s.now.lock().running.as_mut().map(Running::news);
        ran
    }

    fn look(&self, size: Option<(u32, u32)>) -> Result<Picture> {
        let s = self.stage()?;
        if s.now.lock().project.sort != Sort::App {
            bail!("Only an app has a picture: try a plugin with studio_try.");
        }
        // (What was written a moment ago is to be in it.)
        let there = s.until(Duration::from_secs(14), |n| (!Stage::starting(n) && n.running.as_ref().is_some_and(Running::settled)).then_some(()));
        let ran = s.now.lock().running.as_ref().map(Running::ran).unwrap_or_default();
        if there.is_none() || !ran.running {
            bail!("Its page hasn't come to its end, so there's nothing of it to see: {}", if ran.errors.is_empty() { "it's still loading".to_string() } else { ran.errors.join(" ") });
        }
        // (With its page off the window nothing's drawn of it, and the last there is may be from long ago. It's drawn for this: one that comes now, or, if nothing's
        // moved in it for a moment, the last.)
        let before = {
            let mut n = s.now.lock();
            let r = n.running.as_mut().ok_or_else(|| anyhow!("It isn't running."))?;
            r.as_big(size);
            r.looked_at(true)
        };
        if let Some((w, h)) = size {
            // (In another size it has itself to lay out first, and that may take it a few pictures.)
            s.until(Duration::from_secs(3), |n| n.running.as_ref().is_none_or(|r| r.pixels().is_some_and(|(z, _)| z == [w, h])).then_some(()));
            s.until(Duration::from_millis(300), |_| None::<()>);
        } else {
            s.until(Duration::from_millis(700), |n| n.running.as_ref().is_none_or(|r| r.pictures() > before).then_some(()));
        }
        let (picture, wrong) = {
            let mut n = s.now.lock();
            let r = n.running.as_mut().ok_or_else(|| anyhow!("It isn't running."))?;
            r.looked_at(false);
            let its = r.pixels();
            r.as_big(None);
            (its, r.ran().errors)
        };
        // (Made into a file once the window can have what it waits for again.)
        picture.and_then(|(size, pixels)| running::png(size, &pixels)).ok_or_else(|| anyhow!("There's no picture of it yet: {}", wrong.join(" ")))
    }

    fn press(&self, x: i32, y: i32, after: Duration) -> Result<()> {
        let s = self.stage()?;
        s.now.lock().running.as_mut().ok_or_else(|| anyhow!("It isn't an app that's running."))?.press(x, y);
        s.until(after, |_| None::<()>);
        Ok(())
    }

    fn keys(&self, what: &str, after: Duration) -> Result<()> {
        let s = self.stage()?;
        s.now.lock().running.as_mut().ok_or_else(|| anyhow!("It isn't an app that's running."))?.type_keys(what);
        s.until(after, |_| None::<()>);
        Ok(())
    }

    fn ask_plugin(&self, what: &Value) -> Result<Value> {
        let s = self.stage()?;
        s.until(Duration::from_secs(5), |n| (!Stage::starting(n)).then_some(()));
        let word = |k: &str| what.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let r = match word("do").as_str() {
            "command" => Request::Command { name: word("name").trim_start_matches('/').to_lowercase(), args: word("args") },
            "button" => Request::Button { id: word("name") },
            "menu" => Request::Menu { id: word("name"), message: what.get("message").cloned().unwrap_or_else(|| json!({ "id": 1, "from": "Mara", "text": "Game night on Friday?", "at": pyr_proto::now_ms() })) },
            "panel" => Request::PanelAt { at: Some(word("name")).filter(|w| !w.is_empty()).unwrap_or_else(|| "side".into()) },
            "event" => Request::Did { id: word("name"), value: what.get("value").cloned().unwrap_or(Value::Null), values: what.get("values").cloned().unwrap_or_else(|| json!({})) },
            "timer" => Request::Timer { id: word("name"), carry: what.get("carry").cloned().unwrap_or(Value::Null) },
            "ping" => Request::Ping { ping: what.get("ping").cloned().unwrap_or_else(|| json!({ "from": "Mara", "server": "Campfire", "channel": "general", "mention": false })) },
            other => bail!("`do` is command, button, menu, panel, event, timer or ping, not {other:?}."),
        };
        Ok(told(&s.ask_script(r)?))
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
        // (What it was at is done, and the app's the person's again.)
        if let Ok(s) = self.stage() {
            let apart = {
                let mut n = s.now.lock();
                n.kept = false;
                std::mem::take(&mut n.apart)
            };
            if apart {
                s.start();
            }
        }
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
                        (n.kept, n.did) = (true, None);
                        n.project.clone()
                    };
                    // (As it is now, to come back to.)
                    if let Err(e) = p.keep() {
                        tracing::warn!("the Studio couldn't keep a way back: {e:#}");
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
            door::Studio::before(&its);
            p.write("skin.json", text.as_bytes()).unwrap();
            door::Studio::changed(&its, "Changed skin.json");
        };
        writes("{ \"a\": 1 }");
        writes("{ \"a\": 2 }");
        assert_eq!(p.ways_back().len(), 1, "one step for all it did");
        assert!(p.back().unwrap());
        assert_eq!(p.read("skin.json").unwrap(), was);
        // Told something here, there's a way back to how it was then; and what it does after that, once it's listened again, has another.
        s.tell("make it blue");
        assert_eq!(door::Studio::listen(&its, Duration::from_secs(5), &|| true).as_deref(), Some("make it blue"));
        let n = p.ways_back().len();
        writes("{ \"a\": 3 }");
        assert_eq!(p.ways_back().len(), n);
        assert_eq!(door::Studio::listen(&its, Duration::from_millis(20), &|| true), None);
        writes("{ \"a\": 4 }");
        assert!(p.back().unwrap());
        assert_eq!(p.read("skin.json").unwrap(), b"{ \"a\": 3 }");
        drop(s);
        let _ = std::fs::remove_dir_all(d);
    }

    /// An AI tries what it's made: in another size than the person has it in, with nothing the person has saved touched, and told what goes wrong in it and what it writes
    /// after it's begun, once. Listened to again, the person has it as they had it.
    #[test]
    fn an_ai_tries_what_it_made() {
        use door::Studio as _;
        if !crate::webview::can() {
            println!("no web view here: not tried");
            return;
        }
        let d = std::env::temp_dir().join(format!("pyr-stage-tries-{}-{}", std::process::id(), pyr_proto::now_ms()));
        std::fs::create_dir_all(&d).unwrap();
        let p = pyr_engine::studio::start(&d, Sort::App, "Tries", "Rae").unwrap();
        p.write("index.html", br#"<!doctype html><body style="margin:0;background:#123"><script>
            pyr.saved.n = (pyr.saved.n || 0) + 1
            console.log(`time ${pyr.saved.n}`)
            addEventListener('resize', () => console.log(`${innerWidth} x ${innerHeight}`))
            addEventListener('keydown', e => { if (e.key === 'b') throw new Error('b went wrong'); console.log('key ' + e.key) })
        </script>"#).unwrap();
        let around = Around { me: running::Person { id: "a".into(), name: "Rae".into(), talking: false, host: true }, call: Vec::new(), theme: Vec::new() };
        let s = Stage::open(&egui::Context::default(), p.clone(), p.about(), around, Place::default());
        s.sized(vec2(300.0, 200.0));
        let its = Through(Arc::downgrade(&s));
        let ran = its.run(false);
        assert!(ran.running && !ran.busy && ran.log == ["time 1"], "{ran:?}");
        assert_eq!(its.news(), News::default(), "it's been told all of that");
        s.until(Duration::from_secs(5), |_| std::fs::read_to_string(&s.saves).is_ok_and(|t| t.contains("\"n\":1")).then_some(())).expect("it's saved");
        let big = its.look(Some((640, 400))).unwrap();
        assert_eq!((big.w, big.h), (640, 400));
        assert!(its.news().log.contains(&"640 x 400".to_string()));
        let as_it_was = |n: &mut Now| n.running.as_ref().and_then(|r| r.pixels()).filter(|(z, _)| z[0] < 640).map(|_| ());
        s.until(Duration::from_secs(5), as_it_was).expect("it's as big again as the person has it");
        its.keys("a b", Duration::from_millis(350)).unwrap();
        let n = its.news();
        assert!(n.errors.len() == 1 && n.errors[0].contains("b went wrong") && n.log.contains(&"key a".to_string()) && !n.in_use, "{n:?}");
        assert_eq!(its.news(), News::default());
        // Apart: nothing's saved as it begins, each time, and nothing it saves is kept.
        for _ in 0..2 {
            assert_eq!(its.run(true).log, ["time 1"]);
        }
        assert!(s.now.lock().apart);
        // One that never comes to its end is still at it, and what's known of why is said.
        p.write("index.html", b"<!doctype html><script>console.log('so far'); while (true) {}</script>").unwrap();
        let ran = its.run(true);
        assert!(!ran.running && ran.busy && ran.errors.iter().any(|e| e.contains("a loop")), "{ran:?}");
        assert!(its.look(None).err().is_some_and(|e| e.to_string().contains("hasn't come to its end")));
        // The person's again.
        p.write("index.html", b"<!doctype html><script>pyr.saved.n = (pyr.saved.n || 0) + 1; console.log(`time ${pyr.saved.n}`)</script>").unwrap();
        s.tell("nice");
        assert_eq!(door::Studio::listen(&its, Duration::from_secs(5), &|| true).as_deref(), Some("nice"));
        s.until(Duration::from_secs(14), |n| n.running.as_ref().filter(|r| r.ran().log == ["time 2"]).map(|_| ())).expect("it has what was theirs");
        drop(s);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_made_up_name_takes_nobodys_place() {
        let there = ["Muller.png", "Muller-2.png", "README"];
        let free = |n: &str| free_name(n, |n| there.contains(&n));
        assert_eq!((free("Muller.png"), free("cover.png"), free("README")), ("Muller-3.png".into(), "cover.png".into(), "README-2".into()));
    }
}
