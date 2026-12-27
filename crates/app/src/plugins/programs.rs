//! Programs from the Pyr Library open inside Pyr. Pyr starts the program and, on Windows,
//! takes its window in: no frame or taskbar button of its own, kept right over the program's
//! page in Pyr's window (moving, resizing, minimizing and hiding to the tray with Pyr), and
//! closed when Pyr quits. Pop out puts it back on its own.
//!
//! The program's window stays a window of its own (owned by Pyr's) rather than becoming part
//! of Pyr's, so nothing Pyr draws can go over it: it steps aside while a menu or dialog is
//! open, and has a hole in it where a notice or a call ringing is. Elsewhere (there are no programs for
//! Linux yet) a program opens in a window of its own, as before.

use std::collections::VecDeque;
use std::io::{BufRead, Write};
use std::process::Child;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{self, Rect};
use serde_json::{Value, json};

use super::install::{InstalledPlugin, Launch};

/// What a program asked Pyr for, on its standard output (a line `@pyr {json}`).
#[derive(Clone, Debug, PartialEq)]
pub enum Asked {
    /// Invite a friend to its room (0.13.15): they get a direct message with Join.
    Invite { uid: String, room: String },
    /// Close it, update it from the Library and open it again, in `room` (0.13.27).
    Update { room: Option<String> },
    /// Pyr Prop Bets' own window, on the server showing in Pyr (answered for that program only).
    Prop(PropAsk),
    /// (0.17.1) It has something to show: it needn't be waited for any longer (`veil`).
    Ready,
}

/// What Pyr Prop Bets' own window asks of the server showing in Pyr: as a prop's card in chat does.
#[derive(Clone, Debug, PartialEq)]
pub enum PropAsk {
    Bet { id: u64, outcome: usize, chips: u64, min_shares: f64 },
    CashOut { id: u64, outcome: usize },
    Open { channel: i64, question: String, outcomes: Vec<String>, depth: u64, closes_in: u64, category: String },
    Settle { id: u64, outcome: usize },
    Void { id: u64 },
    /// Every prop again (the window's Refresh).
    Refresh,
    /// The window says which way it's told of props (0.15's: 2, only what changed each time;
    /// one that never says is told every prop each time, as 0.14's is).
    Hello { v: u32 },
    /// One prop looked up now, with how its odds went (the window showing it).
    Look { id: u64 },
    /// The server's best at props over so many days (0: since ever).
    Stats { days: u32 },
    /// How the casino's own props stand on the server, or (`set`) turning them on or off
    /// there: which categories, how deep.
    Auto { set: Option<pyr_poker::props::PropAutoSet> },
    /// A prop's card posted in the channel showing in Pyr.
    Share { id: u64 },
    /// A parlay placed (0.16): its legs (each prop and the outcome picked), the stake, and
    /// what the window showed it to pay, less a little.
    Parlay { legs: Vec<(u64, usize)>, chips: u64, min_pays: f64 },
}

/// A line from a program, if it asks Pyr for something.
pub fn asked(line: &str) -> Option<Asked> {
    let v: Value = serde_json::from_str(line.trim_end().strip_prefix("@pyr ")?).ok()?;
    let text = |k: &str| v[k].as_str().map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && s.len() <= 64);
    let num = |k: &str| v[k].as_u64();
    let outcome = || num("outcome").filter(|o| (*o as usize) < pyr_poker::props::MAX_OUTCOMES).map(|o| o as usize);
    match v["op"].as_str()? {
        "invite" => Some(Asked::Invite { uid: text("uid")?, room: text("room")? }),
        "update" => Some(Asked::Update { room: text("room") }),
        "ready" => Some(Asked::Ready),
        "prop_bet" => {
            let min_shares = v["min_shares"].as_f64().filter(|s| s.is_finite() && *s >= 0.0)?;
            Some(Asked::Prop(PropAsk::Bet { id: num("id")?, outcome: outcome()?, chips: num("chips")?, min_shares }))
        }
        "prop_cash_out" => Some(Asked::Prop(PropAsk::CashOut { id: num("id")?, outcome: outcome()? })),
        "prop_open" => {
            let question = v["question"].as_str().map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && s.chars().count() <= 300)?;
            let outcomes: Vec<String> = v["outcomes"].as_array()?.iter().filter_map(|o| o.as_str()).map(|o| o.trim().chars().take(80).collect()).collect();
            if outcomes.len() > pyr_poker::props::MAX_OUTCOMES {
                return None;
            }
            let category = text("category").map(|c| pyr_poker::props::category_id(&c)).unwrap_or_default();
            Some(Asked::Prop(PropAsk::Open { channel: v["channel"].as_i64()?, question, outcomes, depth: num("depth")?, closes_in: num("closes_in").unwrap_or(0), category }))
        }
        "prop_settle" => Some(Asked::Prop(PropAsk::Settle { id: num("id")?, outcome: outcome()? })),
        "prop_void" => Some(Asked::Prop(PropAsk::Void { id: num("id")? })),
        "props_refresh" => Some(Asked::Prop(PropAsk::Refresh)),
        "props_hello" => Some(Asked::Prop(PropAsk::Hello { v: num("v").filter(|v| *v <= 1000)? as u32 })),
        "prop_look" => Some(Asked::Prop(PropAsk::Look { id: num("id")? })),
        "prop_stats" => Some(Asked::Prop(PropAsk::Stats { days: num("days").unwrap_or(0).min(3650) as u32 })),
        "prop_auto" => {
            let set = match &v["set"] {
                Value::Null => None,
                set => {
                    let off: Vec<String> = set["off"].as_array().map(|a| a.iter().filter_map(|c| c.as_str()).take(64).map(pyr_poker::props::category_id).collect()).unwrap_or_default();
                    Some(pyr_poker::props::PropAutoSet { on: set["on"].as_bool()?, off, depth: set["depth"].as_u64().unwrap_or(0) })
                }
            };
            Some(Asked::Prop(PropAsk::Auto { set }))
        }
        "prop_share" => Some(Asked::Prop(PropAsk::Share { id: num("id")? })),
        "parlay_place" => {
            // (Each leg as [prop, outcome]; one that's half-said undoes the lot.)
            let legs: Vec<(u64, usize)> = v["legs"]
                .as_array()?
                .iter()
                .map(|l| Some((l.get(0)?.as_u64()?, l.get(1)?.as_u64().filter(|o| (*o as usize) < pyr_poker::props::MAX_OUTCOMES)? as usize)))
                .collect::<Option<_>>()?;
            if !(pyr_poker::props::PARLAY_MIN_LEGS..=pyr_poker::props::PARLAY_MAX_LEGS).contains(&legs.len()) {
                return None;
            }
            let min_pays = v["min_pays"].as_f64().filter(|s| s.is_finite() && *s >= 0.0)?;
            Some(Asked::Prop(PropAsk::Parlay { legs, chips: num("chips")?, min_pays }))
        }
        _ => None,
    }
}

/// Lines a program writes to its errors that go into pyr.log, a minute at most.
const ERRORS_LOGGED: u32 = 20;

/// Pyr's side of talking to a program (0.13.15): lines for its input, what it asked, and the
/// last things it wrote to its errors (said if it closes by mistake).
struct Bridge {
    to: std::sync::mpsc::Sender<String>,
    asked: Arc<Mutex<Vec<Asked>>>,
    errors: Arc<Mutex<VecDeque<String>>>,
}

impl Bridge {
    /// Threads for the program's input, output and errors (each ends when the program does).
    fn start(child: &mut Child, id: &str, repaint: Arc<dyn Fn() + Send + Sync>) -> Bridge {
        let (to, rx) = std::sync::mpsc::channel::<String>();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let errors = Arc::new(Mutex::new(VecDeque::new()));
        if let Some(mut input) = child.stdin.take() {
            let _ = std::thread::Builder::new().name("program-bridge".into()).spawn(move || {
                for line in rx {
                    if writeln!(input, "{line}").and_then(|_| input.flush()).is_err() {
                        break;
                    }
                }
            });
        }
        if let Some(out) = child.stdout.take() {
            let (asked, id) = (asked.clone(), id.to_string());
            let _ = std::thread::Builder::new().name("program-bridge-out".into()).spawn(move || {
                for line in std::io::BufReader::new(out).lines() {
                    let Ok(line) = line else { break };
                    match asked_line(&line) {
                        Some(Some(a)) => {
                            tracing::info!(program = %id, ?a, "a program asked Pyr");
                            asked.lock().unwrap_or_else(|e| e.into_inner()).push(a);
                            repaint();
                        }
                        Some(None) => tracing::info!(program = %id, "a program asked Pyr for something it doesn't do: {line}"),
                        None => {}
                    }
                }
            });
        }
        if let Some(err) = child.stderr.take() {
            let (errors, id) = (errors.clone(), id.to_string());
            let _ = std::thread::Builder::new().name("program-errors".into()).spawn(move || {
                // (Into pyr.log too, a few a minute: what a program said before it stopped
                // responding goes along with a bug report.)
                let mut minute = (Instant::now(), 0u32);
                for line in std::io::BufReader::new(err).lines() {
                    let Ok(line) = line else { break };
                    if minute.0.elapsed() >= Duration::from_secs(60) {
                        if minute.1 > ERRORS_LOGGED {
                            tracing::info!(program = %id, "it said {} more lines in that minute", minute.1 - ERRORS_LOGGED);
                        }
                        minute = (Instant::now(), 0);
                    }
                    minute.1 += 1;
                    if minute.1 <= ERRORS_LOGGED {
                        tracing::info!(program = %id, "it says: {}", line.chars().take(300).collect::<String>());
                    }
                    let mut e = errors.lock().unwrap_or_else(|e| e.into_inner());
                    if e.len() >= 12 {
                        e.pop_front();
                    }
                    e.push_back(line.chars().take(300).collect());
                }
            });
        }
        Bridge { to, asked, errors }
    }
}

