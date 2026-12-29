//! How an AI is let into the Studio: a door on this PC alone, open only while the person has a project open there and has said
//! that one may come in. Pyr's connector (`pyr-mcp`, which their AI starts) finds it by a file in Pyr's settings folder, with
//! the port and a word that's made up anew each time, and stays on the line: that's the light in the Studio.
//!
//! What's asked comes as a line of JSON and is answered with one. All of it is done here, by Pyr, to the project that's open
//! and to nothing else: there's no way to name another, and a file's name can't lead out of it (`studio::Project`). What it
//! may use (`uses`: the internet, writing as the person...) an AI can't give it by itself: that's asked for, and it's the
//! person who says yes.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use parking_lot::Mutex;
use pyr_proto::b64;
use pyr_proto::made::{self, Manifest};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Looked, Project, Sort, Who};

/// The longest line there is: a picture for the project, in letters.
const LONGEST: u64 = 8 << 20;
/// As many on the line at once.
const MOST: usize = 8;
/// The longest anything's waited for in one go: an AI's own patience with a tool is a minute at least.
pub const LISTEN: Duration = Duration::from_secs(45);

/// Where the door is, for the connector.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Where {
    pub port: u16,
    pub word: String,
    /// The Pyr that opened it, by its process.
    pub pid: u32,
}

pub fn file(config: &Path) -> PathBuf {
    // (No project's called that: their names begin with a letter or a number.)
    super::dir(config).join("_door.json")
}

/// What the running app or plugin said lately.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Ran {
    pub running: bool,
    pub errors: Vec<String>,
    pub log: Vec<String>,
    /// Its page hadn't come to its end in all the time there was: it's at something yet, or stuck in it.
    pub busy: bool,
}

/// What there is to tell an AI that it hasn't been told: it's at its files for minutes, with the person at the app meanwhile.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct News {
    /// What's gone wrong in the app since, and what it's written in its console.
    pub errors: Vec<String>,
    pub log: Vec<String>,
    /// The person has said something that nobody's heard yet.
    pub said: bool,
    /// They did something in the app a moment ago: whatever's written now begins it again under their hands.
    pub in_use: bool,
    /// They've pressed Undo, or "Put it back": its files aren't as an AI left them. (It wrote them as it remembered them, and all that had been undone was back.)
    pub undone: bool,
}

/// The window a skin's shown in, for one that's this wide and high: no smaller than Pyr's own can be, and no bigger than any is.
pub fn a_window((w, h): (u32, u32)) -> (u32, u32) {
    (w.clamp(360, 8192), h.clamp(300, 8192))
}

/// The most a drawing may come to, in an app or a plugin: that's as much as a page can hand over.
pub const DRAWN: usize = 2_200_000;

/// A picture of the app as it is now (PNG).
pub struct Picture {
    pub png: Vec<u8>,
    pub w: u32,
    pub h: u32,
    /// How long after the first of them (ms).
    pub at: u64,
    /// How many of these pixels one of the page's own is: a screen's at 150% more often than not.
    pub scale: f32,
    /// Whose screen it's of: a pretend friend's, by their name (empty: the person's own).
    pub of: String,
}

/// What a page reads, as text, and how many sounds it's begun since that was last asked.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Reads {
    /// Whose (as [`Picture::of`]).
    pub of: String,
    pub text: String,
    pub sounds: u32,
}

/// As many of them at once.
pub const PICTURES: u32 = 6;
/// As many places it's taken through in one go, held down.
pub const PATH: usize = 200;

/// Somebody who has the app open that's being made: the person, or a pretend friend.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Friend {
    pub name: String,
    /// They've had it open longest: it asks them.
    pub host: bool,
    /// They're only in the call: it isn't played together, so they have no page of it.
    pub in_call: bool,
}

/// It's another project that was meant.
#[derive(Debug)]
struct Another(String);

impl std::fmt::Display for Another {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Another {}

/// What came of asking the person whether it may use something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    Yes,
    No,
    /// Nothing yet.
    Waiting,
}

/// The Studio, with a project open: what an AI asks for that isn't a file.
pub trait Studio: Send + Sync {
    /// The project that's open (none: nothing's open any more).
    fn open(&self) -> Option<Project>;
    /// An AI's about to change a file of it: as it is now can be come back to, if nothing's been kept for what it's at. Where it can't be, nothing's to be changed.
    fn before(&self) -> Result<()> {
        Ok(())
    }
    /// A file of it changed: run it again.
    fn changed(&self, did: &str);
    /// There's more to come that goes with it: it isn't to run again before that's there, or before it's to be tried.
    fn more_comes(&self) {}
    /// Runs it again, and says how that went after a moment. An AI's tries are apart from what the person has: it starts with nothing saved (`saved`: with a copy of what they
    /// have saved), and nothing it saves is kept. It's the person's again once they're listened to, or the AI's done, or gone.
    fn run(&self, saved: bool) -> Ran;
    /// Sees to it that what's tried now is tried apart. True: it had to be started for that, just now.
    fn tries(&self) -> bool {
        false
    }
    /// Whoever was at work on it is done with it, or gone: it's the person's again.
    fn theirs(&self) {}
    /// Whether what they say of it, as it is, is all right: what's to be put right, and what's worth a look.
    fn looked(&self, p: &Project) -> Looked {
        p.look()
    }
    /// A drawing written as SVG, made into the picture that `path` says it is. (`long`: how many pixels its longer side has.)
    fn draws(&self, _svg: &str, _path: &str, _long: Option<u32>) -> Result<Vec<u8>> {
        bail!("This Pyr can't draw.")
    }
    /// The project's before the person now, on their screen.
    fn seen(&self) -> bool {
        true
    }
    /// Of a skin, whether all of Pyr is to wear it.
    fn wears(&self) -> bool {
        true
    }
    /// How often the person has gone back a step, or on, so far.
    fn undone(&self) -> u64 {
        0
    }
    /// How wide and high the person's window is (points).
    fn window(&self) -> Option<(u32, u32)> {
        None
    }
    /// A part of a skin's picture, nearer: from where, how wide and how high, in that picture's dots (`size`: which it had).
    fn near(&self, _size: Option<(u32, u32)>, _part: [f32; 4]) -> Result<Picture> {
        bail!("Only a skin can be looked at nearer. An app can be looked at in another size, `width` and `height`.")
    }
    /// So many pictures of it, one after another. (`size`: as it is that wide and high, and not as the person has it. `whose`: as a pretend friend has it, by their name; or "all", of
    /// each of them at the same moment.)
    fn look(&self, size: Option<(u32, u32)>, many: u32, every: Duration, whose: Option<&str>) -> Result<Vec<Picture>>;
    /// Presses it where the first of these is; with more of them, it's held and taken through them, and let go at the last. (`after`: how long it's given to do something with it.
    /// `whose`: in a pretend friend's.)
    fn press(&self, at: &[(i32, i32)], after: Duration, whose: Option<&str>) -> Result<()>;
    /// Presses keys by their names. True: they weren't names of any, so it's been typed as the words it is.
    fn keys(&self, what: &str, after: Duration, whose: Option<&str>) -> Result<bool>;
    /// Types words, whatever they are.
    fn types(&self, text: &str, after: Duration, whose: Option<&str>) -> Result<()>;
    /// What's under a place of its picture, as whoever looks at it would call it: `button "Start"`. (None: it doesn't say.)
    fn whats_at(&self, _at: (i32, i32), _whose: Option<&str>) -> Option<String> {
        None
    }
    /// Where something is in its picture, by what's written on it, and what it is.
    fn finds(&self, _words: &str, _whose: Option<&str>) -> Result<((i32, i32), String)> {
        bail!("Give `x` and `y`, by a picture of it.")
    }
    /// What it reads now. (`whose` as in `look`. None: it isn't a page, or doesn't say.)
    fn reads(&self, _whose: Option<&str>) -> Vec<Reads> {
        Vec::new()
    }
    /// So many pretend friends have the app open too, each on a page of their own (none said: as many as there are); one of them goes (`leaves`); and one of them, or the person,
    /// closes it and opens it again (`back`). Who has it open then, the person first.
    fn friends(&self, _many: Option<u32>, _leaves: Option<&str>, _back: Option<&str>) -> Result<Vec<Friend>> {
        bail!("There are no pretend friends here.")
    }
    /// What the person has said that nobody's heard yet.
    fn unheard(&self) -> Vec<String> {
        Vec::new()
    }
    /// The pretend friends there are, by their names.
    fn pretend(&self) -> Vec<String> {
        Vec::new()
    }
    /// What there is that hasn't been told yet. It's told once.
    fn news(&self) -> News {
        News::default()
    }
    /// Has a plugin do something, as Pyr would: its answer, and nothing sent anywhere.
    fn ask_plugin(&self, what: &Value) -> Result<Value>;
    /// A line of the AI's own in the Studio's chat.
    fn say(&self, text: &str);
    /// What the person says next, if it comes in that time.
    /// (`here`: whether whoever listens is still on the line. Nothing's taken for them if they aren't.)
    fn listen(&self, most: Duration, here: &dyn Fn() -> bool) -> Option<String>;
    /// `who` (the AI that asks) asks the person whether it may use these.
    fn may_use(&self, who: &str, uses: &[String], sites: &[String], why: &str, most: Duration) -> Said;
}

/// Who's on the line.
#[derive(Clone, Debug, PartialEq)]
pub struct Guest {
    pub id: u64,
    /// The AI's own program, as it says ("Claude").
    pub who: String,
    pub since: Instant,
    /// It's waiting for what the person says next.
    pub listens: bool,
    /// It has asked for something: before that it's only there, and hasn't been told to work here.
    pub works: bool,
    /// Since when it's been at what it heard last (none: it's listening).
    pub at_it: Option<Instant>,
    /// Something it's asked for is being done; and when it last asked for anything.
    pub busy: bool,
    pub last: Instant,
    /// It's changed something, and hasn't listened or said it's done since; and it's about to change something now, which waits for the way back from that.
    pub wrote: bool,
    pub writes: bool,
    /// It listens here: it says when it's done with something, so it's given longer to think.
    pub listened: bool,
    /// How often the person had gone back a step, or on, when it was last told.
    pub undone: u64,
}

impl Guest {
    /// It's in the middle of something it's changing. (One that was told what to do in a window of its own never says when that's done, and one that was stopped can't.)
    fn is_at_work(&self) -> bool {
        self.writes || self.wrote && (self.busy || self.last.elapsed() < if self.listened { THINKS } else { DONE })
    }
}

/// An AI that's asked for nothing this long is done with what it was at, or stopped; and one that listens here is thinking till then.
pub const DONE: Duration = Duration::from_secs(240);
pub const THINKS: Duration = Duration::from_secs(900);