/// A line of a program's output: not for Pyr (`None`), or what it asks (`Some(None)`: Pyr
/// doesn't do that).
fn asked_line(line: &str) -> Option<Option<Asked>> {
    line.starts_with("@pyr ").then(|| asked(line))
}

/// A program Pyr started.
pub struct Program {
    pub id: String,
    pub name: String,
    child: Child,
    pub started: Instant,
    /// Out on its own (Pop out): Pyr leaves its window alone.
    pub popped: bool,
    bridge: Bridge,
    /// What it was last told of my friends (so it's told again only when that changes), and
    /// when it was last told of its newest version (`pyr`).
    told_friends: Option<String>,
    told_pyr: Option<(Instant, String)>,
    /// Closing to be updated (0.13.27): opened again after, in this room.
    pub updating: Option<Option<String>>,
    /// Closed from Pyr (its Close in the rail): not by mistake, however it ends (on Linux it's
    /// ended outright).
    closing: bool,
    #[cfg(windows)]
    win: win::Embedded,
}

impl Program {
    /// Its window has been found and taken in (or it's out on its own).
    pub fn ready(&self) -> bool {
        #[cfg(windows)]
        {
            self.popped || self.win.hwnd.is_some()
        }
        #[cfg(not(windows))]
        {
            true
        }
    }

    /// (0.17.1) It's opening, out of sight, and there's something of it to see now: it may come up.
    pub fn drawn(&self) -> bool {
        #[cfg(windows)]
        {
            !self.popped && self.win.drawn()
        }
        #[cfg(not(windows))]
        {
            false
        }
    }

    /// It comes up, out of this picture if there is one.
    pub fn comes_up(&mut self, _picture: Option<super::veil::Picture>) {
        #[cfg(windows)]
        self.win.comes_up(_picture);
    }

    /// Its window in Pyr's isn't responding (Windows' own test: nothing taken from its
    /// messages for 5 seconds).
    pub fn hung(&self) -> bool {
        #[cfg(windows)]
        {
            !self.popped && self.win.hung()
        }
        #[cfg(not(windows))]
        {
            false
        }
    }

    /// Opening for a while now with no window to show (it may have one Pyr can't find).
    pub fn slow(&self) -> bool {
        !self.ready() && self.started.elapsed() > Duration::from_secs(20)
    }
}

/// What Pyr shows over a program's page.
#[derive(Default, Clone)]
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Overlays {
    /// A dialog, menu or picture is open: the program steps aside altogether.
    pub covering: bool,
    /// Notices, a call ringing: these are over the program.
    pub cards: Vec<Card>,
}

/// Something that's drawn over a program: where, and how round its corners are (points).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    pub rect: Rect,
    pub round: f32,
}

#[derive(Default)]
pub struct Programs {
    pub open: Vec<Program>,
}

/// What a program that's just been started is under till it's open: nothing's seen of its window (`veil`).
#[cfg(windows)]
pub type Begun = Option<super::veil::Opening>;
#[cfg(not(windows))]
pub type Begun = ();

/// Starts an installed program, once all its files have been looked at: Hearthbound's are half a gigabyte, so never on the window's own thread (all of Pyr stood still for it, from the
/// click on: 0.17.1).
pub fn begin(dir: &std::path::Path, p: &InstalledPlugin, launch: &Launch, _repaint: Arc<dyn Fn() + Send + Sync>) -> Result<(Child, Begun), String> {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut child = super::install::spawn(dir, p, launch)?;
    #[cfg(windows)]
    {
        win::adopt(&child);
        // (Pyr was quit while its files were looked at: it's not to be left behind, with nobody to show it. Nor if that's in the moment before it's taken on: it's among those that end
        // with Pyr from here on.)
        win::begun(child.id());
        if win::closed_already() {
            let _ = child.kill();
            let_go_of(&child);
            return Err(format!("{} wasn't opened: Pyr is closing.", p.name));
        }
        let begun = crate::tray::main_window().map(|m| super::veil::Opening::begins(child.id(), m.0 as isize, _repaint));
        Ok((child, begun))
    }
    #[cfg(not(windows))]
    Ok((child, ()))
}

/// It's ended, before it was ever taken on.
pub(super) fn let_go_of(_child: &Child) {
    #[cfg(windows)]
    win::not_begun(_child.id());
}

/// Whether a program ended with this code was ended by Windows itself, as it shut down or its user signed out (0.16.29: Pyr said
/// "Pyropoly closed by mistake (1073807364)" as the PC was turned off, and sent it in as a bug). DBG_TERMINATE_PROCESS, and
/// STATUS_DLL_INIT_FAILED_LOGOFF, which one that was starting then ends with.
fn ended_with_windows(code: i32) -> bool {
    [0x4001_0004, 0xC000_026Bu32 as i32].contains(&code)
}

impl Programs {
    pub fn get(&self, id: &str) -> Option<&Program> {
        self.open.iter().find(|p| p.id == id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut Program> {
        self.open.iter_mut().find(|p| p.id == id)
    }

    /// Whether it's open already: then it's told to join `launch.join`, if that's given.
    pub fn open_already(&self, id: &str, launch: &Launch) -> bool {
        if self.get(id).is_none() {
            return false;
        }
        if let Some(room) = &launch.join {
            self.tell(id, json!({"op": "join", "room": room}));
        }
        true
    }

    /// Takes on a program that's just been started (`begun`): inside Pyr on Windows.
    pub fn take_on(&mut self, mut child: Child, p: &InstalledPlugin, begun: Begun, repaint: Arc<dyn Fn() + Send + Sync>) {
        #[cfg(windows)]
        win::set_repaint(repaint.clone());
        #[cfg(not(windows))]
        let _ = begun;
        let bridge = Bridge::start(&mut child, &p.id, repaint);
        self.open.push(Program {
            id: p.id.clone(),
            name: p.name.clone(),
            started: Instant::now(),
            popped: !cfg!(windows),
            bridge,
            told_friends: None,
            told_pyr: None,
            updating: None,
            closing: false,
            #[cfg(windows)]
            win: win::Embedded::new(child.id(), begun),
            child,
        });
    }

    /// Tells a program something (a line to its input): see `pyr.rs` in Pyropoly for what it
    /// understands (`friends`, `join`, `invited`, `pyr`).
    pub fn tell(&self, id: &str, v: Value) {
        if let Some(p) = self.get(id) {
            let _ = p.bridge.to.send(v.to_string());
        }
    }

    /// A way to tell a program something later, from another thread.
    pub fn teller(&self, id: &str) -> Option<std::sync::mpsc::Sender<String>> {
        self.get(id).map(|p| p.bridge.to.clone())
    }

    /// What open programs asked for since the last call: (program, what).
    pub fn take_asked(&mut self) -> Vec<(String, Asked)> {
        let mut out = Vec::new();
        for p in &self.open {
            for a in std::mem::take(&mut *p.bridge.asked.lock().unwrap_or_else(|e| e.into_inner())) {
                #[cfg(windows)]
                if a == Asked::Ready {
                    p.win.says_so();
                    continue;
                }
                out.push((p.id.clone(), a));
            }
        }
        out
    }

    /// Tells every open program my name and friends (`friends` list: uid, name, online),
    /// when that changed since it was last told.
    pub fn tell_friends(&mut self, me: &str, friends: &[(String, String, bool)]) {
        let list: Vec<Value> = friends.iter().map(|(uid, name, online)| json!({"uid": uid, "name": name, "online": online})).collect();
        let line = json!({"op": "friends", "me": me, "list": list}).to_string();
        for p in &mut self.open {
            if p.told_friends.as_deref() != Some(line.as_str()) {
                let _ = p.bridge.to.send(line.clone());
                p.told_friends = Some(line.clone());
            }
        }
    }

    /// Tells a program what Pyr can do for it and the Library's newest version of it (0.13.27):
    /// when it opens, when that version changes, and every ten minutes.
    pub fn tell_newest(&mut self, newest: &dyn Fn(&str) -> Option<String>) {
        for p in &mut self.open {
            let Some(v) = newest(&p.id) else { continue };
            let due = p.told_pyr.as_ref().is_none_or(|(at, was)| *was != v || at.elapsed() > Duration::from_secs(600));
            if due {
                let _ = p.bridge.to.send(json!({"op": "pyr", "can": ["update"], "version": v}).to_string());
                p.told_pyr = Some((Instant::now(), v));
            }
        }
    }

    /// Each frame: programs that quit are let go of (their names returned), new ones' windows
    /// are found and taken in, and each is put where it goes: `shown` over `area` (points, in
    /// Pyr's window), clear of `over`; the others hidden.
    pub fn step(&mut self, ctx: &egui::Context, shown: Option<&str>, area: Option<Rect>, over: &Overlays) -> Vec<Closed> {
        let mut closed = Vec::new();
        self.open.retain_mut(|p| match p.child.try_wait() {
            Ok(None) => true,
            status => {
                #[cfg(windows)]
                {
                    p.win.forget();
                    win::not_begun(p.win.pid);
                }
                let exit = status.ok().flatten();
                let ok = exit.is_some_and(|s| s.success());
                let code = exit.and_then(|s| s.code());
                let errors: Vec<String> = p.bridge.errors.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().collect();
                let fine = ok || p.updating.is_some() || p.closing || code.is_some_and(ended_with_windows);
                if fine {
                    tracing::info!(program = %p.id, "{} closed", p.name);
                } else {
                    tracing::warn!(program = %p.id, ?code, "{} closed by mistake after {} s; its last errors: {}", p.name, p.started.elapsed().as_secs(), errors.join(" | "));
                }
                closed.push(Closed { id: p.id.clone(), name: p.name.clone(), mistake: !fine, code, errors, updating: p.updating.clone() });
                false
            }
        });
        #[cfg(windows)]
        {
            let ppp = ctx.pixels_per_point();
            for p in &mut self.open {
                if p.popped {
                    continue;
                }
                let here = (shown == Some(p.id.as_str())).then_some(area).flatten();
                let place = here.filter(|a| !over.covering && a.width() > 40.0 && a.height() > 40.0);
                p.win.step(place.map(|a| a * ppp), place.map(|a| holes(a, &over.cards, ppp)).unwrap_or_default());
            }
            // (One that's opening has no window here yet, and ends with Pyr all the same.)
            win::set_embedded(self.open.iter().filter(|p| !p.popped).filter(|p| p.win.hwnd.is_some() || p.win.is_opening()).map(|p| (p.win.hwnd.unwrap_or(0), p.win.pid, p.win.cut_down())).collect());
        }
        #[cfg(not(windows))]
        let _ = (ctx, shown, area, over);
        closed
    }

    /// Puts a program's window back on its own, with its frame and taskbar button.
    pub fn pop_out(&mut self, id: &str) {
        if let Some(p) = self.open.iter_mut().find(|p| p.id == id) {
            #[cfg(windows)]
            {
                p.win.release();
                win::not_begun(p.win.pid);
            }
            p.popped = true;
        }
    }

    /// Takes a popped-out program back in.
    pub fn pop_in(&mut self, id: &str) {
        if let Some(p) = self.open.iter_mut().find(|p| p.id == id) {
            if cfg!(windows) {
                p.popped = false;
            }
        }
    }

    /// Closes a program to update it (0.13.27): it's opened again after, in `room`.
    pub fn close_to_update(&mut self, id: &str, room: Option<String>) {
        if let Some(p) = self.open.iter_mut().find(|p| p.id == id) {
            p.updating = Some(room);
        }
        self.close(id);
    }

    /// Ends a program that wouldn't close when asked.
    pub fn kill(&mut self, id: &str) {
        if let Some(p) = self.open.iter_mut().find(|p| p.id == id) {
            let _ = p.child.kill();
        }
    }

    /// Closes a program (asks it to, like its own close button would; it goes once it has).
    /// One that isn't responding can't hear that: it's ended (Blue, Nov 19: "Pyr Prop bets is
    /// just frozen", and its Close did nothing).
    pub fn close(&mut self, id: &str) {
        if let Some(p) = self.open.iter_mut().find(|p| p.id == id) {
            p.closing = true;
            // (One that's opening has nothing to ask about, and there may be no window of it to ask.)
            #[cfg(windows)]
            if p.win.hung() {
                tracing::warn!(program = %p.id, "{} isn't responding: Close ends it", p.name);
                let _ = p.child.kill();
            } else if p.win.is_opening() || !p.win.close() {
                let _ = p.child.kill();
            }
            #[cfg(not(windows))]
            let _ = p.child.kill();
        }
    }

    /// Pyr is quitting: close every program it took in. One that's still open after a moment
    /// (asking whether to save something, say) is put out on its own to finish, rather than
    /// ended; one that's stopped responding is ended.
    pub fn close_all(&mut self) {
        // (Done already from the tray's Quit or the installer: see `close_all_now`.)
        #[cfg(windows)]
        if win::closed_already() {
            return;
        }
        // (And those that have been started this very moment.)
        #[cfg(windows)]
        win::ends_begun();
        #[cfg(windows)]
        for p in &mut self.open {
            // (One that's opening: nobody's seen it, and it'd go on with no window to be seen and no button for it.)
            if !p.popped && (p.win.is_opening() || !p.win.close()) {
                let _ = p.child.kill();
            }
        }
        let until = Instant::now() + Duration::from_millis(1500);
        for p in &mut self.open {
            if p.popped {
                continue;
            }
            while Instant::now() < until && matches!(p.child.try_wait(), Ok(None)) {
                std::thread::sleep(Duration::from_millis(50));
            }
            if !matches!(p.child.try_wait(), Ok(None)) {
                continue;
            }
            #[cfg(windows)]
            {
                if p.win.hung() {
                    let _ = p.child.kill();
                } else {
                    p.win.release();
                    p.popped = true;
                }
            }
            #[cfg(not(windows))]
            let _ = p.child.kill();
        }
        // (What's still open stays open after Pyr.)
        #[cfg(windows)]
        win::let_go();
    }
}

/// A program that closed (see `Programs::step`).
#[derive(Clone, Debug)]
pub struct Closed {
    pub id: String,
    pub name: String,
    /// It ended with an error (not by itself, not for an update).
    pub mistake: bool,
    pub code: Option<i32>,
    /// The last things it wrote to its errors.
    pub errors: Vec<String>,
    /// It closed to be updated: opened again after, in this room.
    pub updating: Option<Option<String>>,
}

/// (0.17.2) A part of a program's page that Pyr's own window is seen through, in pixels from the page's top left corner.
///
/// A program's window is over Pyr's, so what Pyr draws there isn't seen. Till 0.17.1 the program was made smaller for a notice, over the whole width of its page, and bigger again after
/// it. Blue, Dec 26, Hearthbound open: "when hearthbound opens or someone messages me Hearthbound cuts off the bottom to show me some message, this looks terrible". Now it's left as
/// big as it is, and its window has a hole the shape of the notice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Hole {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    /// How round its corners are.
    pub round: i32,
}

/// The holes for these, in a page that's at `area` (points; `zoom` pixels each).
#[cfg_attr(not(windows), allow(dead_code))]
fn holes(area: Rect, cards: &[Card], zoom: f32) -> Vec<Hole> {
    // (Its page is put on whole pixels, and so are these: right round the card, with the soft edge it's drawn with.)
    let (x, y) = ((area.min.x * zoom).round(), (area.min.y * zoom).round());
    let over = cards.iter().filter(|c| c.rect.is_positive() && c.rect.intersects(area));
    let mut all: Vec<Hole> = Vec::new();
    for c in over {
        let r = c.rect * zoom;
        let h = Hole { left: (r.min.x.floor() - x) as i32, top: (r.min.y.floor() - y) as i32, right: (r.max.x.ceil() - x) as i32, bottom: (r.max.y.ceil() - y) as i32, round: (c.round * zoom).round().max(0.0) as i32 };
        if !all.contains(&h) {
            all.push(h);
        }
    }
    all
}

/// What's left of a program's frame around the part it draws in, in pixels (Windows still draws
/// it): some programs keep a frame Pyr can't take off, like an undecorated window that keeps
/// room for its shadow. Pyr makes such a window that much bigger, so the part the program
/// draws in fills the page to its edges, and cuts the rest off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub(super) struct Insets {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Insets {
    /// The most a frame (a title bar included, on a big screen) could be.
    const MAX: i32 = 200;

    /// From the window's outer rectangle and its own area's, both (left, top, right, bottom)
    /// on the screen. Anything odd (the window moving between the two looks, say) is none.
    fn measured(window: (i32, i32, i32, i32), client: (i32, i32, i32, i32)) -> Insets {
        let i = Insets { left: client.0 - window.0, top: client.1 - window.1, right: window.2 - client.2, bottom: window.3 - client.3 };
        let ok = |v: i32| (0..=Insets::MAX).contains(&v);
        if ok(i.left) && ok(i.top) && ok(i.right) && ok(i.bottom) { i } else { Insets::default() }
    }

    pub fn is_none(&self) -> bool {
        *self == Insets::default()
    }

    /// The window's rectangle (x, y, width, height) that puts the part it draws in on `target`.
    pub fn around(&self, target: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
        (target.0 - self.left, target.1 - self.top, target.2 + self.left + self.right, target.3 + self.top + self.bottom)
    }
}

/// Pyr hid to the tray (Windows): hide the programs with it (a window it owns doesn't hide by
/// itself). They're put back by the next frame once Pyr's window is back.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn hide_all() {
    #[cfg(windows)]
    win::hide_all();
}

/// Pyr is quitting (or updating) from outside the window's frames (the tray icon's Quit, the
/// installer): close the programs it took in, and end any that won't close.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn close_all_now() {
    #[cfg(windows)]
    win::close_all_now();
}

/// The window in front is one of the programs Pyr took in (so Pyr counts as in front).
#[cfg(windows)]
pub fn is_embedded(hwnd: isize) -> bool {
    win::is_embedded(hwnd)
}

#[cfg(windows)]
pub(super) mod win {
    //! The Windows side: finding a program's window, taking it in, and keeping it in place.

    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::{Arc, Mutex};