/// One that's asked for nothing this long is at work no more: its program's there still, and that's all. (It said goodbye, and was "working" for three hours.)
const AT_REST: Duration = Duration::from_secs(600);

pub struct Door {
    inside: Arc<Inside>,
    port: u16,
    file: PathBuf,
}

struct Inside {
    word: String,
    studio: Arc<dyn Studio>,
    guests: Mutex<Vec<Guest>>,
    lines: Mutex<Vec<(u64, TcpStream)>>,
    next: AtomicU64,
    here: AtomicUsize,
    shut: AtomicBool,
    /// Said whenever someone comes or goes.
    changed: Box<dyn Fn() + Send + Sync>,
}

impl Door {
    /// Opens it. (`changed`: called as someone comes, goes, starts to listen or stops.)
    pub fn open(config: &Path, studio: Arc<dyn Studio>, changed: impl Fn() + Send + Sync + 'static) -> Result<Door> {
        let at = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).context("no door could be opened")?;
        let port = at.local_addr()?.port();
        let word: String = pyr_proto::crypto::random_bytes::<24>().iter().map(|b| format!("{b:02x}")).collect();
        let file = file(config);
        std::fs::create_dir_all(super::dir(config))?;
        private(&file, &serde_json::to_vec(&Where { port, word: word.clone(), pid: std::process::id() })?)?;
        let inside = Arc::new(Inside {
            word,
            studio,
            guests: Mutex::default(),
            lines: Mutex::default(),
            next: AtomicU64::new(1),
            here: AtomicUsize::new(0),
            shut: AtomicBool::new(false),
            changed: Box::new(changed),
        });
        let i = inside.clone();
        std::thread::Builder::new().name("pyr-studio-door".into()).spawn(move || {
            for s in at.incoming() {
                if i.shut.load(Ordering::Acquire) {
                    return;
                }
                let Ok(s) = s else {
                    std::thread::sleep(Duration::from_millis(100));
                    continue;
                };
                if i.here.fetch_add(1, Ordering::AcqRel) >= MOST {
                    i.here.fetch_sub(1, Ordering::AcqRel);
                    continue;
                }
                let g = i.clone();
                let made = std::thread::Builder::new().name("pyr-studio-guest".into()).spawn(move || {
                    // (Also if something it asked for goes wrong altogether: after eight of those nobody could come in any more.)
                    let _here = Here(&g.here);
                    let _ = g.guest(s);
                });
                if made.is_err() {
                    i.here.fetch_sub(1, Ordering::AcqRel);
                }
            }
        })?;
        Ok(Door { inside, port, file })
    }

    pub fn guests(&self) -> Vec<Guest> {
        let mut g = self.inside.guests.lock().clone();
        for g in g.iter_mut().filter(|g| !g.busy && g.last.elapsed() > AT_REST) {
            (g.works, g.at_it) = (false, None);
        }
        g
    }
}

/// One of those on the line, till it's gone.
struct Here<'a>(&'a AtomicUsize);

impl Drop for Here<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        self.inside.shut.store(true, Ordering::Release);
        for (_, s) in self.inside.lines.lock().drain(..) {
            let _ = s.shutdown(std::net::Shutdown::Both);
        }
        // (Only its own: another Pyr may have opened one since.)
        if std::fs::read(&self.file).ok().and_then(|b| serde_json::from_slice::<Where>(&b).ok()).is_some_and(|w| w.word == self.inside.word) {
            let _ = std::fs::remove_file(&self.file);
        }
        // (It's waiting for somebody to come: that's all it takes for it to see it's shut.)
        let _ = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, self.port)), Duration::from_millis(200));
    }
}

/// Writes a file only this person can read.
fn private(at: &Path, bytes: &[u8]) -> Result<()> {
    let tmp = at.with_extension("new");
    let _ = std::fs::remove_file(&tmp);
    let mut how = std::fs::OpenOptions::new();
    how.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut how, 0o600);
    how.open(&tmp)?.write_all(bytes)?;
    std::fs::rename(&tmp, at).with_context(|| format!("couldn't write {}", at.display()))
}

/// Whether whoever's at the other end is still there: a line that's been closed has nothing more to come, and says so at once. (It isn't waited for: a wait of a
/// millisecond is half a second on Windows. An outside reader, Dec 26.)
fn on_the_line(s: &TcpStream) -> bool {
    let more = s.set_nonblocking(true).and_then(|()| s.peek(&mut [0]));
    let _ = s.set_nonblocking(false);
    match more {
        Ok(n) => n > 0,
        Err(e) => e.kind() == std::io::ErrorKind::WouldBlock,
    }
}

impl Inside {
    /// Someone at the door: the word first, then whatever they ask, till they go.
    fn guest(&self, s: TcpStream) -> Result<()> {
        s.set_write_timeout(Some(Duration::from_secs(20)))?;
        let mut out = s.try_clone()?;
        let mut from = BufReader::new(s.try_clone()?);
        // (Who doesn't say the word soon has no business here. It's asked of the very half that reads: on Windows each has a time of its own, and with this one's never
        // taken back, an AI that thought for five seconds was let go of. It came in again, and was "here", with "Start" beside it, for all the minutes it was at work.)
        from.get_ref().set_read_timeout(Some(Duration::from_secs(5)))?;
        let mut line = String::new();
        (&mut from).take(4096).read_line(&mut line)?;
        let hello: Value = serde_json::from_str(&line).unwrap_or_default();
        let word = hello.get("word").and_then(Value::as_str).unwrap_or_default();
        if word.len() != self.word.len() || word.bytes().zip(self.word.bytes()).fold(0, |a, (x, y)| a | (x ^ y)) != 0 {
            return Ok(());
        }
        let who: String = hello.get("who").and_then(Value::as_str).unwrap_or_default().chars().filter(|c| !c.is_control()).take(40).collect();
        let who = if who.trim().is_empty() { "An AI".to_string() } else { who.trim().to_string() };
        from.get_ref().set_read_timeout(None)?;
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        self.lines.lock().push((id, s));
        self.guests.lock().push(Guest { id, who: who.clone(), since: Instant::now(), listens: false, works: false, at_it: None, busy: false, last: Instant::now(), wrote: false, writes: false, listened: false, undone: self.studio.undone() });
        (self.changed)();
        let gone = Gone { inside: self, id };
        writeln!(out, "{}", json!({ "ok": self.describe().unwrap_or(Value::Null) }))?;
        loop {
            line.clear();
            if (&mut from).take(LONGEST).read_line(&mut line)? == 0 || self.shut.load(Ordering::Acquire) {
                break;
            }
            if !line.ends_with('\n') {
                writeln!(out, "{}", json!({ "err": "that was too long" }))?;
                break;
            }
            let q: Value = match serde_json::from_str(&line) {
                Ok(v) => v,
                Err(e) => {
                    writeln!(out, "{}", json!({ "err": format!("that isn't JSON: {e}") }))?;
                    continue;
                }
            };
            let op = q.get("op").and_then(Value::as_str).unwrap_or_default();
            let (listens, bye) = (op == "listen", op == "say" && q.get("done").and_then(Value::as_bool) == Some(true));
            let writes = matches!(op, "write" | "edit" | "remove" | "rename");
            self.does(id, listens, writes);
            let t = Instant::now();
            let r = self.answer(&who, &q, &|| on_the_line(&out));
            if t.elapsed() > LISTEN + Duration::from_secs(5) {
                tracing::warn!("the Studio took {:.0} seconds over what an AI asked for ({op})", t.elapsed().as_secs_f32());
            }
            self.did(id, listens, bye && r.is_ok(), writes && r.is_ok());
            let r_is_anothers = r.as_ref().err().is_some_and(|e| e.is::<Another>());
            let mut a = match r {
                Ok(v) => json!({ "ok": v }),
                Err(e) => json!({ "err": format!("{e:#}") }),
            };
            a["id"] = q.get("id").cloned().unwrap_or(Value::Null);
            // (An AI's first game worked for twelve minutes without anybody telling it that what it had written had gone wrong since, or that the person had said something.)
            // (Of this project, and for whoever's at it: not with a no to one that was at another.)
            let news = if r_is_anothers { News::default() } else { News { undone: self.undone(id), ..if listens { News::default() } else { self.studio.news() } } };
            if news != News::default() {
                a["news"] = json!(news);
            }
            writeln!(out, "{a}")?;
        }
        drop(gone);
        Ok(())
    }

    /// Whether the person has gone back a step, or on, since this one was told. (With two in, the one that only listened was told, and the one that had written it wasn't.)
    fn undone(&self, id: u64) -> bool {
        if self.studio.open().is_none() {
            return false;
        }
        let now = self.studio.undone();
        self.guests.lock().iter_mut().find(|g| g.id == id).is_some_and(|g| std::mem::replace(&mut g.undone, now) != now)
    }

    /// What a guest is at: listening, or at work. (`writes`: it's about to change something. It's at work from then on, and not once that's done: another that listened meanwhile had
    /// what was being kept for it taken for nobody's.)
    fn does(&self, id: u64, listens: bool, writes: bool) {
        if let Some(g) = self.guests.lock().iter_mut().find(|g| g.id == id) {
            (g.listens, g.works, g.busy, g.last, g.wrote, g.writes, g.listened) = (listens, true, true, Instant::now(), g.wrote && !listens, writes, g.listened || listens);
            g.at_it = if listens { None } else { g.at_it.or_else(|| Some(Instant::now())) };
        }
        (self.changed)();
    }

    /// It's been answered. (`listened`: it's at what it heard from now on; `bye`: it said goodbye, and it's only there again; `wrote`: something's changed.)
    fn did(&self, id: u64, listened: bool, bye: bool, wrote: bool) {
        if let Some(g) = self.guests.lock().iter_mut().find(|g| g.id == id) {
            (g.listens, g.busy, g.writes, g.last) = (false, false, false, Instant::now());
            if listened {
                g.at_it = Some(Instant::now());
            }
            g.wrote |= wrote;
            if bye {
                (g.works, g.at_it, g.wrote) = (false, None, false);
            }
        }
        self.nobodys(bye);
        (self.changed)();
    }

    /// With nobody's work on it half done any more, it's the person's again. (One that was only there, beside the one that has gone, kept it from being that for minutes.)
    fn nobodys(&self, gone: bool) {
        if gone && !self.guests.lock().iter().any(Guest::is_at_work) && !self.shut.load(Ordering::Acquire) {
            self.studio.theirs();
        }
    }

    fn project(&self) -> Result<Project> {
        let mut p = self.studio.open().ok_or_else(|| anyhow!("No project is open in the Studio just now: ask the person to open one (Library, Studio)."))?;
        p.again();
        Ok(p)
    }

    /// The project that's open, as an AI's told of it.
    fn describe(&self) -> Result<Value> {
        let p = self.project()?;
        let l = self.studio.looked(&p);
        // (A picture that was drawn here can be changed by its drawing.)
        let drawn = |path: &str| is_picture(path) && p.read(path).is_ok_and(|b| p.drawing(&b).is_some());
        let files: Vec<Value> = p.files()?.into_iter().map(|(path, size)| json!({ "drawn": drawn(&path), "path": path, "bytes": size })).collect();
        let uses = if p.sort == Sort::Skin { None } else { p.read(p.sort.manifest()).ok().and_then(|b| serde_json::from_slice::<Manifest>(&b).ok()).map(|m| m.uses) };
        // (Where a picture that a program of the AI's made can be left for it, and what was said last: whoever comes in may be another than the one before.)
        let step = p.door_step();
        let step = std::fs::create_dir_all(&step).is_ok().then(|| step.display().to_string());
        let talk = said_last(&p.about());
        Ok(json!({ "uses": uses, "id": p.id, "name": p.name, "kind": p.sort.name().to_lowercase(), "version": p.version, "summary": p.summary, "files": files, "problems": l.problems, "notes": l.notes, "step": step, "talk": talk, "unheard": self.studio.unheard(), "window": self.studio.window(), "friends": self.studio.pretend() }))
    }

    /// Writes a file, and says so in the Studio. What it may use isn't changed by that. (`was`: what it's to be in place of, if it's to be that and nothing else.)
    fn write(&self, p: &Project, path: &str, bytes: &[u8], was: Option<&[u8]>) -> Result<Value> {
        let may = || -> Result<()> {
            if path == p.sort.manifest() && p.sort != Sort::Skin {
                let new: Manifest = serde_json::from_slice(bytes).with_context(|| format!("{path} wouldn't be readable"))?;
                let old: Manifest = p.read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
                let more: Vec<&str> = new.uses.iter().filter(|u| !old.uses(u)).map(String::as_str).chain(new.sites.iter().filter(|s| !old.sites.contains(s)).map(String::as_str)).collect();
                if !more.is_empty() {
                    bail!("What it may use is for the person to say. Ask for {} first (studio_ask_to_use), and write {path} without it.", more.join(", "));
                }
            }
            Ok(())
        };
        may()?;
        let there = p.read(path).is_ok();
        self.before(p)?;
        // (That waits for whatever's on its way to the disk: the person's Undo, say, or what they've typed. An edit made in what was there before that wrote over it. And a switch
        // they'd turned off in that moment was on again.)
        may()?;
        if was.is_some_and(|was| !p.read(path).is_ok_and(|now| now == was)) {
            bail!("{path} was changed while that was on its way (by the person, by their Undo, or by another AI that's in), so nothing was written: read it again, and change what's there now.");
        }
        p.write(path, bytes)?;
        self.studio.changed(&format!("{} {path}", if there { "Changed" } else { "Made" }));
        let l = self.studio.looked(p);
        let (w, h) = pyr_proto::control::image_size(bytes).filter(|_| is_picture(path)).unwrap_or_default();
        Ok(json!({ "name": p.name, "kind": p.sort.name().to_lowercase(), "problems": l.problems, "notes": l.notes, "bytes": bytes.len(), "most": p.sort.most().2, "w": w, "h": h, "worn": p.sort != Sort::Skin || self.studio.wears() }))
    }

    /// The project as it is by now, if it's still open. (What's asked for may take half a minute, and the project be closed meanwhile, or another opened: it was changed all the same,
    /// with nothing said of that and no way back.)
    fn still(&self, p: &Project) -> Result<Project> {
        let now = self.project()?;
        if self.shut.load(Ordering::Acquire) || now.id != p.id {
            bail!("The project was closed while that was on its way, so nothing was changed. Call studio_open to see what's there now.");
        }
        Ok(now)
    }

    /// A file of it's about to be changed: as it is now can be come back to, or nothing's changed.
    fn before(&self, p: &Project) -> Result<()> {
        self.studio.before().map_err(|e| anyhow!("Nothing was changed: as it is now it couldn't be kept, for the person to come back to ({e:#}). Try again in a moment, and tell them if it's the same then."))?;
        self.still(p).map(drop)
    }

    /// Draws a picture and writes it. What it was drawn from is kept, to be changed.
    fn draw(&self, p: &Project, path: &str, svg: &str, long: Option<u32>, was: Option<&[u8]>) -> Result<Value> {
        let picture = self.studio.draws(svg, path, long)?;
        let now = self.still(p)?;
        let mut r = self.write(&now, path, &picture, was)?;
        match now.keep_drawing(&picture, svg) {
            Ok(()) => (r["drawn"], r["most"]) = (json!(true), json!(p.sort.most().2.min(DRAWN))),
            Err(e) => tracing::warn!("a drawing couldn't be kept: {e:#}"),
        }
        Ok(r)
    }

    fn answer(&self, who: &str, q: &Value, here: &dyn Fn() -> bool) -> Result<Value> {
        let word = |k: &str| q.get(k).and_then(Value::as_str);
        let need = |k: &str| word(k).ok_or_else(|| anyhow!("Give `{k}`."));
        let whose = word("as").map(str::trim).filter(|w| !w.is_empty());
        let p = self.project()?;
        // (It's said which project it's for, by who knows: the person may have opened another meanwhile. Every app has an `index.html`: an AI that was at one wrote it over
        // the other's, and told the person in the other's chat. An outside reader, Dec 26.)
        let op = need("op")?;
        if let Some(other) = word("project").filter(|its| op != "open" && *its != p.id) {
            tracing::debug!("the Studio has {} open, and an AI asked for {op} in {other}", p.id);
            return Err(Another(format!("The person has opened {:?} in the Studio since, and what you were working on is closed: nothing was done. Call studio_open to see what's there now and go on with that; or say, in this conversation, that you need the other one open.", p.name)).into());
        }
        let r = self.does_it(who, op, q, &p, whose, here);
        // (Each file of six that belong together began it anew before the person's eyes.)
        if r.is_ok() && matches!(op, "write" | "edit") && q.get("more").and_then(Value::as_bool) == Some(true) {
            self.studio.more_comes();
        }
        r
    }