    use eframe::egui::Rect;
    use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DwmSetWindowAttribute};
    use windows::Win32::Graphics::Gdi::{
        ClientToScreen, CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, GetMonitorInfoW, HRGN, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, RGN_DIFF,
        SetWindowRgn,
    };
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_BREAKAWAY_OK, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectExtendedLimitInformation, SetInformationJobObject,
    };
    use windows::Win32::System::Threading::{GetCurrentProcessId, OpenProcess, PROCESS_TERMINATE, TerminateProcess};
    use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
    use windows::Win32::UI::WindowsAndMessaging::{
        CHILDID_SELF, EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_SHOW, EnumWindows, GA_ROOT, GW_OWNER, GWL_EXSTYLE, GWL_STYLE, GWLP_HWNDPARENT,
        GetAncestor, GetClassNameW, GetClientRect, GetMenu, GetWindow, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, IsHungAppWindow, IsWindow, IsWindowVisible, IsZoomed, OBJID_WINDOW, PostMessageW, SW_HIDE, SW_SHOWNA,
        SW_SHOWNOACTIVATE, SWP_ASYNCWINDOWPOS, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, ShowWindow, ShowWindowAsync, WINEVENT_OUTOFCONTEXT, WM_CLOSE,
        WS_CAPTION, WS_EX_APPWINDOW, WS_EX_CLIENTEDGE, WS_EX_DLGMODALFRAME, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
        WS_EX_WINDOWEDGE, WS_HSCROLL, WS_MAXIMIZE, WS_MAXIMIZEBOX, WS_MINIMIZE, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME, WS_VISIBLE,
        WS_VSCROLL,
    };
    use windows::core::{BOOL, PCWSTR};

    use super::{Hole, Insets};
    use super::super::veil::{Coming, Opening, Picture, STARTING, answers};

    /// The frame, title bar and their buttons: what comes off a program's window.
    const FRAME: u32 = WS_CAPTION.0 | WS_THICKFRAME.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0;

    fn hwnd(h: isize) -> HWND {
        HWND(h as *mut core::ffi::c_void)
    }

    /// What of a program's window is there: its page (that much of a frame in from the window's own edges, and so big), but for the holes in it.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Cut {
        pub inset: Insets,
        pub width: i32,
        pub height: i32,
        pub holes: Vec<Hole>,
    }

    impl Cut {
        /// As Windows is told of it. (Who's given it has it to free, or gives it to a window.)
        pub fn region(&self) -> HRGN {
            let i = &self.inset;
            unsafe {
                let all = CreateRectRgn(i.left, i.top, i.left + self.width, i.top + self.height);
                for h in &self.holes {
                    // (Windows leaves the last row and column of a round one out.)
                    let (l, t, r, b) = (i.left + h.left, i.top + h.top, i.left + h.right, i.top + h.bottom);
                    let hole = if h.round > 1 { CreateRoundRectRgn(l, t, r + 1, b + 1, h.round * 2, h.round * 2) } else { CreateRectRgn(l, t, r, b) };
                    let _ = CombineRgn(Some(all), Some(all), Some(hole), RGN_DIFF);
                    let _ = DeleteObject(hole.into());
                }
                all
            }
        }
    }

    /// One program's window.
    pub struct Embedded {
        pub pid: u32,
        pub hwnd: Option<isize>,
        /// Its styles before Pyr took it in (put back by Pop out).
        styles: Option<(isize, isize)>,
        /// Where it was put last (screen pixels), and whether it's showing.
        placed: Option<(i32, i32, i32, i32)>,
        showing: bool,
        /// What's left of its frame (see `Insets`), and what its window's cut down to, if it is.
        inset: Insets,
        clipped: Option<Cut>,
        /// Told when its windows show, hide or move (see `program_changed`).
        hook: isize,
        /// Its window has been shown in its page since it was taken in; it was hidden when
        /// it was (opening hidden), and when that was.
        shown_once: bool,
        taken_hidden: bool,
        taken_at: Option<std::time::Instant>,
        /// The window it had before it showed another, and when (see `let_go_of_old`).
        let_go: Option<(isize, std::time::Instant)>,
        /// Since when its window hasn't been responding (said in pyr.log as it starts and ends).
        hung_since: Option<std::time::Instant>,
        /// How many times it put its frame back since it was taken in (said in pyr.log the first
        /// time and every hundredth: each time it's taken off, the program is made to wait for
        /// Pyr, and its window to change size).
        frame_back: u32,
        /// (0.17.1) It's opening, out of sight: all that's done with its window till it's open is done there.
        opening: Option<Opening>,
        /// It's coming up: till that's over, what its window's cut down to isn't for here to say.
        coming: Option<Coming>,
    }

    impl Drop for Embedded {
        fn drop(&mut self) {
            self.unwatch();
        }
    }

    impl Embedded {
        pub fn new(pid: u32, opening: Option<Opening>) -> Embedded {
            Embedded { pid, opening, hwnd: None, styles: None, placed: None, showing: false, inset: Insets::default(), clipped: None, hook: 0, shown_once: false, taken_hidden: false, taken_at: None, let_go: None, hung_since: None, frame_back: 0, coming: None }
        }

        /// `place`: where it goes (physical pixels in Pyr's window), or hidden. `holes`: where Pyr's own window is seen through it.
        pub fn step(&mut self, place: Option<Rect>, holes: Vec<Hole>) {
            let Some(main) = crate::tray::main_window() else { return };
            if let Some(o) = &self.opening {
                o.goes(place.map(|r| {
                    let mut at = POINT { x: r.min.x.round() as i32, y: r.min.y.round() as i32 };
                    let _ = unsafe { ClientToScreen(main, &mut at) };
                    (at.x, at.y, r.width().round() as i32, r.height().round() as i32)
                }));
                // (They've gone elsewhere, and nobody's there to see it come up: it's there when they're back.)
                if place.is_none() && o.ready() {
                    self.comes_up(None);
                }
                return;
            }
            if self.hwnd.is_some_and(|h| unsafe { !IsWindow(Some(hwnd(h))).as_bool() }) {
                tracing::info!(pid = self.pid, "a program's window closed: looking for its next one");
                self.forget();
            }
            self.watch();
            // Its windows are looked at every step: the one to take in when there's none yet,
            // and a window of its own showing outside Pyr when the program shows its game there
            // (0.13.9): as it starts, after a hidden first one (Torch & Conquer does), or once
            // it hid the one in its page. A window it opens beside the one in its page later (a
            // browser's, say) stays its own.
            let let_go = self.let_go.filter(|(_, at)| at.elapsed() < std::time::Duration::from_secs(2)).map(|(h, _)| h);
            let found = find_window(self.pid).filter(|(h, _)| Some(*h) != let_go);
            let starting = self.taken_hidden && self.taken_at.is_some_and(|t| t.elapsed() < STARTING);
            match (self.hwnd, found) {
                (None, Some((h, _))) => {
                    tracing::info!(pid = self.pid, window = %describe(hwnd(h)), "taking a program's window in");
                    self.take_in(h, main);
                }
                (None, None) => return,
                (Some(a), Some((h, true))) if starting || (unsafe { !IsWindowVisible(hwnd(a)).as_bool() } && (self.showing || !self.shown_once)) => {
                    tracing::info!(pid = self.pid, window = %describe(hwnd(h)), "a program shows a window of its own outside Pyr: taking that one in");
                    self.let_go_of_old();
                    self.take_in(h, main);
                }
                (Some(_), _) => {}
            }
            let Some(h) = self.hwnd else { return };
            let w = hwnd(h);
            // Not responding: leave it alone until it is again (anything asked of its window
            // would wait for it), and gone full screen (a video, say): until it's back (shown
            // whole meanwhile). Before Pyr has put it anywhere, a window as big as the screen
            // is only how it started (on a small screen, say): it goes in its page.
            if hung(w) {
                if self.hung_since.is_none() {
                    self.hung_since = Some(std::time::Instant::now());
                    tracing::warn!(pid = self.pid, "a program's window isn't responding ({}): {}", memory_of(self.pid), describe(w));
                }
                return;
            }
            if let Some(t) = self.hung_since.take() {
                tracing::info!(pid = self.pid, "a program's window is responding again, after {} s ({})", t.elapsed().as_secs() + 5, memory_of(self.pid));
            }
            if self.placed.is_some() && fullscreen(w) {
                self.clip(w, None);
                return;
            }
            unsafe {
                // Some programs put their frame (or taskbar button) back, after full screen say:
                // off again.
                let style = GetWindowLongPtrW(w, GWL_STYLE) as u32;
                let ex = GetWindowLongPtrW(w, GWL_EXSTYLE) as u32;
                let mut stripped = false;
                if framed(w) {
                    if self.frame_back % 100 == 0 {
                        tracing::info!(pid = self.pid, times = self.frame_back + 1, style = format!("{style:#x}"), ex = format!("{ex:#x}"), "a program put its frame or taskbar button back: off again");
                    }
                    self.frame_back += 1;
                    strip(w);
                    stripped = true;
                }
                match place {
                    Some(r) => {
                        let mut origin = POINT { x: r.min.x.round() as i32, y: r.min.y.round() as i32 };
                        let _ = ClientToScreen(main, &mut origin);
                        let target = (origin.x, origin.y, r.width().round() as i32, r.height().round() as i32);
                        // What's left of its frame, looked at while it's where it was put (not
                        // moving): the window goes that much bigger, and is cut down to its page.
                        let now = window_rect(w);
                        let was = self.placed.map(|p| (p.0, p.1, p.0 + p.2, p.1 + p.3));
                        if self.placed.is_none() || was == now {
                            let found = insets(w);
                            if found != self.inset {
                                tracing::info!(pid = self.pid, ?found, "a program's window keeps part of its frame: Pyr covers it");
                                self.inset = found;
                            }
                        }
                        let at = self.inset.around(target);
                        follow(Some((main, w, (r.min.x.round() as i32, r.min.y.round() as i32, target.2, target.3), self.inset)));
                        // Its frame taken off, the part of its window it draws in is bigger, and a
                        // program may only hear that when its window's size changes: Pyr Prop Bets
                        // (Blue, Nov 20, 0.16.2: "it's just frozen on this screen, buttons do not
                        // work") put its frame back as it showed itself, Pyr took it off, and it
                        // drew on at the size it had with its frame (a strip of black along its
                        // bottom and right, as wide as a frame), then not at all. So the first
                        // time it's put in its place, and each of the first few times its frame
                        // comes off again, its size is changed and changed back.
                        let nudge = self.placed.is_none() || (stripped && self.frame_back <= 5);
                        // (Put again when it moved itself, too: 0.13.8.)
                        if nudge || self.placed != Some(at) || now != Some((at.0, at.1, at.0 + at.2, at.1 + at.3)) {
                            let flags = SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS;
                            if nudge {
                                let _ = SetWindowPos(w, None, at.0, at.1, at.2, (at.3 - 1).max(1), flags);
                            }
                            let _ = SetWindowPos(w, None, at.0, at.1, at.2, at.3, flags);
                            self.placed = Some(at);
                        }
                        let cut = !self.inset.is_none() || !holes.is_empty();
                        let to = cut.then_some(Cut { inset: self.inset, width: target.2, height: target.3, holes });
                        // (It waits for the window's own program: one that's at its files, or that's stuck, gets it at a later step. With the mouse on Close and its tip over a game that
                        // had stopped, Pyr's window stopped with it: a reader before 0.17.2.)
                        if self.clipped == to || answers(w) {
                            self.clip(w, to);
                        }
                        // (Hidden meanwhile with Pyr, to the tray say: shown again. And a window
                        // just taken in shows only now, already in its place: 0.13.10.)
                        if !self.showing || !IsWindowVisible(w).as_bool() {
                            let _ = ShowWindowAsync(w, SW_SHOWNA);
                            self.showing = true;
                            self.shown_once = true;
                        }
                    }
                    None => {
                        if self.showing || IsWindowVisible(w).as_bool() {
                            let _ = ShowWindowAsync(w, SW_HIDE);
                            self.showing = false;
                        }
                    }
                }
            }
        }

        /// It's opening still, and there's something of it to see.
        pub fn drawn(&self) -> bool {
            self.opening.as_ref().is_some_and(|o| o.ready())
        }

        pub fn says_so(&self) {
            if let Some(o) = &self.opening {
                o.says_so();
            }
        }

        /// It comes up, out of this picture: from now on it's kept in its place here.
        pub fn comes_up(&mut self, picture: Option<Picture>) {
            let Some((t, coming)) = self.opening.take().and_then(|o| o.up(picture)) else { return };
            self.coming = Some(coming);
            (self.hwnd, self.styles, self.placed, self.inset) = (Some(t.window), Some(t.styles), t.placed, t.inset);
            // (What it's cut down to is seen to as it comes up.)
            self.clipped = t.placed.filter(|_| !t.inset.is_none()).map(|p| Cut { inset: t.inset, width: p.2 - t.inset.left - t.inset.right, height: p.3 - t.inset.top - t.inset.bottom, holes: Vec::new() });
            (self.showing, self.shown_once, self.taken_hidden, self.taken_at) = (true, true, t.hidden, Some(t.at));
            ensure_hook();
        }

        /// Hears when its windows show, hide or move (so one that moves itself or shows up
        /// outside Pyr is put right at once, even while nothing in Pyr moves: 0.13.8).
        fn watch(&mut self) {
            if self.hook != 0 {
                return;
            }
            let h = unsafe { SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_LOCATIONCHANGE, None, Some(program_changed), self.pid, 0, WINEVENT_OUTOFCONTEXT) };
            self.hook = h.0 as isize;
        }

        fn unwatch(&mut self) {
            if self.hook != 0 {
                unsafe {
                    let _ = UnhookWinEvent(HWINEVENTHOOK(self.hook as *mut core::ffi::c_void));
                }
                self.hook = 0;
            }
        }

        /// The window it had before it showed another: out of sight and its own again (it's
        /// the program's to close or show again; shown again outside Pyr, it's taken back in).
        fn let_go_of_old(&mut self) {
            if let Some(h) = self.hwnd {
                let w = hwnd(h);
                self.clip(w, None);
                self.let_go = Some((h, std::time::Instant::now()));
                unsafe {
                    let _ = ShowWindowAsync(w, SW_HIDE);
                    match self.styles {
                        Some(styles) => own_again(w, styles),
                        None => _ = SetWindowLongPtrW(w, GWLP_HWNDPARENT, 0),
                    }
                }
            }
            self.forget();
            self.styles = None;
        }

        /// Takes its window in: owned by Pyr's (above it, minimized and closed with it), no
        /// frame, no taskbar button, square corners.
        fn take_in(&mut self, h: isize, main: HWND) {
            let w = hwnd(h);
            // Out of sight until it's in its place (no window of its own, black or with its
            // title bar, flashing up first: 0.13.10).
            self.taken_hidden = unsafe { !IsWindowVisible(w).as_bool() };
            let zoomed = unsafe { IsZoomed(w).as_bool() };
            self.styles = Some(take(w, main));
            if !self.taken_hidden || zoomed {
                unsafe {
                    let _ = ShowWindowAsync(w, SW_HIDE);
                }
            }
            self.forget_placement();
            self.hwnd = Some(h);
            self.showing = false;
            self.shown_once = false;
            self.taken_at = Some(std::time::Instant::now());
            ensure_hook();
        }

        /// Cuts its window down to the part it draws in (`Insets`), with these holes in it, or (none) back to whole.
        fn clip(&mut self, w: HWND, to: Option<Cut>) {
            // (It's coming up: that's its opening's to say, till it's up.)
            if self.coming.as_ref().is_some_and(|c| !c.over()) {
                return;
            }
            self.coming = None;
            if self.clipped == to {
                return;
            }
            unsafe {
                // (Windows keeps the region and frees it with the window.)
                let _ = SetWindowRgn(w, to.as_ref().map(Cut::region), true);
            }
            self.clipped = to;
        }

        /// Pop out: a window of its own again, whole, with a frame and a taskbar button (one
        /// that started without a frame gets one too).
        pub fn release(&mut self) {
            self.unwatch();
            if let Some(o) = self.opening.take() {
                // (It may be at its files yet, and take nothing: that's not waited for here.)
                o.let_be();
                return;
            }
            let Some(h) = self.hwnd else { return };
            self.clip(hwnd(h), None);
            unsafe { give_back(hwnd(h), self.styles) };
            self.forget_placement();
            self.hwnd = None;
            self.styles = None;
        }

        /// Its window is cut down to the part it draws in (see `clip`).
        pub fn cut_down(&self) -> bool {
            self.clipped.is_some()
        }

        /// Its window isn't responding.
        pub fn hung(&self) -> bool {
            self.hwnd.is_some_and(|h| hung(hwnd(h)))
        }

        /// It's opening still: nothing's been seen of it.
        pub fn is_opening(&self) -> bool {
            self.opening.is_some()
        }

        /// Ask it to close, like its own close button would (out in a window of its own too). False: it has none to ask.
        pub fn close(&mut self) -> bool {
            let Some(h) = self.hwnd.or_else(|| find_window(self.pid).map(|(h, _)| h)) else { return false };
            unsafe {
                let _ = PostMessageW(Some(hwnd(h)), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            true
        }

        /// It quit.
        pub fn forget(&mut self) {
            self.forget_placement();
            self.hwnd = None;
            self.opening = None;
        }

        fn forget_placement(&mut self) {
            let mine = self.hwnd;
            let mut f = FOLLOW.lock().unwrap_or_else(|e| e.into_inner());
            if f.is_some_and(|x| Some(x.1) == mine) {
                *f = None;
            }
            self.placed = None;
            self.showing = false;
            self.inset = Insets::default();
            self.clipped = None;
        }
    }

    /// A program's window made Pyr's: owned by Pyr's, no frame, no taskbar button, square corners; maximized, its own size again first. Its styles before that.
    pub fn take(w: HWND, main: HWND) -> (isize, isize) {
        unsafe {
            let styles = (GetWindowLongPtrW(w, GWL_STYLE), GetWindowLongPtrW(w, GWL_EXSTYLE));
            if IsZoomed(w).as_bool() {
                let _ = ShowWindowAsync(w, SW_SHOWNOACTIVATE);
            }
            SetWindowLongPtrW(w, GWLP_HWNDPARENT, main.0 as isize);
            strip(w);
            let square = DWMWCP_DONOTROUND;
            let _ = DwmSetWindowAttribute(w, DWMWA_WINDOW_CORNER_PREFERENCE, &square as *const _ as *const core::ffi::c_void, std::mem::size_of_val(&square) as u32);
            styles
        }
    }

    /// It has a frame, or a taskbar button, that Pyr takes off.
    pub fn framed(w: HWND) -> bool {
        let (style, ex) = unsafe { (GetWindowLongPtrW(w, GWL_STYLE) as u32, GetWindowLongPtrW(w, GWL_EXSTYLE) as u32) };
        style & FRAME != 0 || ex & WS_EX_TOOLWINDOW.0 == 0 || ex & WS_EX_APPWINDOW.0 != 0
    }

    /// Nobody's again, and as it looked before, though not whether it showed then: a window the program had before it showed another.
    pub unsafe fn own_again(w: HWND, (style, ex): (isize, isize)) {
        unsafe {
            SetWindowLongPtrW(w, GWLP_HWNDPARENT, 0);
            let style = (style as u32 & !(WS_VISIBLE.0 | WS_MINIMIZE.0 | WS_MAXIMIZE.0)) as isize;
            SetWindowLongPtrW(w, GWL_STYLE, style);
            SetWindowLongPtrW(w, GWL_EXSTYLE, ex);
            let _ = SetWindowPos(w, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }

    /// A window of its own again (see `Embedded::release`); `styles`: how it was before.
    pub unsafe fn give_back(w: HWND, styles: Option<(isize, isize)>) {
        unsafe {
            SetWindowLongPtrW(w, GWLP_HWNDPARENT, 0);
            let (style, ex) = styles.unwrap_or((GetWindowLongPtrW(w, GWL_STYLE), GetWindowLongPtrW(w, GWL_EXSTYLE)));
            let style = (style as u32 & !WS_POPUP.0) | FRAME;
            let ex = (ex as u32 & !WS_EX_TOOLWINDOW.0) | WS_EX_APPWINDOW.0;
            SetWindowLongPtrW(w, GWL_STYLE, style as isize);
            SetWindowLongPtrW(w, GWL_EXSTYLE, ex as isize);
            let _ = SetWindowPos(w, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            let _ = ShowWindow(w, SW_SHOWNA);
        }
    }

    /// A window's outer rectangle on the screen (left, top, right, bottom).
    pub fn window_rect(w: HWND) -> Option<(i32, i32, i32, i32)> {
        let mut r = RECT::default();
        unsafe { GetWindowRect(w, &mut r) }.ok().map(|_| (r.left, r.top, r.right, r.bottom))
    }

    /// What's left of a window's frame around the part it draws in (see `Insets`). A window with
    /// a menu bar or scroll bars of its own has those outside that part too: it's left as it is.
    pub fn insets(w: HWND) -> Insets {
        let style = unsafe { GetWindowLongPtrW(w, GWL_STYLE) } as u32;
        if style & (WS_VSCROLL.0 | WS_HSCROLL.0) != 0 || unsafe { !GetMenu(w).is_invalid() } {
            return Insets::default();
        }
        let Some(outer) = window_rect(w) else { return Insets::default() };
        let mut c = RECT::default();
        let mut o = POINT { x: 0, y: 0 };
        unsafe {
            if GetClientRect(w, &mut c).is_err() || !ClientToScreen(w, &mut o).as_bool() {
                return Insets::default();
            }
        }
        Insets::measured(outer, (o.x, o.y, o.x + c.right, o.y + c.bottom))
    }

    /// A program's memory and the PC's, for pyr.log: "its memory 512 MB (working set 300 MB),
    /// the PC's 64% in use".
    fn memory_of(pid: u32) -> String {
        use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
        use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        use windows::Win32::System::Threading::PROCESS_QUERY_LIMITED_INFORMATION;
        unsafe {
            let mut its = String::from("its memory unknown");
            if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                let mut pmc = PROCESS_MEMORY_COUNTERS_EX { cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
                if GetProcessMemoryInfo(h, &mut pmc as *mut PROCESS_MEMORY_COUNTERS_EX as *mut PROCESS_MEMORY_COUNTERS, pmc.cb).is_ok() {
                    its = format!("its memory {} MB (working set {} MB)", pmc.PrivateUsage >> 20, pmc.WorkingSetSize >> 20);
                }
                let _ = CloseHandle(h);
            }
            let mut ms = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
            if GlobalMemoryStatusEx(&mut ms).is_ok() {
                its.push_str(&format!(", the PC's {}% in use", ms.dwMemoryLoad));
            }
            its
        }
    }

    /// Not responding (Windows' own test: nothing taken from its messages for 5 seconds).
    fn hung(w: HWND) -> bool {
        unsafe { IsHungAppWindow(w).as_bool() }
    }

    /// Its frame and its taskbar button off.
    pub fn strip(w: HWND) {
        unsafe {
            let style = GetWindowLongPtrW(w, GWL_STYLE) as u32;
            let ex = GetWindowLongPtrW(w, GWL_EXSTYLE) as u32;
            SetWindowLongPtrW(w, GWL_STYLE, ((style & !FRAME) | WS_POPUP.0) as isize);
            let ex_off = WS_EX_APPWINDOW.0 | WS_EX_WINDOWEDGE.0 | WS_EX_CLIENTEDGE.0 | WS_EX_DLGMODALFRAME.0;
            SetWindowLongPtrW(w, GWL_EXSTYLE, ((ex & !ex_off) | WS_EX_TOOLWINDOW.0) as isize);
            let _ = SetWindowPos(w, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    /// Covers its whole screen (full screen).
    fn fullscreen(w: HWND) -> bool {
        unsafe {
            let mut r = RECT::default();
            if GetWindowRect(w, &mut r).is_err() {
                return false;
            }
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if !GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() {
                return false;
            }
            let m = mi.rcMonitor;
            r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
        }
    }

    /// Windows that libraries and drivers make for themselves in a program, never its own (by
    /// the start of their class's name): wgpu's, GLFW's and SDL's hidden ones, COM's, the input
    /// methods', NVIDIA's OpenGL driver's, GDI+'s and DDE's (0.13.17: Pyr took one in and waited
    /// on it forever; 0.13.18: NVIDIA's instead of the game's).
    const HELPER_CLASSES: &[&str] = &[
        "wgpu",
        "GLFW",
        "SDL_app_hidden",
        "OleMainThreadWndClass",
        "IME",
        "MSCTFIME",
        "NVOpenGLPbuffer",
        "GDI+ Hook Window Class",
        "CicMarshalWndClass",
        "DDEMLMom",
        "DDEMLEvent",
    ];

    pub fn class_name(w: HWND) -> String {
        let mut buf = [0u16; 256];
        let n = unsafe { GetClassNameW(w, &mut buf) }.max(0) as usize;
        String::from_utf16_lossy(&buf[..n.min(buf.len())])
    }

    pub fn helper(class: &str) -> bool {
        HELPER_CLASSES.iter().any(|c| class.starts_with(c))
    }

    /// A window as pyr.log has it: whether it's showing, its title, class and size.
    pub fn describe(w: HWND) -> String {
        let visible = unsafe { IsWindowVisible(w).as_bool() };
        let mut buf = [0u16; 256];
        let n = unsafe { GetWindowTextW(w, &mut buf) }.max(0) as usize;
        let title = String::from_utf16_lossy(&buf[..n.min(buf.len())]);
        let area = window_rect(w).map(|r| (r.2 - r.0) as i64 * (r.3 - r.1) as i64).unwrap_or(0);
        format!("{} \"{title}\" class {} area {area}", if visible { "visible" } else { "hidden" }, class_name(w))
    }

    /// The program's main window: one of its top-level windows with a title, not a tool or
    /// helper window (by its styles or its class), nobody's (no owner: so not one Pyr took in),
    /// answering, and the biggest showing; none showing yet (it opens hidden until it's in
    /// Pyr's window), the biggest. Whether it's showing too.
    pub fn find_window(pid: u32) -> Option<(isize, bool)> {
        struct Search {
            pid: u32,
            /// The biggest showing, and the biggest hidden (window, area).
            showing: Option<(isize, i64)>,
            hidden: Option<(isize, i64)>,
        }
        unsafe extern "system" fn each(w: HWND, lp: LPARAM) -> BOOL {
            let s = unsafe { &mut *(lp.0 as *mut Search) };
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(w, Some(&mut pid)) };
            if pid != s.pid {
                return BOOL(1);
            }
            let ex = unsafe { GetWindowLongPtrW(w, GWL_EXSTYLE) } as u32;
            let tool = ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 || ex & (WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0) == (WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0);
            let owned = unsafe { GetWindow(w, GW_OWNER) }.is_ok_and(|o| !o.is_invalid());
            let titled = unsafe { GetWindowTextLengthW(w) } > 0;
            if tool || owned || !titled || helper(&class_name(w)) || hung(w) {
                return BOOL(1);
            }
            let mut r = RECT::default();
            let _ = unsafe { GetWindowRect(w, &mut r) };
            let area = (r.right - r.left) as i64 * (r.bottom - r.top) as i64;
            if area <= 100 * 100 {
                return BOOL(1);
            }
            let best = if unsafe { IsWindowVisible(w).as_bool() } { &mut s.showing } else { &mut s.hidden };
            if best.is_none_or(|b| area > b.1) {
                *best = Some((w.0 as isize, area));
            }
            BOOL(1)
        }
        let mut s = Search { pid, showing: None, hidden: None };
        unsafe {
            let _ = EnumWindows(Some(each), LPARAM(&mut s as *mut Search as isize));
        }
        s.showing.map(|b| (b.0, true)).or(s.hidden.map(|b| (b.0, false)))
    }

    // ---- a program's windows showing, hiding or moving by themselves

    /// How to ask for Pyr's next frame (set when the first program starts).
    static REPAINT: Mutex<Option<Arc<dyn Fn() + Send + Sync>>> = Mutex::new(None);

    pub fn set_repaint(f: Arc<dyn Fn() + Send + Sync>) {
        *REPAINT.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
    }

    /// One of a program's own windows showed, hid or moved: Pyr steps its programs at once
    /// (puts it back in its place, or takes in a window it showed outside Pyr), even while
    /// nothing in Pyr moves.
    unsafe extern "system" fn program_changed(_: HWINEVENTHOOK, event: u32, w: HWND, object: i32, child: i32, _: u32, _: u32) {
        if object != OBJID_WINDOW.0 || child != CHILDID_SELF as i32 || w.is_invalid() {
            return;
        }
        if unsafe { GetAncestor(w, GA_ROOT) } != w {
            return;
        }
        // (Only gone along with Pyr's window: there's nothing to put right. Each step of a drag had all of Pyr laid out and painted anew for that.)
        if event == EVENT_OBJECT_LOCATIONCHANGE && window_rect(w).is_some_and(|r| WENT_ALONG.lock().unwrap_or_else(|e| e.into_inner()).contains(&(w.0 as isize, (r.0, r.1, r.2 - r.0, r.3 - r.1)))) {
            return;
        }
        let f = REPAINT.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(f) = f {
            f();
        }
    }

    // ---- following Pyr's window as it's dragged (no frames run while it is)

    /// Pyr's window, the program on show, where it goes in Pyr's window (pixels), and what's
    /// left of its frame.
    #[derive(Clone, Copy)]
    struct Follow(isize, isize, (i32, i32, i32, i32), Insets);

    static FOLLOW: Mutex<Option<Follow>> = Mutex::new(None);
    /// Where a program's window was last put as Pyr's was dragged, the newest first: it's told of that a moment after, and there may be a few steps on their way by then.
    static WENT_ALONG: Mutex<std::collections::VecDeque<(isize, (i32, i32, i32, i32))>> = Mutex::new(std::collections::VecDeque::new());
    static HOOK: AtomicIsize = AtomicIsize::new(0);
    /// The program windows taken in, their processes, and whether Pyr cut the window down (for
    /// hiding to the tray, counting as Pyr in front, and closing with Pyr).
    static EMBEDDED: Mutex<Vec<(isize, u32, bool)>> = Mutex::new(Vec::new());
    /// Those that have been started and aren't among them yet. (Each is a program that somebody here has hold of, so its number's no other's meanwhile.)
    static BEGUN: Mutex<Vec<u32>> = Mutex::new(Vec::new());

    pub fn begun(pid: u32) {
        BEGUN.lock().unwrap_or_else(|e| e.into_inner()).push(pid);
    }

    pub fn not_begun(pid: u32) {
        BEGUN.lock().unwrap_or_else(|e| e.into_inner()).retain(|p| *p != pid);
    }

    fn follow(f: Option<(HWND, HWND, (i32, i32, i32, i32), Insets)>) {
        *FOLLOW.lock().unwrap_or_else(|e| e.into_inner()) = f.map(|(m, w, r, i)| Follow(m.0 as isize, w.0 as isize, r, i));
    }

    fn ensure_hook() {
        if HOOK.load(Ordering::Relaxed) != 0 {
            return;
        }
        let h: HWINEVENTHOOK = unsafe {
            SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(moved), GetCurrentProcessId(), 0, WINEVENT_OUTOFCONTEXT)
        };
        HOOK.store(h.0 as isize, Ordering::Relaxed);
    }

    /// Pyr's window moved: the program on show goes with it.
    unsafe extern "system" fn moved(_: HWINEVENTHOOK, _event: u32, w: HWND, object: i32, child: i32, _: u32, _: u32) {
        if object != OBJID_WINDOW.0 || child != CHILDID_SELF as i32 {
            return;
        }
        let Some(Follow(main, prog, (x, y, cw, ch), inset)) = *FOLLOW.lock().unwrap_or_else(|e| e.into_inner()) else { return };
        if w.0 as isize != main {
            return;
        }
        unsafe {
            if !IsWindowVisible(hwnd(prog)).as_bool() || hung(hwnd(prog)) {
                return;
            }
            let mut origin = POINT { x, y };
            let _ = ClientToScreen(hwnd(main), &mut origin);
            let at = inset.around((origin.x, origin.y, cw, ch));
            {
                let mut went = WENT_ALONG.lock().unwrap_or_else(|e| e.into_inner());
                went.truncate(15);
                went.push_front((prog, at));
            }
            let _ = SetWindowPos(hwnd(prog), None, at.0, at.1, at.2, at.3, SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS);
        }
    }

    pub fn set_embedded(list: Vec<(isize, u32, bool)>) {
        BEGUN.lock().unwrap_or_else(|e| e.into_inner()).retain(|p| !list.iter().any(|e| e.1 == *p));
        *EMBEDDED.lock().unwrap_or_else(|e| e.into_inner()) = list;
    }

    pub fn is_embedded(h: isize) -> bool {
        h != 0 && EMBEDDED.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|e| e.0 == h)
    }

    pub fn hide_all() {
        let list = EMBEDDED.lock().unwrap_or_else(|e| e.into_inner()).clone();
        for (h, _, _) in list.into_iter().filter(|e| e.0 != 0) {
            unsafe {
                let _ = ShowWindowAsync(hwnd(h), SW_HIDE);
            }
        }
    }

    static CLOSED_ALL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    pub fn closed_already() -> bool {
        CLOSED_ALL.load(Ordering::Relaxed)
    }

    fn ends(pid: u32) {
        if let Ok(p) = unsafe { OpenProcess(PROCESS_TERMINATE, false, pid) } {
            unsafe {
                let _ = TerminateProcess(p, 0);
                let _ = CloseHandle(p);
            }
        }
    }

    /// Pyr's closing: those that were started and aren't on any page yet end, and what's being started by now isn't.
    pub fn ends_begun() {
        CLOSED_ALL.store(true, Ordering::Relaxed);
        std::mem::take(&mut *BEGUN.lock().unwrap_or_else(|e| e.into_inner())).into_iter().for_each(ends);
    }

    /// Like `Programs::close_all`, from outside the window's frames.
    pub fn close_all_now() {
        CLOSED_ALL.store(true, Ordering::Relaxed);
        let list = std::mem::take(&mut *EMBEDDED.lock().unwrap_or_else(|e| e.into_inner()));
        // (Opening still, or not even that: nobody's seen them. They went on with no window to be seen and no button for them.)
        let (opening, list): (Vec<_>, Vec<_>) = list.into_iter().partition(|e| e.0 == 0);
        opening.iter().for_each(|(_, pid, _)| ends(*pid));
        ends_begun();
        for (h, _, _) in &list {
            unsafe {
                let _ = PostMessageW(Some(hwnd(*h)), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        let until = std::time::Instant::now() + std::time::Duration::from_millis(1500);
        for (h, pid, cut_down) in list {
            while std::time::Instant::now() < until && unsafe { IsWindow(Some(hwnd(h))).as_bool() } {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            if !unsafe { IsWindow(Some(hwnd(h))).as_bool() } {
                continue;
            }
            if hung(hwnd(h)) {
                ends(pid);
            } else {
                // Still open (asking something, say): out on its own to finish, whole.
                unsafe {
                    if cut_down {
                        let _ = SetWindowRgn(hwnd(h), None, true);
                    }
                    give_back(hwnd(h), None);
                }
            }
        }
        let_go();
    }

    // ---- ending with Pyr: the programs Pyr starts are in a job of its own, which Windows
    // ends when Pyr ends without closing them (a crash), rather than leaving them running
    // hidden or with no taskbar button. Closing on purpose lets them go first.

    static JOB: AtomicIsize = AtomicIsize::new(0);

    fn set_job_limits(job: HANDLE, kill_with_pyr: bool) -> bool {
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        // (A program's own programs may leave the job: browsers keep theirs in jobs of their own.)
        info.BasicLimitInformation.LimitFlags =
            if kill_with_pyr { JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_BREAKAWAY_OK } else { JOB_OBJECT_LIMIT_BREAKAWAY_OK };
        unsafe {
            SetInformationJobObject(job, JobObjectExtendedLimitInformation, &info as *const _ as *const core::ffi::c_void, std::mem::size_of_val(&info) as u32)
                .is_ok()
        }
    }

    /// Puts a program Pyr just started in Pyr's job (made the first time).
    pub fn adopt(child: &std::process::Child) {
        use std::os::windows::io::AsRawHandle;
        let mut job = JOB.load(Ordering::Relaxed);
        if job == 0 {
            let Ok(h) = (unsafe { CreateJobObjectW(None, PCWSTR::null()) }) else { return };
            if !set_job_limits(h, true) {
                unsafe {
                    let _ = CloseHandle(h);
                }
                return;
            }
            job = h.0 as isize;
            JOB.store(job, Ordering::Relaxed);
        }
        unsafe {
            let _ = AssignProcessToJobObject(HANDLE(job as *mut core::ffi::c_void), HANDLE(child.as_raw_handle()));
        }
    }

    /// Pyr is closing on purpose: programs still open (popped out, or finishing something)
    /// stay open after it.
    pub fn let_go() {
        let job = JOB.load(Ordering::Relaxed);
        if job != 0 {
            set_job_limits(HANDLE(job as *mut core::ffi::c_void), false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, vec2};

    /// (0.16.29) "Pyropoly closed by mistake (1073807364)": Windows was shutting down.
    #[test]
    fn a_program_windows_ends_as_it_shuts_down_isnt_a_mistake() {
        assert!(ended_with_windows(1_073_807_364) && ended_with_windows(-1_073_741_205));
        // (one that crashed, one that says it couldn't start, and one that ended as it should)
        assert!(![-1_073_741_819, 1, 101, 0, -1].into_iter().any(ended_with_windows));
    }

    #[test]
    fn programs_ask_pyr_on_their_output() {
        assert_eq!(asked(r#"@pyr {"op":"invite","uid":"u1","room":"BDFPA"}"#), Some(Asked::Invite { uid: "u1".into(), room: "BDFPA".into() }));
        assert_eq!(asked(r#"@pyr {"op":"update","room":"BDFPA"}"#), Some(Asked::Update { room: Some("BDFPA".into()) }));
        assert_eq!(asked(r#"@pyr {"op":"update"}"#), Some(Asked::Update { room: None }));
        assert_eq!(asked(r#"@pyr {"op":"invite","uid":"u1"}"#), None, "an invite needs a room");
        assert_eq!(asked_line("loading models"), None, "not for Pyr");
        assert_eq!(asked_line(r#"@pyr {"op":"dance"}"#), Some(None), "for Pyr, but not something it does");
    }

    #[test]
    fn prop_bets_window_asks_for_bets_and_props() {
        assert_eq!(
            asked(r#"@pyr {"op":"prop_bet","id":12,"outcome":1,"chips":500,"min_shares":980.5}"#),
            Some(Asked::Prop(PropAsk::Bet { id: 12, outcome: 1, chips: 500, min_shares: 980.5 }))
        );
        assert_eq!(asked(r#"@pyr {"op":"prop_cash_out","id":12,"outcome":0}"#), Some(Asked::Prop(PropAsk::CashOut { id: 12, outcome: 0 })));
        assert_eq!(
            asked(r#"@pyr {"op":"prop_open","channel":3,"question":" Rain? ","outcomes":["Yes","No"],"depth":10000,"closes_in":3600}"#),
            Some(Asked::Prop(PropAsk::Open { channel: 3, question: "Rain?".into(), outcomes: vec!["Yes".into(), "No".into()], depth: 10_000, closes_in: 3600, category: String::new() }))
        );
        // 0.15's window: a category, one prop looked up, the best at props, the casino's own.
        assert_eq!(
            asked(r#"@pyr {"op":"prop_open","channel":3,"question":"Who wins Friday's tourney?","outcomes":["Blue","Maanix"],"depth":10000,"category":"Casino"}"#),
            Some(Asked::Prop(PropAsk::Open { channel: 3, question: "Who wins Friday's tourney?".into(), outcomes: vec!["Blue".into(), "Maanix".into()], depth: 10_000, closes_in: 0, category: "casino".into() }))
        );
        assert_eq!(asked(r#"@pyr {"op":"props_hello","v":2}"#), Some(Asked::Prop(PropAsk::Hello { v: 2 })));
        assert_eq!(asked(r#"@pyr {"op":"prop_look","id":7}"#), Some(Asked::Prop(PropAsk::Look { id: 7 })));
        assert_eq!(asked(r#"@pyr {"op":"prop_stats","days":7}"#), Some(Asked::Prop(PropAsk::Stats { days: 7 })));
        assert_eq!(asked(r#"@pyr {"op":"prop_auto"}"#), Some(Asked::Prop(PropAsk::Auto { set: None })));
        assert_eq!(
            asked(r#"@pyr {"op":"prop_auto","set":{"on":true,"off":["Weather","art"],"depth":100000}}"#),
            Some(Asked::Prop(PropAsk::Auto { set: Some(pyr_poker::props::PropAutoSet { on: true, off: vec!["weather".into(), "art".into()], depth: 100_000 }) }))
        );
        assert_eq!(asked(r#"@pyr {"op":"prop_auto","set":{"off":[]}}"#), None, "on or off has to be said");
        assert_eq!(asked(r#"@pyr {"op":"prop_share","id":7}"#), Some(Asked::Prop(PropAsk::Share { id: 7 })));
        assert_eq!(asked(r#"@pyr {"op":"prop_settle","id":12,"outcome":0}"#), Some(Asked::Prop(PropAsk::Settle { id: 12, outcome: 0 })));
        assert_eq!(asked(r#"@pyr {"op":"prop_void","id":12}"#), Some(Asked::Prop(PropAsk::Void { id: 12 })));
        assert_eq!(asked(r#"@pyr {"op":"props_refresh"}"#), Some(Asked::Prop(PropAsk::Refresh)));
        // 0.16's window: a parlay, two to ten legs.
        assert_eq!(
            asked(r#"@pyr {"op":"parlay_place","legs":[[12,1],[14,0],[30,3]],"chips":500,"min_pays":3890.5}"#),
            Some(Asked::Prop(PropAsk::Parlay { legs: vec![(12, 1), (14, 0), (30, 3)], chips: 500, min_pays: 3890.5 }))
        );
        assert_eq!(asked(r#"@pyr {"op":"parlay_place","legs":[[12,1]],"chips":500,"min_pays":1}"#), None, "one leg is a bet");
        assert_eq!(asked(r#"@pyr {"op":"parlay_place","legs":[[12,1],[14]],"chips":500,"min_pays":1}"#), None, "a leg half-said");
        assert_eq!(asked(r#"@pyr {"op":"parlay_place","legs":[[12,1],[14,9]],"chips":500,"min_pays":1}"#), None, "no such outcome");
        assert_eq!(asked(r#"@pyr {"op":"parlay_place","legs":[[12,1],[14,0]],"chips":500}"#), None, "what it was shown to pay");
        // Nothing half-said or out of range is done.
        assert_eq!(asked(r#"@pyr {"op":"prop_bet","id":12,"outcome":9,"chips":500,"min_shares":1}"#), None, "no such outcome");
        assert_eq!(asked(r#"@pyr {"op":"prop_bet","id":12,"outcome":0,"chips":-5,"min_shares":1}"#), None);
        assert_eq!(asked(r#"@pyr {"op":"prop_bet","id":12,"outcome":0,"chips":5}"#), None, "what it was shown to pay");
        assert_eq!(asked(r#"@pyr {"op":"prop_open","channel":3,"question":"","outcomes":[],"depth":10000}"#), None);
        let seven = r#"["a","b","c","d","e","f","g"]"#;
        assert_eq!(asked(&format!(r#"@pyr {{"op":"prop_open","channel":3,"question":"Q","outcomes":{seven},"depth":10000}}"#)), None);
    }

    #[test]
    fn a_frame_left_on_a_window_is_covered() {
        // An undecorated window that keeps room for its shadow (at 150%): 11 pixels at the
        // sides and bottom, 2 at the top.
        let window = (100, 100, 1100, 800);
        let i = Insets::measured(window, (111, 102, 1089, 789));
        assert_eq!(i, Insets { left: 11, top: 2, right: 11, bottom: 11 });
        // Put so that the part it draws in is exactly the page.
        let page = (108, 108, 3731, 1969);
        let at = i.around(page);
        assert_eq!(at, (97, 106, 3753, 1982));
        assert_eq!((at.0 + i.left, at.1 + i.top, at.2 - i.left - i.right, at.3 - i.top - i.bottom), page);
        // No frame: as it is.
        assert!(Insets::measured(window, window).is_none());
        assert_eq!(Insets::default().around(page), page);
        // Looked at while it moved (the two rectangles from different places): none.
        assert!(Insets::measured(window, (90, 95, 1080, 790)).is_none());
        assert!(Insets::measured(window, (400, 400, 500, 500)).is_none(), "more than a frame could be");
    }

    /// What's over a program is seen through it, just where it is, on whole pixels; and the program itself hears nothing of it.
    #[test]
    fn a_notice_is_seen_through_a_game() {
        let area = Rect::from_min_size(pos2(100.0, 50.0), vec2(800.0, 600.0));
        let card = |x: f32, y: f32, w: f32, h: f32| Card { rect: Rect::from_min_size(pos2(x, y), vec2(w, h)), round: 8.0 };
        assert!(holes(area, &[], 1.5).is_empty());
        // His screen: a point and a half to a pixel. A notice at the bottom right, one that begins over its page, and one that's nowhere near it.
        let all = holes(area, &[card(600.0, 500.0, 300.0, 40.5), card(300.0, 30.0, 340.0, 170.0), card(0.0, 0.0, 60.0, 50.0)], 1.5);
        assert_eq!(all, [Hole { left: 750, top: 675, right: 1200, bottom: 736, round: 12 }, Hole { left: 300, top: -30, right: 810, bottom: 225, round: 12 }]);
        // Told of twice, it's one; with nothing in it, it's none.
        assert_eq!(holes(area, &[card(200.0, 100.0, 10.0, 10.0), card(200.0, 100.0, 10.0, 10.0), card(300.0, 100.0, 0.0, 10.0)], 1.0).len(), 1);
    }

    /// What Windows makes of that: the page is all there but for the notice, corners and all, a frame that's left on the program's window or not.
    #[cfg(windows)]
    #[test]
    fn windows_cuts_just_the_notice_out_of_it() {
        use windows::Win32::Graphics::Gdi::{DeleteObject, PtInRegion};
        for inset in [Insets::default(), Insets { left: 8, top: 31, right: 8, bottom: 8 }] {
            let cut = win::Cut { inset, width: 400, height: 300, holes: vec![Hole { left: 250, top: 240, right: 390, bottom: 290, round: 12 }] };
            let all = cut.region();
            let there = |x: i32, y: i32| unsafe { PtInRegion(all, inset.left + x, inset.top + y).as_bool() };
            assert!(there(0, 0) && there(399, 299) && there(399, 0) && there(0, 299), "its corners");
            assert!(!there(-1, 5) && !there(5, -1) && !there(400, 5) && !there(5, 300), "and nothing past them");
            assert!(!there(320, 265) && !there(320, 240) && !there(320, 289) && !there(250, 265) && !there(389, 265), "the notice, side to side");
            assert!(there(320, 239) && there(320, 290) && there(249, 265) && there(390, 265), "and not a pixel more");
            assert!(there(250, 240) && there(389, 240) && there(250, 289) && there(389, 289), "round its corners it's the game again");
            unsafe { _ = DeleteObject(all.into()) };
        }
    }

    /// A game that doesn't answer isn't waited for: what's asked of its window waits till there's somebody at it. (With its tip over a game that had stopped, the mouse on Close stopped Pyr.)
    #[cfg(windows)]
    #[test]
    fn a_game_that_doesnt_answer_isnt_waited_for() {
        use std::time::{Duration, Instant};
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, WINDOW_EX_STYLE, WS_POPUP};
        use windows::core::w;
        let (tell, told) = std::sync::mpsc::channel();
        let (done, over) = std::sync::mpsc::channel::<()>();
        // (A window of its own, that's never shown. Its program's at something else for a second and a half.)
        let its = std::thread::spawn(move || unsafe {
            let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!(""), WS_POPUP, 0, 0, 300, 200, None, None, None, None).unwrap();
            tell.send(h.0 as isize).unwrap();
            std::thread::sleep(Duration::from_millis(1500));
            while over.try_recv().is_err() {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            let _ = DestroyWindow(h);
        });
        let h = HWND(told.recv().unwrap() as *mut core::ffi::c_void);
        let t = Instant::now();
        assert!(!super::super::veil::answers(h));
        assert!(t.elapsed() < Duration::from_millis(700), "{:?}", t.elapsed());
        while !super::super::veil::answers(h) {
            assert!(t.elapsed() < Duration::from_secs(20), "it's back at its window, and doesn't answer");
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(t.elapsed() > Duration::from_millis(1000));
        done.send(()).unwrap();
        its.join().unwrap();
    }
}