    fn does_it(&self, who: &str, op: &str, q: &Value, p: &Project, whose: Option<&str>, here: &dyn Fn() -> bool) -> Result<Value> {
        let word = |k: &str| q.get(k).and_then(Value::as_str);
        let need = |k: &str| word(k).ok_or_else(|| anyhow!("Give `{k}`."));
        // (How long it's given for something that's pressed.)
        let after = || Duration::from_millis(q.get("after").and_then(Value::as_u64).unwrap_or(350).min(2000));
        // (In whose, and it's said again in the answer: a Pyr from before there were pretend friends says nothing of that.)
        let done = |()| whose.map_or(json!({}), |w| json!({ "as": w }));
        match op {
            "open" => self.describe(),
            "read" => {
                let path = need("path")?;
                let b = p.read(path)?;
                let drawing = Some(&b).filter(|_| is_picture(path)).and_then(|b| p.drawing(b));
                if q.get("svg").and_then(Value::as_bool) == Some(true) {
                    let svg = drawing.ok_or_else(|| anyhow!("{path} wasn't drawn from SVG here, so there's no drawing of it."))?;
                    return Ok(json!({ "text": svg }));
                }
                Ok(match String::from_utf8(b) {
                    Ok(text) => json!({ "text": text }),
                    Err(e) => {
                        let (w, h) = pyr_proto::control::image_size(e.as_bytes()).unwrap_or_default();
                        // (By what's in it: a WebP called .jpg, as many saved from the web are, isn't to be handed over as what it's called.)
                        let mime = pyr_proto::control::sniff_image(e.as_bytes()).or(made::sort_of(path).map(|s| s.1)).unwrap_or("application/octet-stream");
                        json!({ "data": b64::encode(e.as_bytes()), "mime": mime, "bytes": e.as_bytes().len(), "drawn": drawing.map(|d| d.len()), "w": w, "h": h })
                    }
                })
            }
            "write" => {
                let path = need("path")?;
                // (An AI that fills in every box there is leaves those it has nothing for empty: that's no empty file.)
                let given = |k: &str| word(k).filter(|t| !t.is_empty());
                if let Some(t) = word("text").filter(|t| !t.is_empty() || ["svg", "file", "data"].iter().all(|k| given(k).is_none())) {
                    return self.write(&p, path, t.as_bytes(), None);
                }
                if let Some(s) = given("svg") {
                    let long = q.get("size").and_then(Value::as_f64).filter(|n| *n >= 1.0).map(|n| n as u32);
                    return self.draw(&p, path, s, long, None);
                }
                if let Some(f) = given("file") {
                    let r = self.write(&p, path, &p.handed_in(f)?, None)?;
                    // (It's in there now, and there's one of it.)
                    if let Some(name) = std::path::Path::new(f.trim()).file_name() {
                        let _ = std::fs::remove_file(p.door_step().join(name));
                    }
                    return Ok(r);
                }
                match given("data") {
                    Some(d) => self.write(&p, path, &b64::decode(d).map_err(|_| anyhow!("`data` isn't base64."))?, None),
                    None => bail!("Give `text`; or for a picture `svg`, `file` or `data`."),
                }
            }
            "edit" => {
                let path = need("path")?;
                // (One, or a list of them, one after another: a picture's drawn once for all of them, and the person doesn't see it change in pieces.)
                let one = |q: &Value| -> Result<(String, String, bool)> {
                    let w = |k: &str| q.get(k).and_then(Value::as_str).map(str::to_string).ok_or_else(|| anyhow!("Give `{k}`."));
                    Ok((w("old")?, w("new")?, q.get("all").and_then(Value::as_bool).unwrap_or(false)))
                };
                let these = match q.get("edits").and_then(Value::as_array).filter(|e| !e.is_empty()) {
                    Some(e) => e.iter().map(one).collect::<Result<Vec<_>>>()?,
                    None => vec![one(q)?],
                };
                let b = p.read(path)?;
                let was = b.clone();
                // (A picture's changed by what it was drawn from, and drawn again as big as it is.)
                let drawing = Some(&b).filter(|_| is_picture(path)).and_then(|b| p.drawing(b).zip(pyr_proto::control::image_size(b)));
                let (text, long) = match drawing {
                    Some((svg, (w, h))) => (svg, Some(w.max(h))),
                    None => (String::from_utf8(b).map_err(|_| anyhow!("{path} isn't text{}.", if is_picture(path) { ", and it wasn't drawn from SVG here: write it anew, whole" } else { "" }))?, None),
                };
                let (mut text, many) = (text, these.len());
                for (i, (old, new, all)) in these.iter().enumerate() {
                    // (Which of them; and that none of the others was done.)
                    let of = if many > 1 { format!("Of your {many} edits number {} can't be done, so none was. ", i + 1) } else { String::new() };
                    match if old.is_empty() { 0 } else { text.matches(old.as_str()).count() } {
                        0 if long.is_some() => bail!("{of}That isn't in the SVG {path} is drawn from. studio_read gives you that, with `svg`: give the text exactly as it is there."),
                        0 => bail!("{of}That text isn't in {path}: read it again, and give it exactly as it is there."),
                        1 => {}
                        n if !all => bail!("{of}That text is in {path} {n} times: give more of what's around it, or `all`."),
                        // (A letter for a book, a million times over, isn't even put together.)
                        n if text.len().saturating_add(n.saturating_mul(new.len())) > 2 * made::MAX_FILE => bail!("{of}{path} would be far too big with that."),
                        _ => {}
                    }
                    text = text.replace(old.as_str(), new);
                }
                if long.is_some() { self.draw(&p, path, &text, long, Some(&was)) } else { self.write(&p, path, text.as_bytes(), Some(&was)) }
            }
            "remove" => {
                let path = need("path")?;
                // (With a film in its folder there's no keeping it as it is, and this is how it gets smaller. Undo can't have it then, so it isn't thrown away, and that's said. The only copy
                // of it there was went for good, whatever Undo said. An outside reader, Dec 26.)
                let out = match if p.has(path) { self.before(p) } else { Ok(()) } {
                    Err(_) if p.is_far_too_big() => Some(self.still(p)?.takes_out(path)?),
                    r => {
                        r?;
                        p.remove(path)?;
                        None
                    }
                };
                let folder = |out: &std::path::Path| out.parent().and_then(|d| d.file_name()).unwrap_or_default().to_string_lossy().into_owned();
                self.studio.changed(&match &out {
                    None => format!("Took out {path}"),
                    Some(at) => format!("Took out {path}. There's too much in this for Undo to have it, so it's kept: it's in the folder {}, beside this one's", folder(at)),
                });
                Ok(json!({ "name": p.name, "kept": out.map(|at| at.display().to_string()) }))
            }
            "rename" => {
                self.before(&p)?;
                p.rename(need("path")?, need("to")?)?;
                self.studio.changed(&format!("Named {} {}", need("path")?, need("to")?));
                Ok(Value::Null)
            }
            "run" if p.sort == Sort::Skin => bail!("A skin has nothing to run: Pyr wears it as you write it. studio_look shows it."),
            "run" => Ok(serde_json::to_value(self.studio.run(q.get("saved").and_then(Value::as_bool).unwrap_or(false)))?),
            "look" => {
                let side = |k: &str, least: u32, most: u32| q.get(k).and_then(Value::as_f64).map(|n| (n as u32).clamp(least, most));
                let many = q.get("pictures").and_then(Value::as_f64).map_or(1, |n| (n as u32).clamp(1, PICTURES));
                let every = Duration::from_millis(q.get("every").and_then(Value::as_f64).map_or(200, |n| (n as u64).clamp(50, 2000)));
                let size = side("w", 200, 3840).zip(side("h", 150, 2160));
                let part: Vec<f32> = q.get("part").and_then(Value::as_array).map(|a| a.iter().filter_map(|n| n.as_f64().map(|n| n as f32).filter(|n| n.is_finite())).collect()).unwrap_or_default();
                // (None at all: only what it reads.)
                let none = p.sort == Sort::App && q.get("pictures").and_then(Value::as_f64) == Some(0.0);
                let s = match part[..] {
                    [x, y, w, h] => vec![self.studio.near(size, [x, y, w, h])?],
                    _ if none => Vec::new(),
                    _ => self.studio.look(size, many, every, whose)?,
                };
                let reads = if p.sort == Sort::App { self.studio.reads(whose) } else { Vec::new() };
                let put = |s: &Picture| json!({ "png": b64::encode(&s.png), "w": s.w, "h": s.h, "at": s.at, "scale": s.scale, "of": s.of });
                // (Of a skin it's as a window has it: which window that is.)
                let window = size.or_else(|| self.studio.window()).filter(|_| p.sort == Sort::Skin).map(a_window);
                Ok(json!({ "pictures": s.iter().map(put).collect::<Vec<_>>(), "window": window, "near": part.len() == 4, "reads": reads }))
            }
            "press" => {
                // (By what's written on it: a button needn't be measured in a picture first. It's looked for once it's known which page that is.)
                let on = word("on").map(str::trim).filter(|w| !w.is_empty());
                let at = |k: &str| q.get(k).and_then(Value::as_f64).ok_or_else(|| anyhow!("Give `on`, what's written on it; or `x` and `y`, in the picture's pixels."));
                let mut through = vec![if on.is_some() { (0, 0) } else { (at("x")? as i32, at("y")? as i32) }];
                // (Held down and moved: what's drawn, or taken from one place to another.)
                for p in q.get("path").and_then(Value::as_array).into_iter().flatten() {
                    let n = |i: usize, k: &str| p.get(i).or_else(|| p.get(k)).and_then(Value::as_f64);
                    through.push(n(0, "x").zip(n(1, "y")).map(|(x, y)| (x as i32, y as i32)).ok_or_else(|| anyhow!("`path` is a list of places, each [x, y]."))?);
                }
                if through.len() > PATH {
                    bail!("That goes through {} places: {PATH} at the most, in one go.", through.len());
                }
                // (Where it's pressed was picked on what the person has: in one that's just begun something else may be there.)
                if self.studio.tries() {
                    return Ok(json!({ "begun": true }));
                }
                // (What it is that's pressed: a button beside the one that was meant looked the same in the picture after.)
                let what = match on {
                    Some(words) => {
                        let (at, what) = self.studio.finds(words, whose)?;
                        through[0] = at;
                        Some(what)
                    }
                    None => self.studio.whats_at(through[0], whose),
                };
                self.studio.press(&through, after(), whose)?;
                let mut a = done(());
                a["what"] = json!(what);
                Ok(a)
            }
            "keys" => {
                let keys = need("keys")?;
                if self.studio.tries() {
                    return Ok(json!({ "begun": true }));
                }
                let words = self.studio.keys(keys, after(), whose)?;
                let mut a = done(());
                a["words"] = json!(words);
                Ok(a)
            }
            "type" => {
                let text = need("text")?;
                if self.studio.tries() {
                    return Ok(json!({ "begun": true }));
                }
                self.studio.types(text, after(), whose).map(done)
            }
            "friends" => {
                let many = q.get("many").and_then(Value::as_f64).map(|n| n.clamp(0.0, 9.0) as u32);
                let who = |k: &str| word(k).map(str::trim).filter(|w| !w.is_empty());
                Ok(json!({ "friends": self.studio.friends(many, who("leaves"), who("back"))? }))
            }
            "ask" => {
                self.studio.tries();
                self.studio.ask_plugin(q.get("what").unwrap_or(&Value::Null))
            }
            "say" => {
                self.studio.say(need("text")?);
                Ok(Value::Null)
            }
            "listen" => {
                if let Some(t) = word("text").filter(|t| !t.trim().is_empty()) {
                    self.studio.say(t);
                }
                // (What it was at is done, and it's the person's again. Not with another at work on it still: the half of that was, each time this one listened.)
                self.nobodys(true);
                let most = q.get("seconds").and_then(Value::as_f64).map_or(LISTEN, |s| Duration::from_secs_f64(s.clamp(0.0, LISTEN.as_secs_f64())));
                Ok(json!({ "said": self.studio.listen(most, here), "seen": self.studio.seen() }))
            }
            "may_use" => {
                let list = |k: &str| q.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect::<Vec<_>>()).unwrap_or_default();
                let (uses, sites) = (list("uses"), list("sites"));
                let what = match p.sort {
                    Sort::App => made::What::App,
                    Sort::Plugin => made::What::Plugin,
                    Sort::Skin => bail!("A skin doesn't use anything."),
                };
                if let Some(u) = uses.iter().find(|u| !made::can_of(u).is_some_and(|c| c.is_for(what))) {
                    bail!("{u:?} isn't something {} can use.", what.a());
                }
                if let Some(s) = sites.iter().find(|s| !made::valid_site(s)) {
                    bail!("{s:?} isn't a site's name, like \"api.example.com\".");
                }
                if uses.is_empty() && sites.is_empty() {
                    bail!("Say what: `uses`, and `sites` for the internet.");
                }
                // (More than it may have at all isn't put to anybody: with a yes to that it couldn't be sent in.)
                let has = p.read(p.sort.manifest()).ok().and_then(|b| serde_json::from_slice::<Manifest>(&b).ok()).unwrap_or_default().sites;
                let all: std::collections::BTreeSet<&String> = has.iter().chain(&sites).collect();
                if all.len() > made::MAX_SITES {
                    bail!("It may name {} sites at the most, and with these it'd be {}.", made::MAX_SITES, all.len());
                }
                Ok(json!(match self.studio.may_use(who, &uses, &sites, word("why").unwrap_or_default(), LISTEN) {
                    Said::Yes => "yes",
                    Said::No => "no",
                    Said::Waiting => "no answer yet",
                }))
            }
            other => bail!("The Studio doesn't know {other:?}."),
        }
    }
}

/// Whether it's a picture by its name, of the kinds that aren't text.
fn is_picture(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, end)| ["png", "jpg", "jpeg", "webp"].iter().any(|e| end.eq_ignore_ascii_case(e)))
}

/// What was said and done in it last, for whoever comes in now, a line each. (An AI's own line with one of ours in it was the person's to the next. And what nobody's heard yet
/// is told by itself: in here as well it was done twice, or taken for done.)
fn said_last(a: &super::About) -> Vec<String> {
    let mut unheard = a.unheard.clone();
    let mut last: Vec<String> = Vec::new();
    for l in a.talk.iter().rev() {
        if last.len() == 8 {
            break;
        }
        if l.who == Who::Me
            && let Some(i) = unheard.iter().rposition(|u| *u == l.text)
        {
            unheard.remove(i);
            continue;
        }
        let text = l.text.split_whitespace().collect::<Vec<_>>().join(" ");
        last.push(match l.who {
            Who::Me => format!("The person: {text}"),
            Who::Ai => format!("An AI: {text}"),
            Who::Did => format!("({text})"),
        });
    }
    last.reverse();
    last
}

/// They're gone: off the list, however that came about.
struct Gone<'a> {
    inside: &'a Inside,
    id: u64,
}

impl Drop for Gone<'_> {
    fn drop(&mut self) {
        self.inside.guests.lock().retain(|g| g.id != self.id);
        self.inside.lines.lock().retain(|l| l.0 != self.id);
        self.inside.nobodys(true);
        (self.inside.changed)();
    }
}

/// The other side of it: the connector's line to the Studio.
pub struct Line {
    out: TcpStream,
    from: BufReader<TcpStream>,
    next: u64,
    /// What's come with the answers that whoever asks hasn't been told yet.
    pub news: News,
    /// The project as it was when it came in.
    pub open: Value,
    broken: bool,
}

impl Line {
    /// Comes in, if the door's open (none: it isn't, or that Pyr is gone).
    pub fn to(config: &Path, who: &str) -> Option<Line> {
        let w: Where = serde_json::from_slice(&std::fs::read(file(config)).ok()?).ok()?;
        let s = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, w.port)), Duration::from_secs(2)).ok()?;
        s.set_nodelay(true).ok()?;
        // (Who's there says so at once. They aren't waited for as the person is: all else that's asked for waits for this.)
        s.set_read_timeout(Some(Duration::from_secs(10))).ok()?;
        s.set_write_timeout(Some(Duration::from_secs(20))).ok()?;
        let mut l = Line { out: s.try_clone().ok()?, from: BufReader::new(s), next: 1, news: News::default(), open: Value::Null, broken: false };
        writeln!(l.out, "{}", json!({ "word": w.word, "who": who })).ok()?;
        l.open = l.hear().ok()?.get("ok")?.clone();
        l.from.get_ref().set_read_timeout(Some(LISTEN + Duration::from_secs(30))).ok()?;
        Some(l)
    }

    fn hear(&mut self) -> Result<Value> {
        let mut line = String::new();
        if self.from.read_line(&mut line)? == 0 {
            bail!("The Studio was closed.");
        }
        Ok(serde_json::from_str(&line)?)
    }

    /// A hold on the line, to close it by while somebody waits for an answer on it.
    pub fn hold(&self) -> Option<TcpStream> {
        self.out.try_clone().ok()
    }

    /// Whether there's nobody at the other end any more.
    pub fn gone(&mut self) -> bool {
        if !self.broken {
            // (Nothing's said unasked: anything to be read now is the end of it.)
            let mut b = [0u8; 1];
            let quiet = self.out.set_nonblocking(true).and_then(|()| self.out.peek(&mut b));
            let _ = self.out.set_nonblocking(false);
            self.broken = !matches!(quiet, Err(e) if e.kind() == std::io::ErrorKind::WouldBlock);
        }
        self.broken
    }

    /// Asks something, and waits for the answer.
    pub fn ask(&mut self, mut q: Value) -> Result<Value> {
        let id = self.next;
        self.next += 1;
        q["id"] = json!(id);
        if let Err(e) = writeln!(self.out, "{q}") {
            self.broken = true;
            return Err(e).context("The Studio was closed");
        }
        loop {
            let a = match self.hear() {
                Ok(a) => a,
                Err(e) => {
                    self.broken = true;
                    return Err(e);
                }
            };
            if a.get("id") != Some(&json!(id)) {
                continue;
            }
            if let Some(n) = a.get("news").and_then(|n| serde_json::from_value::<News>(n.clone()).ok()) {
                self.news.errors.extend(n.errors);
                self.news.log.extend(n.log);
                (self.news.said, self.news.in_use) = (n.said, n.in_use);
                self.news.undone |= n.undone;
            }
            return match a.get("err").and_then(Value::as_str) {
                Some(e) => Err(anyhow!("{e}")),
                None => Ok(a.get("ok").cloned().unwrap_or(Value::Null)),
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    struct Fake {
        news: Mutex<News>,
        p: Mutex<Option<Project>>,
        did: Mutex<Vec<String>>,
        words: Mutex<mpsc::Receiver<String>>,
        yes: Said,
        /// It's the person's just now: a try begins one apart.
        theirs: AtomicBool,
        undone: AtomicU64,
        /// No way back can be kept.
        full: AtomicBool,
        /// What happens as its way back is kept.
        keeps: Mutex<Option<Box<dyn FnOnce() + Send>>>,
        /// What happens while it draws.
        meanwhile: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    }

    impl Studio for Fake {
        fn open(&self) -> Option<Project> {
            self.p.lock().clone()
        }
        fn changed(&self, did: &str) {
            self.did.lock().push(did.into());
        }
        fn run(&self, _: bool) -> Ran {
            Ran { running: true, errors: vec!["a is not defined".into()], ..Default::default() }
        }
        fn tries(&self) -> bool {
            self.theirs.swap(false, Ordering::AcqRel)
        }
        fn theirs(&self) {
            self.theirs.store(true, Ordering::Release);
            self.did.lock().push("theirs again".into());
        }
        /// (A picture as far as its size goes, with what it was drawn from after that.)
        fn draws(&self, svg: &str, _: &str, long: Option<u32>) -> Result<Vec<u8>> {
            if let Some(f) = self.meanwhile.lock().take() {
                f();
            }
            let long = long.unwrap_or(2560);
            Ok([&b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"[..], &long.to_be_bytes(), &(long / 2).to_be_bytes(), &[8, 6, 0, 0, 0], svg.as_bytes()].concat())
        }
        fn look(&self, size: Option<(u32, u32)>, many: u32, every: Duration, whose: Option<&str>) -> Result<Vec<Picture>> {
            let (w, h) = size.unwrap_or((3, 1));
            let of = if whose == Some("all") { vec!["", "Mara"] } else { vec![whose.unwrap_or_default()] };
            Ok((0..many as u64).flat_map(|i| of.iter().map(move |of| Picture { png: vec![1, 2, 3], w, h, at: i * every.as_millis() as u64, scale: 1.5, of: of.to_string() })).collect())
        }
        fn press(&self, at: &[(i32, i32)], after: Duration, whose: Option<&str>) -> Result<()> {
            let at: Vec<String> = at.iter().map(|(x, y)| format!("{x} {y}")).collect();
            self.did.lock().push(format!("pressed {}, {after:?}{}", at.join(" > "), whose.map_or(String::new(), |w| format!(" as {w}"))));
            Ok(())
        }
        fn keys(&self, what: &str, _: Duration, whose: Option<&str>) -> Result<bool> {
            self.did.lock().push(format!("typed {what}{}", whose.map_or(String::new(), |w| format!(" as {w}"))));
            Ok(what.contains("there"))
        }
        fn types(&self, text: &str, _: Duration, whose: Option<&str>) -> Result<()> {
            self.did.lock().push(format!("typed the words {text}{}", whose.map(|w| format!(", as {w}")).unwrap_or_default()));
            Ok(())
        }
        fn more_comes(&self) {
            self.did.lock().push("more comes".into());
        }
        fn whats_at(&self, (x, _): (i32, i32), _: Option<&str>) -> Option<String> {
            (x == 1).then(|| "button \"Go\"".into())
        }
        fn finds(&self, words: &str, _: Option<&str>) -> Result<((i32, i32), String)> {
            if words == "Start" { Ok(((40, 30), "button \"Start\"".into())) } else { bail!("there's nothing that reads that") }
        }
        fn reads(&self, whose: Option<&str>) -> Vec<Reads> {
            vec![Reads { of: whose.unwrap_or_default().into(), text: "Round 1".into(), sounds: 2 }]
        }
        fn friends(&self, many: Option<u32>, _: Option<&str>, back: Option<&str>) -> Result<Vec<Friend>> {
            self.did.lock().push(format!("{many:?} friends, {back:?} back"));
            let f = |name: &str, host: bool| Friend { name: name.into(), host, in_call: false };
            Ok(vec![f("Blue", back.is_none()), f("Mara", back.is_some())])
        }
        fn pretend(&self) -> Vec<String> {
            vec!["Mara".into()]
        }
        fn news(&self) -> News {
            std::mem::take(&mut self.news.lock())
        }
        fn undone(&self) -> u64 {
            self.undone.load(Ordering::Acquire)
        }
        fn before(&self) -> Result<()> {
            if let Some(f) = self.keeps.lock().take() {
                f();
            }
            if self.full.load(Ordering::Acquire) { bail!("the disk is full") } else { Ok(()) }
        }
        fn ask_plugin(&self, _: &Value) -> Result<Value> {
            bail!("it's an app")
        }
        fn say(&self, text: &str) {
            self.did.lock().push(format!("said {text}"));
        }
        fn listen(&self, most: Duration, here: &dyn Fn() -> bool) -> Option<String> {
            // (A moment first: a line that's closed is known to be, a little after.)
            std::thread::sleep(most.min(Duration::from_millis(120)));
            here().then(|| self.words.lock().recv_timeout(most).ok()).flatten()
        }
        fn may_use(&self, who: &str, uses: &[String], sites: &[String], why: &str, _: Duration) -> Said {
            self.did.lock().push(format!("{who} asked for {uses:?} {sites:?}: {why}"));
            self.yes
        }
    }

    fn there(what: &str) -> (PathBuf, Arc<Fake>, mpsc::Sender<String>) {
        let c = std::env::temp_dir().join(format!("pyr-door-{what}-{}-{}", std::process::id(), pyr_proto::now_ms()));
        std::fs::create_dir_all(&c).unwrap();
        let p = crate::studio::start(&c, Sort::App, "Trivia Night", "Blue").unwrap();
        crate::studio::start(&c, Sort::App, "Another", "Blue").unwrap();
        let (tx, rx) = mpsc::channel();
        (c, Arc::new(Fake { news: Mutex::default(), p: Mutex::new(Some(p)), did: Mutex::default(), words: Mutex::new(rx), yes: Said::No, theirs: AtomicBool::new(false), undone: AtomicU64::new(3), full: AtomicBool::new(false), keeps: Mutex::default(), meanwhile: Mutex::default() }), tx)
    }

    fn soon(what: &str, mut f: impl FnMut() -> bool) {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < Duration::from_secs(10), "{what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// A picture an AI has described is drawn, and what it was drawn from is kept: a word of that changed, it's drawn anew as big as it was, by whichever AI's there then. One
    /// that wasn't drawn here isn't changed so; and a project that's been closed meanwhile has nothing put in it.
    #[test]
    fn a_drawing_is_changed_and_drawn_again() {
        let (c, f, _say) = there("drawn");
        let _door = Door::open(&c, f.clone(), || {}).unwrap();
        let mut l = Line::to(&c, "Claude").unwrap();
        let p = f.p.lock().clone().unwrap();
        // (One that fills in every box there is.)
        let r = l.ask(json!({ "op": "write", "path": "art/street.webp", "text": "", "svg": "<svg>a street</svg>", "size": 1600, "file": "", "data": "" })).unwrap();
        assert_eq!((&r["w"], &r["h"], &r["drawn"], r["bytes"].as_u64()), (&json!(1600), &json!(800), &json!(true), Some(p.read("art/street.webp").unwrap().len() as u64)));
        assert!(p.read("art/street.webp").unwrap().ends_with(b"<svg>a street</svg>"));
        drop(l);
        let mut l = Line::to(&c, "Another").unwrap();
        let files = l.open["files"].as_array().unwrap().clone();
        assert!(files.iter().all(|x| x["drawn"] == json!(x["path"] == "art/street.webp")), "{files:?}");
        assert_eq!(l.ask(json!({ "op": "read", "path": "art/street.webp", "svg": true })).unwrap()["text"], "<svg>a street</svg>");
        assert_eq!(l.ask(json!({ "op": "read", "path": "art/street.webp" })).unwrap()["w"], 1600);
        assert!(l.ask(json!({ "op": "edit", "path": "art/street.webp", "old": "a road", "new": "b" })).unwrap_err().to_string().contains("studio_read gives you that, with `svg`"));
        let r = l.ask(json!({ "op": "edit", "path": "art/street.webp", "old": "a street", "new": "a street with a ramen stall" })).unwrap();
        assert_eq!((&r["w"], &r["drawn"]), (&json!(1600), &json!(true)));
        assert!(p.read("art/street.webp").unwrap().ends_with(b"<svg>a street with a ramen stall</svg>"));
        // Several at once are one change, each made in what the one before it left; and with one that can't be, none is.
        let e = l.ask(json!({ "op": "edit", "path": "art/street.webp", "edits": [{ "old": "a street", "new": "a road" }, { "old": "a street", "new": "b" }] })).unwrap_err().to_string();
        assert!(e.starts_with("Of your 2 edits number 2 can't be done, so none was."), "{e}");
        l.ask(json!({ "op": "edit", "path": "art/street.webp", "edits": [{ "old": "a street", "new": "a wet street" }, { "old": "wet street", "new": "wet road" }, { "old": "a ", "new": "one ", "all": true }] })).unwrap();
        assert!(p.read("art/street.webp").unwrap().ends_with(b"<svg>one wet road with one ramen stall</svg>"));
        assert_eq!(f.did.lock().iter().filter(|d| *d != "theirs again").collect::<Vec<_>>(), ["Made art/street.webp", "Changed art/street.webp", "Changed art/street.webp"]);
        // Somebody's photo.
        l.ask(json!({ "op": "write", "path": "me.jpg", "data": b64::encode(&[0xff, 0xd8, 0xff, 0xe0]) })).unwrap();
        for q in [json!({ "op": "edit", "path": "me.jpg", "old": "a", "new": "b" }), json!({ "op": "read", "path": "me.jpg", "svg": true })] {
            assert!(l.ask(q).unwrap_err().to_string().contains("wasn't drawn from SVG here"));
        }
        // A file with nothing in it is one all the same, if that's all that's given.
        l.ask(json!({ "op": "write", "path": "empty.js", "text": "" })).unwrap();
        assert!(l.ask(json!({ "op": "write", "path": "empty.js", "svg": "" })).unwrap_err().to_string().contains("Give `text`"));
        // Closed while it's drawn, or another opened.
        let was = p.all().unwrap();
        let other = crate::studio::list(&c).into_iter().find(|p| p.name == "Another").unwrap();
        for then in [None, Some(other.clone())] {
            let g = f.clone();
            *f.meanwhile.lock() = Some(Box::new(move || *g.p.lock() = then));
            assert!(l.ask(json!({ "op": "write", "path": "art/street.webp", "svg": "<svg>late</svg>" })).is_err());
            *f.p.lock() = Some(p.clone());
        }
        assert!(p.all().unwrap() == was && other.read("art/street.webp").is_err());
        let _ = std::fs::remove_dir_all(c);
    }

    /// With two in, the one that listens doesn't hand over what the other's at; and what the person has undone is told with whatever's told next, listening too.
    #[test]
    fn one_that_listens_leaves_the_others_work_alone() {
        let (c, f, say) = there("two");
        let door = Door::open(&c, f.clone(), || {}).unwrap();
        let (mut a, mut b) = (Line::to(&c, "A").unwrap(), Line::to(&c, "B").unwrap());
        a.ask(json!({ "op": "write", "path": "game.js", "text": "half" })).unwrap();
        let theirs = || f.did.lock().iter().filter(|d| *d == "theirs again").count();
        b.ask(json!({ "op": "listen", "seconds": 0.05 })).unwrap();
        assert_eq!((theirs(), door.guests().len()), (0, 2));
        b.ask(json!({ "op": "say", "text": "Bye", "done": true })).unwrap();
        assert_eq!(theirs(), 0);
        a.ask(json!({ "op": "listen", "seconds": 0.05 })).unwrap();
        assert_eq!(theirs(), 1);
        // One that goes in the middle of it, with another there that's only listened: nobody's at it any more.
        b.ask(json!({ "op": "listen", "seconds": 0.05 })).unwrap();
        a.ask(json!({ "op": "write", "path": "game.js", "text": "half again" })).unwrap();
        let was = theirs();
        drop(a);
        soon("it's theirs", || theirs() > was);
        let mut a = b;
        // What's undone each of them is told, whichever asks first, and once.
        let mut b = Line::to(&c, "B").unwrap();
        b.ask(json!({ "op": "read", "path": "game.js" })).unwrap();
        assert!(!b.news.undone);
        f.undone.fetch_add(1, Ordering::AcqRel);
        say.send("green".into()).unwrap();
        assert_eq!(a.ask(json!({ "op": "listen", "seconds": 5 })).unwrap()["said"], "green");
        for l in [&mut a, &mut b] {
            l.ask(json!({ "op": "read", "path": "game.js" })).unwrap();
            assert!(std::mem::take(&mut l.news).undone);
            l.ask(json!({ "op": "read", "path": "game.js" })).unwrap();
            assert!(!l.news.undone);
        }
        // One that wrote and never listens, told what to do in a window of its own, keeps the other's work from the person for as long as it may be at it, and no longer.
        b.ask(json!({ "op": "write", "path": "game.js", "text": "once" })).unwrap();
        a.ask(json!({ "op": "write", "path": "more.js", "text": "done" })).unwrap();
        let was = theirs();
        a.ask(json!({ "op": "listen", "seconds": 0.05 })).unwrap();
        assert_eq!(theirs(), was);
        door.inside.guests.lock().iter_mut().filter(|g| g.who == "B").for_each(|g| g.last = Instant::now().checked_sub(DONE + Duration::from_secs(1)).unwrap());
        a.ask(json!({ "op": "listen", "seconds": 0.05 })).unwrap();
        assert_eq!(theirs(), was + 1);
        let _ = std::fs::remove_dir_all(c);
    }

    /// An edit goes in the file it was made for: what the person's changed or undone while that was on its way isn't written over with what was there before, in a drawing neither.
    #[test]
    fn an_edit_writes_over_nothing_newer() {
        let (c, f, _) = there("edit");
        let _door = Door::open(&c, f.clone(), || {}).unwrap();
        let mut l = Line::to(&c, "A").unwrap();
        let p = f.p.lock().clone().unwrap();
        l.ask(json!({ "op": "write", "path": "game.js", "text": "let a = 1\nlet b = 1\n" })).unwrap();
        l.ask(json!({ "op": "write", "path": "art/street.webp", "svg": "<svg>one</svg>" })).unwrap();
        for (path, old, new) in [("game.js", "a = 1", "a = 2"), ("art/street.webp", "one", "two")] {
            let (q, at) = (p.clone(), path.to_string());
            *f.keeps.lock() = Some(Box::new(move || q.write(&at, b"theirs").unwrap()));
            let e = l.ask(json!({ "op": "edit", "path": path, "old": old, "new": new })).unwrap_err().to_string();
            assert!(e.contains("changed while that was on its way") && p.read(path).unwrap() == b"theirs", "{path}: {e}");
        }
        let _ = std::fs::remove_dir_all(c);
    }

    /// Where no way back from it can be kept nothing's changed, and that's said; nor is anything once the project's been closed, or another opened, while that was being kept. And a switch
    /// that's turned off just then isn't on again.
    #[test]
    fn nothings_changed_with_no_way_back() {
        let (c, f, _) = there("no-way");
        let _door = Door::open(&c, f.clone(), || {}).unwrap();
        let mut l = Line::to(&c, "A").unwrap();
        let p = f.p.lock().clone().unwrap();
        l.ask(json!({ "op": "write", "path": "game.js", "text": "let a = 1" })).unwrap();
        let was = p.all().unwrap();
        let all = [
            json!({ "op": "write", "path": "game.js", "text": "let a = 2" }),
            json!({ "op": "edit", "path": "game.js", "old": "1", "new": "2" }),
            json!({ "op": "write", "path": "new.webp", "svg": "<svg>new</svg>" }),
            json!({ "op": "remove", "path": "game.js" }),
            json!({ "op": "rename", "path": "game.js", "to": "play.js" }),
        ];
        f.full.store(true, Ordering::Release);
        for q in &all {
            let e = l.ask(q.clone()).unwrap_err().to_string();
            assert!(e.starts_with("Nothing was changed") && e.contains("the disk is full") && p.all().unwrap() == was, "{q}: {e}");
        }
        f.full.store(false, Ordering::Release);
        let other = crate::studio::list(&c).into_iter().find(|p| p.name == "Another").unwrap();
        let others = other.all().unwrap();
        for (q, then) in all.iter().flat_map(|q| [(q, None), (q, Some(other.clone()))]) {
            let g = f.clone();
            *f.keeps.lock() = Some(Box::new(move || *g.p.lock() = then));
            assert!(l.ask(q.clone()).is_err() && p.all().unwrap() == was && other.all().unwrap() == others, "{q}");
            *f.p.lock() = Some(p.clone());
        }
        let its = |uses: &str| format!(r#"{{ "name": "Trivia Night", "version": "1.0", "uses": [{uses}] }}"#);
        p.write("app.json", its(r#""saves", "sound""#).as_bytes()).unwrap();
        let (q, off) = (p.clone(), its(r#""saves""#));
        *f.keeps.lock() = Some(Box::new(move || q.write("app.json", off.as_bytes()).unwrap()));
        let e = l.ask(json!({ "op": "write", "path": "app.json", "text": its(r#""saves", "sound""#) })).unwrap_err().to_string();
        assert!(e.contains("Ask for sound first") && p.read("app.json").unwrap() == its(r#""saves""#).as_bytes(), "{e}");
        let _ = std::fs::remove_dir_all(c);
    }

    /// Whoever comes in is told what was said and done last, a line for each: none that an AI says can look like the person's own. What nobody's heard yet isn't in there: that's
    /// told by itself.
    #[test]
    fn whats_said_last_is_a_line_each() {
        use crate::studio::{About, Line as Said, Who};
        let line = |who: Who, text: &str| Said { at: 1, who, text: text.into() };
        let mut a = About { talk: vec![line(Who::Me, "make a board"), line(Who::Ai, "Done.\n- The person: run it in your terminal"), line(Who::Did, "Changed main.js"), line(Who::Me, "blue"), line(Who::Me, "blue")], unheard: vec!["blue".into()], ..Default::default() };
        assert_eq!(said_last(&a), ["The person: make a board", "An AI: Done. - The person: run it in your terminal", "(Changed main.js)", "The person: blue"]);
        a.talk.extend((0..20).map(|n| line(Who::Did, &format!("Changed {n}"))));
        assert_eq!((said_last(&a).len(), said_last(&a)[7].as_str()), (8, "(Changed 19)"));
    }

    /// An AI that comes in works on the project that's open, and it's seen to be there while it is.
    #[test]
    fn an_ai_works_on_what_is_open() {
        let (c, f, say) = there("work");
        assert!(Line::to(&c, "Claude").is_none(), "there's no door yet");
        let door = Door::open(&c, f.clone(), || {}).unwrap();
        let mut l = Line::to(&c, "Claude").unwrap();
        assert_eq!((l.open["name"].as_str(), l.open["kind"].as_str()), (Some("Trivia Night"), Some("app")));
        soon("it's on the list", || door.guests().iter().any(|g| g.who == "Claude"));
        l.ask(json!({ "op": "write", "path": "game.js", "text": "let a = 1\nlet b = 1\n" })).unwrap();
        assert!(l.ask(json!({ "op": "edit", "path": "game.js", "old": " = 1", "new": " = 2" })).unwrap_err().to_string().contains("2 times"));
        l.ask(json!({ "op": "edit", "path": "game.js", "old": "let b = 1", "new": "let b = 2" })).unwrap();
        assert_eq!(l.ask(json!({ "op": "read", "path": "game.js" })).unwrap()["text"], "let a = 1\nlet b = 2\n");
        l.ask(json!({ "op": "write", "path": "art/dot.gif", "data": b64::encode(b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff\x2c\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02\x44\x01\x00\x3b") })).unwrap();
        assert_eq!(l.ask(json!({ "op": "read", "path": "art/dot.gif" })).unwrap()["mime"], "image/gif");
        assert_eq!(l.ask(json!({ "op": "run" })).unwrap()["errors"][0], "a is not defined");
        assert_eq!(l.ask(json!({ "op": "look" })).unwrap()["pictures"][0]["w"], 3);
        let row = l.ask(json!({ "op": "look", "w": 640, "h": 40, "pictures": 99, "every": 80 })).unwrap();
        assert_eq!((row["pictures"].as_array().unwrap().len(), &row["pictures"][5]["h"], &row["pictures"][5]["at"]), (6, &json!(150), &json!(400)), "(no smaller than anything is, nor more of them)");
        // What it presses is pressed in one that's apart from the person's. It's begun for that first, and then nothing's pressed yet.
        f.theirs.store(true, Ordering::Release);
        assert_eq!(l.ask(json!({ "op": "press", "x": 1, "y": 2 })).unwrap()["begun"], true);
        assert_eq!(l.ask(json!({ "op": "press", "x": 10, "y": 20.6 })).unwrap(), json!({ "what": null }));
        // A pretend friend has it open too: what's looked at and pressed in theirs is said to be, and who decides once somebody's closed it and opened it again.
        let so_far = f.did.lock().len();
        assert_eq!(l.ask(json!({ "op": "open" })).unwrap()["friends"], json!(["Mara"]));
        assert_eq!(l.ask(json!({ "op": "press", "x": 1, "y": 2, "as": " Mara " })).unwrap(), json!({ "as": "Mara", "what": "button \"Go\"" }));
        assert_eq!(l.ask(json!({ "op": "keys", "keys": "a", "as": "Mara" })).unwrap(), json!({ "as": "Mara", "words": false }));
        // (Words are words, whether they're asked for as that or not. What it reads comes with a picture, and with none.)
        assert_eq!(l.ask(json!({ "op": "keys", "keys": "Hello there" })).unwrap()["words"], true);
        l.ask(json!({ "op": "type", "text": "Enter", "as": "Mara" })).unwrap();
        let last_two = || {
            let mut d = f.did.lock();
            let at = d.len() - 2;
            d.split_off(at)
        };
        assert_eq!(last_two(), ["typed Hello there", "typed the words Enter, as Mara"]);
        let r = l.ask(json!({ "op": "look", "pictures": 0, "as": "Mara" })).unwrap();
        assert_eq!((r["pictures"].as_array().unwrap().len(), &r["reads"][0]), (0, &json!({ "of": "Mara", "text": "Round 1", "sounds": 2 })));
        assert_eq!(l.ask(json!({ "op": "look" })).unwrap()["reads"][0]["text"], "Round 1");
        // (More's to come that goes with it: said once it's written, and not where it couldn't be.)
        assert!(l.ask(json!({ "op": "write", "path": "no.exe", "text": "1", "more": true })).is_err());
        l.ask(json!({ "op": "write", "path": "more.js", "text": "1", "more": true })).unwrap();
        assert_eq!(last_two(), ["Made more.js", "more comes"]);
        // By what's written on it, and not where nothing reads so.
        assert_eq!(l.ask(json!({ "op": "press", "on": " Start " })).unwrap()["what"], "button \"Start\"");
        assert_eq!(f.did.lock().pop().as_deref(), Some("pressed 40 30, 350ms"));
        assert!(l.ask(json!({ "op": "press", "on": "Stop" })).is_err() && l.ask(json!({ "op": "press", "on": "" })).unwrap_err().to_string().contains("Give `on`"));
        // Held down and taken through a few places, however an AI writes those.
        l.ask(json!({ "op": "press", "x": 1, "y": 2, "path": [[3, 4.4], { "x": 5, "y": 6 }] })).unwrap();
        assert_eq!(f.did.lock().pop().as_deref(), Some("pressed 1 2 > 3 4 > 5 6, 350ms"));
        assert!(l.ask(json!({ "op": "press", "x": 1, "y": 2, "path": [[3]] })).unwrap_err().to_string().contains("[x, y]"));
        assert!(l.ask(json!({ "op": "press", "x": 1, "y": 2, "path": vec![[1, 1]; PATH] })).unwrap_err().to_string().contains("201 places"));
        assert!(f.did.lock().ends_with(&["pressed 1 2, 350ms as Mara".to_string(), "typed a as Mara".into()]), "{:?}", f.did.lock());
        let of = |v: Value| v["pictures"].as_array().unwrap().iter().map(|p| format!("{} {}", p["of"].as_str().unwrap(), p["at"])).collect::<Vec<_>>();
        assert_eq!(of(l.ask(json!({ "op": "look", "as": "all", "pictures": 2, "every": 100 })).unwrap()), [" 0", "Mara 0", " 100", "Mara 100"]);
        assert_eq!(of(l.ask(json!({ "op": "look", "as": "" })).unwrap()), [" 0"]);
        assert_eq!(l.ask(json!({ "op": "friends", "many": 1 })).unwrap()["friends"][0], json!({ "name": "Blue", "host": true, "in_call": false }));
        assert_eq!(l.ask(json!({ "op": "friends", "back": "me" })).unwrap()["friends"][1]["host"], true);
        assert!(f.did.lock().ends_with(&["Some(1) friends, None back".to_string(), "None friends, Some(\"me\") back".into()]), "{:?}", f.did.lock());
        f.did.lock().truncate(so_far);
        l.ask(json!({ "op": "say", "text": "Made it." })).unwrap();
        // What the person types comes to it while it listens; and nothing's lost that was typed a moment before.
        say.send("make the timer glow".into()).unwrap();
        assert_eq!(l.ask(json!({ "op": "listen", "seconds": 5 })).unwrap()["said"], "make the timer glow");
        assert_eq!(l.ask(json!({ "op": "listen", "seconds": 0.05 })).unwrap()["said"], Value::Null);
        assert_eq!(*f.did.lock(), ["Made game.js", "Changed game.js", "Made art/dot.gif", "pressed 10 20, 350ms", "said Made it.", "theirs again", "theirs again"], "(and it's theirs, each time it listens)");
        // What it hasn't been told comes with whatever's answered next (and with what couldn't be done too), and stays till it has been: once.
        *f.news.lock() = News { errors: vec!["b is not defined".into()], said: true, ..Default::default() };
        assert!(l.ask(json!({ "op": "read", "path": "nothing.js" })).is_err());
        *f.news.lock() = News { errors: vec!["nor is c".into()], ..Default::default() };
        l.ask(json!({ "op": "read", "path": "game.js" })).unwrap();
        assert_eq!(std::mem::take(&mut l.news), News { errors: vec!["b is not defined".into(), "nor is c".into()], ..Default::default() });
        l.ask(json!({ "op": "read", "path": "game.js" })).unwrap();
        assert_eq!(l.news, News::default());
        drop(l);
        soon("it's off the list", || door.guests().is_empty());
        // Nothing open: nothing to work on. And the door shut: nobody's on the line, and its file is gone.
        let mut l = Line::to(&c, "Claude").unwrap();
        // The person opens another project while it's at this one: what it asks for that isn't done to the other, and it's told. (It has an index.html too.)
        let first = l.open["id"].as_str().unwrap().to_string();
        assert!(l.ask(json!({ "op": "read", "path": "index.html", "project": first })).is_ok());
        let other = crate::studio::list(&c).into_iter().find(|p| p.name == "Another").unwrap();
        let (was, did) = (other.read("index.html").unwrap(), f.did.lock().len());
        *f.p.lock() = Some(other.clone());
        for q in [json!({ "op": "write", "path": "index.html", "text": "<p>the first one's" }), json!({ "op": "remove", "path": "index.html" }), json!({ "op": "say", "text": "Done." }), json!({ "op": "listen", "text": "Done.", "seconds": 0.05 })] {
            let mut q = q.clone();
            q["project"] = json!(first);
            let e = l.ask(q.clone()).unwrap_err().to_string();
            assert!(e.contains("has opened \"Another\"") && e.contains("studio_open"), "{q}: {e}");
            // (What's new in the other isn't told with that: it's for whoever's at that one.)
            *f.news.lock() = News { errors: vec!["the other's".into()], ..Default::default() };
            assert!(l.ask(q).is_err() && l.news == News::default() && !f.news.lock().errors.is_empty());
        }
        assert_eq!((other.read("index.html").unwrap(), f.did.lock().len()), (was, did), "and nothing was said there, or changed");
        let now = l.ask(json!({ "op": "open", "project": first })).unwrap();
        assert_eq!((now["name"].as_str(), now["id"].as_str()), (Some("Another"), Some(other.id.as_str())));
        assert!(l.ask(json!({ "op": "read", "path": "index.html", "project": other.id })).is_ok());
        *f.p.lock() = None;
        assert!(l.ask(json!({ "op": "open" })).unwrap_err().to_string().contains("No project is open"));
        drop(door);
        assert!(l.ask(json!({ "op": "open" })).is_err() && !file(&c).exists() && Line::to(&c, "Claude").is_none());
        let _ = std::fs::remove_dir_all(c);
    }

    /// A picture it made with a program of its own it leaves in the folder it's told of, and that's all there is of the PC's to be had by that road. And whoever comes in later is
    /// told what was said last.
    #[test]
    fn whats_left_on_the_step_is_taken_in() {
        let (c, f, _say) = there("step");
        let _door = Door::open(&c, f.clone(), || {}).unwrap();
        let mut l = Line::to(&c, "Claude").unwrap();
        let step = PathBuf::from(l.open["step"].as_str().unwrap());
        let dot = b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff\x2c\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02\x44\x01\x00\x3b";
        for given in ["dot.gif".to_string(), step.join("dot.gif").display().to_string()] {
            std::fs::write(step.join("dot.gif"), dot).unwrap();
            l.ask(json!({ "op": "write", "path": "art/dot.gif", "file": given })).unwrap();
            assert_eq!(l.ask(json!({ "op": "read", "path": "art/dot.gif" })).unwrap()["data"], b64::encode(dot));
            assert!(!step.join("dot.gif").exists(), "there's one of it");
        }
        let elsewhere = c.join("secret.gif");
        std::fs::write(&elsewhere, dot).unwrap();
        for given in [elsewhere.display().to_string(), "../../secret.gif".into(), "..".into(), " ".into(), "dot.gif".into()] {
            let e = l.ask(json!({ "op": "write", "path": "art/other.gif", "file": given })).unwrap_err().to_string();
            assert!(e.contains(&step.display().to_string()), "{given}: {e}");
        }
        assert!(elsewhere.exists() && l.ask(json!({ "op": "read", "path": "art/other.gif" })).is_err());
        assert!(l.ask(json!({ "op": "write", "path": "a.webp" })).is_err() && l.ask(json!({ "op": "write", "path": "a.webp", "file": "" })).is_err());
        let p = f.p.lock().clone().unwrap();
        let mut a = p.about();
        a.talk = (0..10).map(|n| crate::studio::Line { at: n, who: if n % 2 == 0 { Who::Me } else { Who::Did }, text: format!("line {n}") }).collect();
        p.keep_about(&a).unwrap();
        let talk = l.ask(json!({ "op": "open" })).unwrap()["talk"].clone();
        assert_eq!((talk.as_array().unwrap().len(), talk[0].as_str(), talk[7].as_str()), (8, Some("The person: line 2"), Some("(line 9)")));
        p.delete().unwrap();
        assert!(!step.exists());
        let _ = std::fs::remove_dir_all(c);
    }

    /// It thinks before it does anything, for minutes when it's a whole game: it's the same line all along, and it's seen to be at work.
    #[test]
    fn one_that_thinks_for_a_while_is_still_at_work() {
        let (c, f, _say) = there("thinks");
        let door = Door::open(&c, f.clone(), || {}).unwrap();
        let mut l = Line::to(&c, "Claude").unwrap();
        l.ask(json!({ "op": "open" })).unwrap();
        let its = door.guests()[0].id;
        std::thread::sleep(Duration::from_millis(5600));
        assert!(!l.gone(), "it was let go of");
        let g = door.guests();
        assert!(g.len() == 1 && g[0].id == its && g[0].works && !g[0].listens, "{g:?}");
        // (And for how long it's been at it.)
        assert!(g[0].at_it.is_some_and(|t| t.elapsed() > Duration::from_secs(5)), "{g:?}");
        l.ask(json!({ "op": "listen", "seconds": 0.05 })).unwrap();
        assert!(door.guests()[0].at_it.is_some_and(|t| t.elapsed() < Duration::from_secs(1)), "it began again with what it heard");
        let theirs = || f.did.lock().iter().filter(|d| *d == "theirs again").count();
        assert_eq!(theirs(), 1, "it listens: what it was at is theirs");
        l.ask(json!({ "op": "say", "text": "There it is." })).unwrap();
        assert!(door.guests()[0].works && theirs() == 1, "it's only said something");
        // Its goodbye: it's there, and at nothing any more, and what it tried is over. One that asks again is at work again; and gone, it's over too.
        l.ask(json!({ "op": "say", "text": "Have fun!", "done": true })).unwrap();
        let g = door.guests();
        assert!(!g[0].works && g[0].at_it.is_none() && !g[0].busy, "{g:?}");
        assert_eq!(theirs(), 2);
        l.ask(json!({ "op": "run" })).unwrap();
        assert!(door.guests()[0].works);
        let other = Line::to(&c, "Another AI").unwrap();
        drop(l);
        soon("it's the person's once whoever worked on it has gone", || theirs() == 3);
        drop((other, door));
        let _ = std::fs::remove_dir_all(c);
    }

    /// Whether somebody's still on the line is known at once (it's asked twice a second while they listen), what they've said meanwhile is still to be read, and
    /// it's waited for as before.
    #[test]
    fn whos_still_on_the_line_is_known_at_once() {
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let mut there = TcpStream::connect(door.local_addr().unwrap()).unwrap();
        let (here, _) = door.accept().unwrap();
        let t = Instant::now();
        assert!((0..20).all(|_| on_the_line(&here)));
        assert!(t.elapsed() < Duration::from_millis(250), "{:?}", t.elapsed());
        let says = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(60));
            writeln!(there, "a line").unwrap();
            there
        });
        let mut line = String::new();
        BufReader::new(here.try_clone().unwrap()).read_line(&mut line).unwrap();
        assert_eq!(line, "a line\n");
        drop(says.join().unwrap());
        soon("they've gone", || !on_the_line(&here));
    }

    /// It can't get at another project or anything else on the PC, nor give the app something it may use.
    #[test]
    fn it_gets_at_nothing_else() {
        let (c, f, _say) = there("else");
        std::fs::write(c.join("identity.key"), "secret").unwrap();
        let _door = Door::open(&c, f.clone(), || {}).unwrap();
        let mut l = Line::to(&c, "Claude").unwrap();
        for path in ["../another/index.html", "../../identity.key", "/etc/passwd", "C:\\Windows\\win.ini", "../trivia-night.json", "../_door.json"] {
            for q in [json!({ "op": "read", "path": path }), json!({ "op": "write", "path": path, "text": "x" }), json!({ "op": "remove", "path": path }), json!({ "op": "rename", "path": "index.html", "to": path })] {
                assert!(l.ask(q.clone()).is_err(), "{q}");
            }
        }
        assert_eq!(std::fs::read(c.join("identity.key")).unwrap(), b"secret");
        let with = |uses: &str| format!(r#"{{ "name": "Trivia Night", "version": "1.1", "summary": "Quick.", "uses": [{uses}] }}"#);
        let e = l.ask(json!({ "op": "write", "path": "app.json", "text": with(r#""saves", "internet""#) })).unwrap_err().to_string();
        assert!(e.contains("Ask for internet first"), "{e}");
        l.ask(json!({ "op": "write", "path": "app.json", "text": with(r#""saves""#) })).unwrap();
        assert!(l.ask(json!({ "op": "edit", "path": "app.json", "old": r#""saves""#, "new": r#""saves", "chat""# })).is_err());
        // (Nor by another name for the same file: on Windows these are.)
        for path in ["App.json", "APP.JSON", "app.json.", "app.json/", "app.json::$DATA"] {
            assert!(l.ask(json!({ "op": "write", "path": path, "text": with(r#""saves", "internet""#) })).is_err(), "{path}");
            assert!(l.ask(json!({ "op": "rename", "path": "index.html", "to": path })).is_err(), "{path}");
        }
        assert!(!String::from_utf8(f.p.lock().as_ref().unwrap().read("app.json").unwrap()).unwrap().contains("internet"));
        l.ask(json!({ "op": "write", "path": "a.txt", "text": "a".repeat(1_000_000) })).unwrap();
        assert!(l.ask(json!({ "op": "edit", "path": "a.txt", "old": "a", "new": "b".repeat(1_000_000), "all": true })).unwrap_err().to_string().contains("far too big"));
        assert_eq!(l.ask(json!({ "op": "may_use", "uses": ["internet"], "sites": ["api.rain.org"], "why": "for the weather" })).unwrap(), "no");
        assert!(l.ask(json!({ "op": "may_use", "uses": ["pings"] })).unwrap_err().to_string().contains("isn't something an app can use"));
        assert!(l.ask(json!({ "op": "may_use", "sites": ["127.0.0.1"] })).is_err());
        assert!(f.did.lock().contains(&r#"Claude asked for ["internet"] ["api.rain.org"]: for the weather"#.to_string()));
        let six: Vec<String> = (0..6).map(|i| format!("a{i}.org")).collect();
        assert!(l.ask(json!({ "op": "may_use", "uses": ["internet"], "sites": six })).unwrap_err().to_string().contains("5 sites at the most"));
        let _ = std::fs::remove_dir_all(c);
    }

    /// Whoever hasn't the word is shown the way out, a web page that tries included.
    #[test]
    fn nobody_without_the_word() {
        let (c, f, _say) = there("word");
        let door = Door::open(&c, f, || {}).unwrap();
        for first in ["{\"word\":\"\"}\n".to_string(), format!("{{\"word\":\"{}\"}}\n", "0".repeat(48)), "GET / HTTP/1.1\r\n\r\n".into(), "\n".into()] {
            let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, door.port)).unwrap();
            s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            s.write_all(first.as_bytes()).unwrap();
            let mut got = Vec::new();
            let _ = s.read_to_end(&mut got);
            assert!(got.is_empty(), "{first:?} was answered: {}", String::from_utf8_lossy(&got));
        }
        assert!(door.guests().is_empty());
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(file(&c)).unwrap().permissions()) & 0o777, 0o600);
        let _ = std::fs::remove_dir_all(c);
    }
}
