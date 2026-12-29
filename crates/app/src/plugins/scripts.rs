//! Plugins made in the Studio, at work in Pyr (0.17.0): their commands, their buttons by the message box, their lines in a
//! message's menu, their panels, the pings they hold back or make, and what they've asked to be woken for.
//!
//! What's pressed is asked from the window, which takes the answer in when it comes. Pings, messages and timers don't wait for
//! the window (Pyr may be by the clock): a thread of its own sees to those (`watch`).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use eframe::egui::Pos2;
use parking_lot::Mutex;
use pyr_engine::notes::Note;
use pyr_proto::control::{ChannelId, MessageId};
use pyr_proto::made::Manifest;
use serde_json::Value;

use super::Outcome;
use super::addon::{AddOn, Handle, Place, Request, Response, Timer, Widget};

/// How long the thread waits for a plugin's answer: a ping's sound waits that long at most.
const PATIENCE: Duration = Duration::from_millis(1200);
/// How many messages one may have read to it before it's done with the first of them.
const BEHIND: usize = 6;
/// The most timers one may have, and the soonest one rings (ms): a plugin that wakes itself again and again leaves the PC be.
const TIMERS: usize = 20;
const SOONEST: i64 = 1000;
/// How long one's let be after it's been woken, before it's woken again: that, or four times as long as it took. (Two hundred timers rang every second, one after another,
/// on the thread that makes the pings' sounds: a plugin that uses nothing kept them quiet for minutes. An outside reader, Dec 25.)
const REST: Duration = Duration::from_secs(1);
/// Pings of its own it may make at once, and how long till it may make another then; and so with what it says in Pyr's corner when nobody's pressed anything.
const PINGS: f32 = 10.0;
const EACH_PING: Duration = Duration::from_secs(5);
const NOTES: f32 = 3.0;
const EACH_NOTE: Duration = Duration::from_secs(20);

/// So many of something at once, and another each so often.
struct Purse(f32, Instant);

impl Purse {
    fn of(most: f32) -> Self {
        Purse(most, Instant::now())
    }

    /// Whether there's one left, taken if there is.
    fn spend(&mut self, most: f32, each: Duration) -> bool {
        self.0 = (self.0 + self.1.elapsed().as_secs_f32() / each.as_secs_f32()).min(most);
        self.1 = Instant::now();
        let has = self.0 >= 1.0;
        if has {
            self.0 -= 1.0;
        }
        has
    }
}

/// One that's on.
pub struct On {
    pub id: String,
    pub manifest: Manifest,
    pub addon: AddOn,
    /// Where its timers are kept.
    pub timers: PathBuf,
}

impl On {
    pub fn name(&self) -> &str {
        self.manifest.name.trim()
    }

    fn hears(&self, what: &str) -> bool {
        self.addon.info.on.iter().any(|o| o == what)
    }

    /// It has a panel there: "side", "channels" or "window".
    pub fn panel_at(&self, at: &str) -> bool {
        self.addon.info.panels.iter().any(|p| p == at)
    }
}

/// Where in Pyr what one adds is, for whoever's just switched it on ("over your channels and by the message box"). Nothing, for one that only listens.
pub fn whereabouts(i: &super::addon::AddonInfo) -> String {
    let mut v: Vec<String> = i.panels.iter().map(|at| match at.as_str() {
        "channels" => "over your channels".into(),
        "window" => "in a window of its own".into(),
        _ => "beside the chat".into(),
    }).collect();
    if !i.buttons.is_empty() {
        v.push("by the message box".into());
    }
    if !i.menus.is_empty() {
        v.push("in a message's menu".into());
    }
    v.extend(i.commands.first().map(|c| format!("as /{}", c.name)));
    let last = v.pop().unwrap_or_default();
    if v.is_empty() { last } else { format!("{} and {last}", v.join(", ")) }
}

/// What Pyr does for a plugin with no window to do it.
pub trait Hands: Send + Sync {
    /// The sound of a message.
    /// A message that pings me: heard, and seen where Pyr isn't.
    fn rings(&self, note: Note);
    /// A ping of a plugin's own: heard, and seen.
    fn ping(&self, name: &str, text: &str);
    fn toast(&self, text: &str);
    fn repaint(&self);
}

/// What the thread's told.
enum Word {
    /// These are on now.
    On(Vec<Arc<On>>),
    /// A message pings me: what they're told of it, and what's said of it if none of them holds it.
    Ping(Value, Note),
    Message(Place, Value),
    /// What came of something pressed in the window: what to wake it for, what not to any more, and pings of its own.
    Answered(String, Box<Response>),
}

struct Watch {
    on: Vec<Arc<On>>,
    timers: HashMap<String, Vec<Timer>>,
    /// How many pings each may make still, and how much it may say.
    pings: HashMap<String, Purse>,
    notes: HashMap<String, Purse>,
    /// Not to be woken before this.
    rests: HashMap<String, Instant>,
    hands: Arc<dyn Hands>,
    /// Whose panels may say something else now.
    again: Arc<Mutex<HashSet<String>>>,
    /// Asked, and not answered in time: whose answers are still to come, and whether it was woken for it.
    late: Vec<(Arc<On>, mpsc::Receiver<Result<Response, String>>, bool)>,
    patience: Duration,
}

fn watch(from: mpsc::Receiver<Word>, mut w: Watch) {
    loop {
        // (Looked at every half minute at least: the PC may have slept meanwhile, or its clock been set.)
        let most = w.next().map_or(600_000, |at| at.clamp(0, 30_000)).min(if w.late.is_empty() { i64::MAX } else { 50 });
        match from.recv_timeout(Duration::from_millis(most as u64)) {
            Ok(Word::On(on)) => w.these(on),
            Ok(Word::Ping(p, note)) => w.ping(&p, note),
            Ok(Word::Message(place, m)) => w.message(&place, &m),
            Ok(Word::Answered(id, r)) => {
                if let Some(o) = w.on.iter().find(|o| o.id == id).cloned() {
                    w.took(&o, &r, false);
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
        w.lates();
        w.firsts();
        w.ring();
    }
}

impl Watch {
    /// How long till somebody's to be woken (ms).
    fn next(&self) -> Option<i64> {
        let now = pyr_proto::now_ms();
        let each = self.timers.iter().filter_map(|(id, its)| {
            let at = its.iter().map(|t| t.at).min()? - now;
            let rests = self.rests.get(id).map_or(0, |t| t.saturating_duration_since(Instant::now()).as_millis() as i64);
            Some(at.max(rests))
        });
        each.min()
    }

    fn these(&mut self, on: Vec<Arc<On>>) {
        self.timers.retain(|id, _| on.iter().any(|o| o.id == *id));
        on.iter().for_each(|o| _ = self.knows_timers(o));
        self.on = on;
    }

    /// Whether it's known what it's to be woken for: one that's been off, or in a Pyr that was closed, has what it had. (Where that can't be read just now it isn't nothing: with one more
    /// reminder that was written over the others.)
    fn knows_timers(&mut self, o: &Arc<On>) -> bool {
        if self.timers.contains_key(&o.id) {
            return true;
        }
        match pyr_engine::studio::there(&o.timers) {
            Ok(b) => _ = self.timers.insert(o.id.clone(), b.and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()),
            Err(e) => {
                tracing::warn!("a plugin's timers can't be read just now: {e}");
                return false;
            }
        }
        true
    }

    fn ask(&mut self, o: &Arc<On>, q: Request, place: Place) -> Option<Response> {
        let woken = matches!(q, Request::Timer { .. });
        let rx = o.addon.ask(q, place);
        match rx.recv_timeout(self.patience) {
            Ok(r) => self.answered(o, r, woken),
            // (On a PC with much to do it's at it still. What it asks for then is done all the same: a reminder isn't lost for being late.)
            Err(mpsc::RecvTimeoutError::Timeout) => {
                self.late.push((o.clone(), rx, woken));
                None
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => None,
        }
    }

    /// A message, for those that read them. It isn't waited for what they make of it: a ping that comes behind it is to sound at once. (With one that's slow over each,
    /// in a busy channel, pings came half a minute late.) One that's at a few of them yet misses what's said meanwhile.
    fn message(&mut self, place: &Place, m: &Value) {
        for o in self.on.clone().iter().filter(|o| o.hears("message")) {
            if self.late.iter().filter(|(l, ..)| l.id == o.id).count() < BEHIND {
                self.late.push((o.clone(), o.addon.ask(Request::Message { message: m.clone() }, place.clone()), false));
            }
        }
    }

    fn answered(&mut self, o: &Arc<On>, r: Result<Response, String>, woken: bool) -> Option<Response> {
        let r = r.unwrap_or_else(|e| Response { error: Some(e), ..Default::default() });
        if let Some(e) = &r.error {
            tracing::warn!("plugin {}: {e}", o.id);
        }
        self.took(o, &r, woken);
        if woken {
            self.says(o, &r);
        }
        Some(r)
    }

    /// Those that have answered since.
    fn lates(&mut self) {
        for (o, rx, woken) in std::mem::take(&mut self.late) {
            if !self.on.iter().any(|on| Arc::ptr_eq(on, &o)) {
                continue;
            }
            match rx.try_recv() {
                Ok(r) => {
                    self.answered(&o, r, woken);
                }
                Err(mpsc::TryRecvError::Empty) => self.late.push((o, rx, woken)),
                Err(mpsc::TryRecvError::Disconnected) => {}
            }
        }
    }

    /// What they asked for as they started, or were started again after falling over.
    fn firsts(&mut self) {
        for o in self.on.clone() {
            let Some(r) = o.addon.first() else { continue };
            // (It asks for that every time it starts: it takes the place of what it asked for the last time.)
            if let Some(its) = self.timers.get_mut(&o.id) {
                its.retain(|t| !r.timers.iter().any(|new| new.id == t.id));
            }
            self.took(&o, &r, false);
            self.says(&o, &r);
        }
    }

    /// What it says in Pyr's corner with nobody having pressed anything.
    fn says(&mut self, o: &Arc<On>, r: &Response) {
        for said in r.toasts.iter().take(3) {
            if self.notes.entry(o.id.clone()).or_insert_with(|| Purse::of(NOTES)).spend(NOTES, EACH_NOTE) {
                self.hands.toast(&format!("{}: {}", o.name(), said.chars().take(200).collect::<String>()));
            }
        }
    }

    /// What it asked for in an answer that needs no window. (`woken`: it had been woken for it, which is over with now: it's off the disk once it's done, and not
    /// before, or a reminder would be lost with a Pyr that's closed that moment.)
    fn took(&mut self, o: &Arc<On>, r: &Response, woken: bool) {
        for p in &r.pings {
            if self.pings.entry(o.id.clone()).or_insert_with(|| Purse::of(PINGS)).spend(PINGS, EACH_PING) {
                self.hands.ping(o.name(), &p.text.chars().take(300).collect::<String>());
            }
        }
        if (woken || !r.timers.is_empty() || !r.cancel.is_empty()) && self.knows_timers(o) {
            let its = self.timers.entry(o.id.clone()).or_default();
            its.retain(|t| !r.cancel.contains(&t.id));
            let soonest = pyr_proto::now_ms() + SOONEST;
            its.extend(r.timers.iter().take(TIMERS.saturating_sub(its.len())).map(|t| Timer { at: t.at.max(soonest), ..t.clone() }));
            // (Not once it's been told to rest: what it's to be woken for is as it was before, by then.)
            if !o.addon.is_held() {
                keep(&o.timers, its);
            }
        }
    }

    /// Wakes one whose time it is, for one thing: whoever's waited longest for it. (Then it's back to what's come meanwhile: a ping's sound waits for one of them at
    /// the most, however many there are.)
    fn ring(&mut self) {
        let (now, t) = (pyr_proto::now_ms(), Instant::now());
        let due = |its: &Vec<Timer>| its.iter().map(|t| t.at).min().filter(|at| *at <= now);
        let whose = self.on.iter().filter(|o| self.rests.get(&o.id).is_none_or(|till| *till <= t)).filter_map(|o| Some((due(self.timers.get(&o.id)?)?, o))).min_by_key(|(at, _)| *at);
        let Some(o) = whose.map(|(_, o)| o.clone()) else { return };
        let Some(its) = self.timers.get_mut(&o.id) else { return };
        let Some(i) = its.iter().enumerate().min_by_key(|(_, t)| t.at).map(|(i, _)| i) else { return };
        let it = its.remove(i);
        self.ask(&o, Request::Timer { id: it.id, carry: it.carry }, Place::default());
        self.rests.insert(o.id.clone(), Instant::now() + REST.max(t.elapsed() * 4));
        self.again.lock().insert(o.id.clone());
        self.hands.repaint();
    }

    /// Someone pings me: its sound, unless one that's on keeps it quiet.
    fn ping(&mut self, p: &Value, note: Note) {
        let mut quiet = false;
        for o in self.on.clone().iter().filter(|o| o.hears("ping")) {
            quiet |= self.ask(o, Request::Ping { ping: p.clone() }, Place::default()).is_some_and(|r| r.hold);
        }
        if !quiet {
            self.hands.rings(note);
        }
    }
}

/// Puts what it's to be woken for on the disk (or takes that away, if that's nothing).
fn keep(at: &Path, its: &[Timer]) {
    let r = if its.is_empty() {
        if at.exists() { std::fs::remove_file(at) } else { Ok(()) }
    } else {
        let tmp = at.with_extension("new");
        std::fs::write(&tmp, serde_json::to_vec(its).unwrap_or_default()).and_then(|()| pyr_engine::studio::held(|| std::fs::rename(&tmp, at)))
    };
    if let Err(e) = r {
        tracing::warn!("a plugin's timers couldn't be kept: {e}");
    }
}

/// Where something was asked from: what it draws in answer goes there.
#[derive(Clone, Debug, PartialEq)]
pub enum From {
    /// Its button, or its line in a menu: a box opens there.
    Button(Pos2),
    Menu(Pos2),
    /// That box.
    Box,
    /// Its panel, where that is.
    Panel(String),
    /// Only to be drawn: nobody pressed anything.
    Draw(String),
    Command(Option<MessageId>),
}

struct Asked {
    on: Arc<On>,
    rx: mpsc::Receiver<Result<Response, String>>,
    from: From,
    here: Option<(String, ChannelId)>,
    place: Place,
}

/// What's open from a button or a menu.
pub struct Opened {
    pub id: String,
    pub name: String,
    pub widgets: Vec<Widget>,
    pub values: BTreeMap<String, Value>,
    /// Where it opens from, and whether that's by its bottom right corner (the message box's) or its top left (a menu's).
    pub at: Pos2,
    pub up: bool,
    /// It's been shown, with the cursor in the first of its boxes.
    pub begun: bool,
}

/// A panel, as it was last drawn.
#[derive(Default)]
pub struct Shown {
    pub widgets: Vec<Widget>,
    pub values: BTreeMap<String, Value>,
    pub wrong: Option<String>,
    place: Place,
    asked: bool,
    /// Since when it's been as it is.
    since: Option<Instant>,
}

#[derive(Default)]
pub struct Scripts {
    pub on: Vec<Arc<On>>,
    to: Option<mpsc::Sender<Word>>,
    hands: Option<Arc<dyn Hands>>,
    again: Arc<Mutex<HashSet<String>>>,
    asked: Vec<Asked>,
    pub open: Option<Opened>,
    shown: HashMap<(String, String), Shown>,
    /// Those whose panel is in a window that's open.
    pub windows: Vec<String>,
    /// Those the person's done something in since that was last asked.
    pub used: HashSet<String>,
    /// Those that go beside the chat are up in windows, as there's no room there.
    pub sides_up: bool,
    /// The newest message in the open channel that they've been told of.
    heard: Option<(String, ChannelId, MessageId)>,
    /// (Tests: another patience than [`PATIENCE`].)
    patience: Option<Duration>,
}

impl Scripts {
    /// Who does what they ask for while there's no window.
    pub fn hands(&mut self, h: Arc<dyn Hands>) {
        self.hands = Some(h);
    }

    /// Tells the thread, which begins with the first that's on.
    fn tell(&mut self, w: Word) {
        if self.to.is_none() {
            let Some(hands) = self.hands.clone().filter(|_| !self.on.is_empty()) else { return };
            let (to, from) = mpsc::channel();
            let w = Watch { on: Vec::new(), timers: HashMap::new(), pings: HashMap::new(), notes: HashMap::new(), rests: HashMap::new(), hands, again: self.again.clone(), late: Vec::new(), patience: self.patience.unwrap_or(PATIENCE) };
            if std::thread::Builder::new().name("pyr-plugins".into()).spawn(move || watch(from, w)).is_ok() {
                self.to = Some(to);
            }
        }
        if let Some(to) = &self.to {
            let _ = to.send(w);
        }
    }

    pub fn turn_on(&mut self, on: On) {
        self.on.retain(|o| o.id != on.id);
        self.forget(&on.id);
        self.on.push(Arc::new(on));
        self.on.sort_by_key(|o| o.name().to_lowercase());
        self.tell(Word::On(self.on.clone()));
    }

    pub fn turn_off(&mut self, id: &str) {
        if self.on.iter().any(|o| o.id == id) {
            self.on.retain(|o| o.id != id);
            self.forget(id);
            self.tell(Word::On(self.on.clone()));
        }
    }

    /// Off for a moment, to begin again on something else that's saved: it saves nothing more meanwhile, and a window it has open is there again then.
    pub fn rests(&mut self, id: &str) {
        let Some(on) = self.get(id) else { return };
        on.addon.hold();
        let open = self.windows.iter().any(|w| w == id);
        self.turn_off(id);
        if open {
            self.windows.push(id.to_string());
        }
    }

    fn forget(&mut self, id: &str) {
        self.asked.retain(|a| a.on.id != id);
        self.shown.retain(|k, _| k.0 != id);
        self.windows.retain(|w| w != id);
        self.open.take_if(|o| o.id == id);
    }

    pub fn get(&self, id: &str) -> Option<&Arc<On>> {
        self.on.iter().find(|o| o.id == id)
    }

    /// Whether any of them has a say in pings.
    pub fn hears_pings(&self) -> bool {
        self.on.iter().any(|o| o.hears("ping"))
    }

    /// How a ping gets to them, whoever has it (the engine's own thread): the sound is theirs to make then.
    pub fn pinged(&self) -> Option<impl Fn(Value, Note) -> bool + Send + Sync + 'static> {
        let to = Mutex::new(self.to.clone()?);
        Some(move |p, note| to.lock().send(Word::Ping(p, note)).is_ok())
    }

    /// Their buttons by the message box: whose, and what it is.
    pub fn buttons(&self) -> Vec<(String, Handle)> {
        self.on.iter().flat_map(|o| o.addon.info.buttons.iter().map(|b| (o.id.clone(), b.clone()))).collect()
    }

    /// Their lines in a message's menu.
    pub fn menus(&self) -> Vec<(String, Handle)> {
        self.on.iter().flat_map(|o| o.addon.info.menus.iter().map(|m| (o.id.clone(), m.clone()))).collect()
    }

    /// Whose command this is. (One that's being tried goes first: with another by its name on, that one answered.)
    pub fn command(&self, name: &str) -> Option<&Arc<On>> {
        let mut its = self.on.iter().filter(|o| o.addon.has_command(name));
        let first = its.next()?;
        Some(its.chain([first]).find(|o| o.id == super::TRYING).unwrap_or(first))
    }

    pub fn commands(&self) -> impl Iterator<Item = (String, String)> {
        self.on.iter().flat_map(|o| o.addon.info.commands.iter().map(|c| (c.name.clone(), format!("{}: {}", o.name(), c.help))))
    }

    /// Asks one something. `here`: the channel that's open, where what it writes goes.
    pub fn ask(&mut self, id: &str, q: Request, from: From, place: Place, here: Option<(String, ChannelId)>) {
        let Some(on) = self.get(id).cloned() else { return };
        if !matches!(from, From::Draw(_)) {
            self.used.insert(id.to_string());
        }
        let rx = on.addon.ask(q, place.clone());
        self.asked.push(Asked { on, rx, from, here, place });
    }

    /// Whether something that was pressed is still being seen to.
    pub fn busy(&self, id: &str) -> bool {
        self.asked.iter().any(|a| a.on.id == id && !matches!(a.from, From::Draw(_)))
    }

    /// After how long a panel that can be seen is to be drawn again by itself (none: it isn't).
    pub fn every(&self, id: &str, at: &str) -> Option<Duration> {
        self.get(id)?.addon.info.every.get(at).map(|s| Duration::from_secs(u64::from((*s).clamp(10, 86_400))))
    }

    /// And how long there is till then. (Counted from each frame anew, a clock was up to twice as late.)
    pub fn next(&self, id: &str, at: &str) -> Option<Duration> {
        let every = self.every(id, at)?;
        let since = self.shown.get(&(id.to_string(), at.to_string())).and_then(|s| s.since).map_or(Duration::ZERO, |t| t.elapsed());
        Some(every.saturating_sub(since).max(Duration::from_millis(50)))
    }

    /// A panel to draw, as it was last: it's asked for again when there's reason to (it's never been, something was done in it,
    /// another channel's open, or it's to be drawn every so often).
    pub fn panel(&mut self, id: &str, at: &str, place: &Place) -> Option<&mut Shown> {
        let on = self.get(id).filter(|o| o.panel_at(at)).cloned()?;
        let again = self.again.lock().remove(id);
        if again {
            self.shown.iter_mut().filter(|(k, _)| k.0 == id).for_each(|(_, s)| s.asked = false);
        }
        let every = self.every(id, at);
        let s = self.shown.entry((id.to_string(), at.to_string())).or_default();
        if !s.asked || s.place != *place || every.zip(s.since).is_some_and(|(every, t)| t.elapsed() >= every) {
            (s.asked, s.place, s.since) = (true, place.clone(), Some(Instant::now()));
            let rx = on.addon.ask(Request::PanelAt { at: at.to_string() }, place.clone());
            self.asked.push(Asked { on, rx, from: From::Draw(at.to_string()), here: None, place: place.clone() });
        }
        self.shown.get_mut(&(id.to_string(), at.to_string()))
    }

    /// Tells those who read along of what's new in the channel that's open. (`newest`: its messages, the newest last.)
    pub fn reads(&mut self, key: &str, channel: ChannelId, newest: impl DoubleEndedIterator<Item = (MessageId, Value)>, place: &Place) {
        if !self.on.iter().any(|o| o.hears("message")) {
            self.heard = None;
            return;
        }
        let was = self.heard.take().filter(|h| h.0 == key && h.1 == channel).map(|h| h.2);
        let mut new: Vec<(MessageId, Value)> = newest.rev().take(20).take_while(|m| was.is_some_and(|w| m.0 > w)).collect();
        let last = new.first().map(|m| m.0).or(was);
        new.reverse();
        for (_, m) in new {
            self.tell(Word::Message(place.clone(), m));
        }
        self.heard = last.map(|l| (key.to_string(), channel, l));
    }

    /// (From here on: what's there as a channel's opened isn't news.)
    pub fn reads_from(&mut self, key: &str, channel: ChannelId, last: MessageId) {
        if self.heard.as_ref().is_none_or(|h| h.0 != key || h.1 != channel) {
            self.heard = Some((key.to_string(), channel, last));
        }
    }

    /// Takes in what they've answered.
    pub fn step(&mut self) -> Vec<Outcome> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < self.asked.len() {
            let r = match self.asked[i].rx.try_recv() {
                Ok(r) => r,
                Err(mpsc::TryRecvError::Empty) => {
                    i += 1;
                    continue;
                }
                Err(mpsc::TryRecvError::Disconnected) => Err("it stopped".into()),
            };
            let a = self.asked.remove(i);
            self.answered(a, r, &mut out);
        }
        out
    }

    fn answered(&mut self, a: Asked, r: Result<Response, String>, out: &mut Vec<Outcome>) {
        let (id, name) = (a.on.id.clone(), a.on.name().to_string());
        let r = match r {
            Ok(r) => r,
            Err(e) => {
                if let From::Draw(at) = &a.from {
                    if let Some(s) = self.shown.get_mut(&(id, at.clone())) {
                        s.wrong = Some(e);
                    }
                } else {
                    out.push(Outcome::Refused(format!("{name}: {e}")));
                }
                return;
            }
        };
        let drawn = r.panel.as_ref().map(|p| p.widgets.clone());
        if let From::Draw(at) = &a.from {
            if let Some(s) = self.shown.get_mut(&(id.clone(), at.clone())) {
                s.wrong = r.error.clone();
                if let Some(w) = drawn {
                    let picked = still_there(&s.widgets, &w, &s.values);
                    carry(&s.widgets, &w, &mut s.values);
                    s.values.extend(picked);
                    s.widgets = w;
                }
            }
            if !r.timers.is_empty() || !r.cancel.is_empty() || !r.pings.is_empty() {
                self.tell(Word::Answered(id, Box::new(r)));
            }
            return;
        }
        if let Some(e) = &r.error {
            out.push(Outcome::Toast(format!("{name}: {e}"), false));
        }
        // (Its words, and not Pyr's.)
        out.extend(r.toasts.iter().take(3).map(|t| Outcome::Toast(format!("{name}: {}", t.chars().take(200).collect::<String>()), false)));
        if let Some(text) = r.say.clone().filter(|t| !t.trim().is_empty()) {
            let reply_to = if let From::Command(r) = &a.from { *r } else { None };
            match &a.here {
                Some((key, channel)) => {
                    out.push(Outcome::Send { key: key.clone(), channel: *channel, text: text.clone(), reply_to });
                    if !r.react.is_empty() {
                        out.push(Outcome::React { key: key.clone(), channel: *channel, text, emoji: r.react.clone() });
                    }
                }
                None => out.push(Outcome::Toast("Open a channel first: that goes to the channel you have open.".into(), false)),
            }
        }
        let mut own = None;
        match &a.from {
            From::Button(at) | From::Menu(at) => {
                self.open = drawn.map(|widgets| Opened { id: id.clone(), name, widgets, values: BTreeMap::new(), at: *at, up: matches!(a.from, From::Button(_)), begun: false });
            }
            From::Box => {
                if r.close {
                    self.open.take_if(|o| o.id == id);
                } else if let (Some(w), Some(o)) = (drawn, self.open.as_mut().filter(|o| o.id == id)) {
                    carry(&o.widgets, &w, &mut o.values);
                    o.widgets = w;
                }
            }
            From::Panel(at) => {
                if r.close {
                    self.windows.retain(|w| *w != id);
                }
                if let (Some(w), Some(s)) = (drawn, self.shown.get_mut(&(id.clone(), at.clone()))) {
                    carry(&s.widgets, &w, &mut s.values);
                    s.widgets = w;
                    own = Some(at.clone());
                }
            }
            From::Draw(_) | From::Command(_) => {}
        }
        if r.open.is_some() && a.on.panel_at("window") && !self.windows.contains(&id) {
            self.windows.push(id.clone());
        }
        // (Something was done: its panels may say something else now. But not the one it's just answered in: "Give it a name." was gone from it again before anybody had read it.)
        for (_, s) in self.shown.iter_mut().filter(|((i, at), _)| *i == id && own.as_ref() != Some(at)) {
            s.asked = false;
        }
        if !r.timers.is_empty() || !r.cancel.is_empty() || !r.pings.is_empty() {
            self.tell(Word::Answered(id, Box::new(r)));
        }
        let _ = a.place;
    }
}

/// What the person has picked of a few, where those have moved on by themselves since and it's still one of them. (Event board's days are others after midnight, and so is the one
/// it starts with: that had taken the place of the day that was picked.)
fn still_there(was: &[Widget], now: &[Widget], values: &BTreeMap<String, Value>) -> Vec<(String, Value)> {
    fn each<'a>(ws: &'a [Widget], out: &mut BTreeMap<&'a str, &'a [String]>) {
        for w in ws {
            match w {
                Widget::Choice { id, among, .. } => _ = out.insert(id, among),
                Widget::Row { widgets } => each(widgets, out),
                _ => {}
            }
        }
    }
    let (mut a, mut b) = (BTreeMap::new(), BTreeMap::new());
    each(was, &mut a);
    each(now, &mut b);
    values.iter().filter(|(id, v)| b.get(id.as_str()).is_some_and(|b| a.get(id.as_str()).is_some_and(|a| a != b) && v.as_str().is_some_and(|v| b.iter().any(|x| x == v)))).map(|(id, v)| (id.clone(), v.clone())).collect()
}

/// What's in its boxes and switches as it's drawn again: what the person put there stays, unless the plugin says something else
/// is in one than it said before.
pub fn carry(was: &[Widget], now: &[Widget], values: &mut BTreeMap<String, Value>) {
    fn each<'a>(ws: &'a [Widget], out: &mut BTreeMap<&'a str, Value>) {
        for w in ws {
            match w {
                Widget::Input { id, value, .. } => _ = out.insert(id, Value::from(value.clone().unwrap_or_default())),
                Widget::Choice { id, value, .. } => _ = out.insert(id, Value::from(value.clone())),
                Widget::Toggle { id, on, .. } => _ = out.insert(id, Value::from(*on)),
                Widget::Row { widgets } => each(widgets, out),
                _ => {}
            }
        }
    }
    let (mut a, mut b) = (BTreeMap::new(), BTreeMap::new());
    each(was, &mut a);
    each(now, &mut b);
    values.retain(|id, _| b.get(id.as_str()).is_some_and(|v| a.get(id.as_str()) == Some(v)));
}

#[cfg(test)]
mod tests {
    use super::super::addon::Code;
    use super::*;
    use serde_json::json;

    #[derive(Default)]
    struct Heard(Mutex<Vec<String>>);

    impl Hands for Heard {
        fn rings(&self, note: Note) {
            assert_eq!(note.title, "Mara");
            self.0.lock().push("sound".into());
        }
        fn ping(&self, name: &str, text: &str) {
            self.0.lock().push(format!("{name}: {text}"));
        }
        fn toast(&self, text: &str) {
            self.0.lock().push(format!("({text})"));
        }
        fn repaint(&self) {}
    }

    fn note() -> Note {
        Note { server: "camp".into(), channel: Some(1), title: "Mara".into(), text: "hi".into(), bare: "New message.".into(), to_me: false }
    }

    fn on(dir: &Path, id: &str, name: &str, uses: &[&str], source: &str) -> On {
        let uses: Vec<String> = uses.iter().map(|u| u.to_string()).collect();
        let code = Code::Script { name: name.into(), file: "main.js".into(), source: source.into(), uses: uses.clone() };
        let addon = AddOn::run(id, code, Some(dir.join(format!("{id}.saves.json"))), Arc::new(|| {})).unwrap();
        On { id: id.into(), manifest: Manifest { name: name.into(), version: "1".into(), uses, ..Default::default() }, addon, timers: dir.join(format!("{id}.timers.json")) }
    }

    fn wait<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
        let t = Instant::now();
        loop {
            if let Some(v) = f() {
                return v;
            }
            assert!(t.elapsed() < Duration::from_secs(10), "not in 10 s: {what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    const REMIND: &str = r#"
        pyr.menu('later', 'Remind me', m => [pyr.heading(m.text), pyr.input('mins', 'In how many minutes', { value: '1' }), pyr.toggle('loud', 'Loud', false), pyr.action('set', 'Set it')]);
        pyr.on('set', (_, all) => { pyr.saved.n = (pyr.saved.n || 0) + 1; pyr.after(Number(all.mins) * 60, 'due', all.loud); pyr.close(); pyr.toast('Set') });
        pyr.on('due', loud => { pyr.ping(loud ? 'NOW' : 'now'); pyr.toast('rang') });
        pyr.panel('side', () => [pyr.text(`${pyr.saved.n || 0} set in ${pyr.channel}`)]);
    "#;

    /// One that wakes itself again and again, and takes its time over it, keeps nobody's ping waiting for more than one answer of its, says no more than so much in
    /// Pyr's corner, and has the PC to itself no more than a part of the time. (Two hundred of them, one after another, before anything else was heard.)
    #[test]
    fn one_that_never_rests_keeps_nobody_waiting() {
        const BUSY: &str = r#"
            let x = 0; const slow = () => { for (let i = 0; i < 200_000; i++) x += i % 7 } // (Its clock stands still while it runs.)
            pyr.command('go', 'Goes', () => { for (let i = 0; i < 60; i++) pyr.after(0, 'due', i) })
            pyr.on('due', i => { slow(); pyr.toast('again'); pyr.after(0, 'due', i) })
        "#;
        let dir = super::super::library::temp_dir("scripts-busy");
        let heard = Arc::new(Heard::default());
        let mut s = Scripts::default();
        s.hands(heard.clone());
        s.turn_on(on(&dir, "busy", "Busy", &["commands"], BUSY));
        s.turn_on(on(&dir, "quiet", "Quiet", &["pings"], "pyr.on('ping', () => false)"));
        let place = Place { me: "Rae".into(), server: "Camp".into(), channel: "general".into() };
        s.ask("busy", Request::Command { name: "go".into(), args: String::new() }, From::Command(None), place, None);
        wait("its first", || {
            s.step();
            heard.0.lock().iter().any(|h| h.contains("again")).then_some(())
        });
        let to = s.pinged().unwrap();
        let sounds = || heard.0.lock().iter().filter(|h| *h == "sound").count();
        for n in 1..=4 {
            let t = Instant::now();
            assert!(to(json!({ "text": "hey" }), note()));
            wait("the ping", || (sounds() >= n).then_some(()));
            assert!(t.elapsed() < Duration::from_millis(1_500), "{n}: {:?}", t.elapsed());
            std::thread::sleep(Duration::from_millis(300));
        }
        std::thread::sleep(Duration::from_secs(4));
        let said = heard.0.lock().iter().filter(|h| h.contains("again")).count();
        assert!((1..=NOTES as usize + 1).contains(&said), "{said} times");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// From a line in a message's menu to a ping an hour later, with Pyr closed in between; and its panel says how many.
    #[test]
    fn a_reminder_rings_when_its_due_also_after_pyr_was_closed() {
        let dir = super::super::library::temp_dir("scripts");
        let heard = Arc::new(Heard::default());
        let mut s = Scripts::default();
        s.hands(heard.clone());
        s.turn_on(on(&dir, "remind", "Remind me", &["menu", "pings", "panel", "saves"], REMIND));
        let place = Place { me: "Rae".into(), server: "Camp".into(), channel: "general".into() };
        assert_eq!(s.menus()[0].1.words, "Remind me");
        s.ask("remind", Request::Menu { id: "later".into(), message: json!({ "id": 5, "text": "Game night" }) }, From::Menu(Pos2::ZERO), place.clone(), None);
        wait("its box", || {
            assert!(s.step().is_empty());
            s.open.as_ref().map(|_| ())
        });
        let o = s.open.as_mut().unwrap();
        assert!(matches!(&o.widgets[0], Widget::Heading { text } if text == "Game night"));
        // (What's put in its boxes, and one that's left as it was.)
        let values = json!({ "mins": "60", "loud": true });
        s.ask("remind", Request::Did { id: "set".into(), value: Value::Null, values }, From::Box, place.clone(), None);
        let out = wait("set", || Some(s.step()).filter(|o| !o.is_empty()));
        assert!(matches!(&out[..], [Outcome::Toast(t, false)] if t == "Remind me: Set") && s.open.is_none());
        let file = dir.join("remind.timers.json");
        let kept: Vec<Timer> = wait("kept", || serde_json::from_slice(&std::fs::read(&file).ok()?).ok());
        assert!((kept[0].at - pyr_proto::now_ms() - 3_600_000).abs() < 10_000 && kept[0].carry == json!(true), "{kept:?}");
        wait("its panel", || {
            s.step();
            s.panel("remind", "side", &place).filter(|p| p.widgets == [Widget::Text { text: "1 set in general".into(), dim: false }]).map(|_| ())
        });
        assert!(s.panel("remind", "window", &place).is_none(), "it has none there");
        // Pyr's closed; an hour goes by.
        drop(s);
        std::fs::write(&file, serde_json::to_vec(&[Timer { at: pyr_proto::now_ms() - 5, ..kept[0].clone() }, Timer { at: pyr_proto::now_ms() + 9_000_000, ..kept[0].clone() }]).unwrap()).unwrap();
        assert!(heard.0.lock().is_empty());
        let mut s = Scripts::default();
        s.hands(heard.clone());
        s.turn_on(on(&dir, "remind", "Remind me", &["menu", "pings", "panel", "saves"], REMIND));
        wait("it to ring", || (heard.0.lock().len() == 2).then_some(()));
        assert_eq!(*heard.0.lock(), ["Remind me: NOW", "(Remind me: rang)"]);
        let left: Vec<Timer> = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(left.len(), 1, "the one that's still to come");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A ping's sound waits for those that have a say in it, and is there all the same if one of them never answers.
    #[test]
    fn a_ping_is_held_by_one_that_says_so() {
        let dir = super::super::library::temp_dir("scripts-pings");
        let heard = Arc::new(Heard::default());
        let mut s = Scripts::default();
        s.hands(heard.clone());
        s.turn_on(on(&dir, "dice", "Dice", &["commands"], "pyr.command('roll', 'Rolls', () => 'a 6')"));
        assert!(!s.hears_pings());
        s.turn_on(on(&dir, "quiet", "Quiet hours", &["pings"], "pyr.on('ping', p => { if (!p.mention) pyr.hold() })"));
        assert!(s.hears_pings());
        let ping = s.pinged().unwrap();
        assert!(ping(json!({ "from": "Gonz", "mention": false }), note()) && ping(json!({ "from": "Gonz", "mention": true }), note()));
        wait("one sound", || (heard.0.lock().len() == 1).then_some(()));
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(*heard.0.lock(), ["sound"], "the one that names me, and no other");
        s.turn_on(on(&dir, "stuck", "Stuck", &["pings"], "pyr.on('ping', () => { for (;;) {} })"));
        s.turn_off("quiet");
        let t = Instant::now();
        s.pinged().unwrap()(json!({ "mention": false }), note());
        wait("its sound all the same", || (heard.0.lock().len() == 2).then_some(()));
        assert!(t.elapsed() < PATIENCE + Duration::from_millis(700), "{:?}", t.elapsed());
        // A command's answer is sent where it was typed, as a reply if it was one.
        s.ask("dice", Request::Command { name: "roll".into(), args: String::new() }, From::Command(Some(9)), Place::default(), Some(("camp".into(), 4)));
        let out = wait("a roll", || Some(s.step()).filter(|o| !o.is_empty()));
        assert!(matches!(&out[..], [Outcome::Send { key, channel: 4, text, reply_to: Some(9) }] if key == "camp" && text == "a 6"));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// One that wakes itself without end, and pings each time, is held to so much.
    #[test]
    fn one_that_never_rests_is_slowed_down() {
        let dir = super::super::library::temp_dir("scripts-restless");
        let heard = Arc::new(Heard::default());
        let mut s = Scripts::default();
        s.hands(heard.clone());
        s.turn_on(on(&dir, "loud", "Loud", &["commands", "pings"], "pyr.command('go', '', () => { for (let i = 0; i < 40; i++) pyr.ping('hey ' + i); pyr.after(0, 'again') }); pyr.on('again', () => { pyr.after(0, 'again') })"));
        let asked = pyr_proto::now_ms();
        // (Three of an answer's are let through, whatever it asks for: `addon`. Six of those are more than its ten.)
        for _ in 0..6 {
            s.ask("loud", Request::Command { name: "go".into(), args: String::new() }, From::Command(None), Place::default(), None);
        }
        wait("ten pings", || {
            s.step();
            (heard.0.lock().len() >= PINGS as usize).then_some(())
        });
        let file = dir.join("loud.timers.json");
        let next = || serde_json::from_slice::<Vec<Timer>>(&std::fs::read(&file).ok()?).ok()?.first().map(|t| t.at);
        let first = wait("its next waking", next);
        // (From when it was asked, not from now: on a busy PC "now" was a good while after.)
        assert!(first - asked >= SOONEST, "it wakes no sooner than that");
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!((heard.0.lock().len(), next()), (PINGS as usize, Some(first)));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// One of those that come with Pyr's Library, as it is there, and what it says it uses.
    fn ours(dir: &Path, id: &str) -> On {
        let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/made").join(id);
        let m: Manifest = serde_json::from_slice(&std::fs::read(from.join("plugin.json")).unwrap()).unwrap();
        on(dir, id, &m.name, &m.uses.iter().map(String::as_str).collect::<Vec<_>>(), &std::fs::read_to_string(from.join("main.js")).unwrap())
    }

    /// Remind me, as it's sent in: what's set rings once, also when Pyr was closed for a good while as it was due (it was dropped then: only a minute late, or never),
    /// and one that's forgotten doesn't.
    #[test]
    fn remind_me_rings_for_what_was_due_while_pyr_was_closed() {
        let dir = super::super::library::temp_dir("scripts-remind-me");
        let heard = Arc::new(Heard::default());
        let begin = || {
            let mut s = Scripts::default();
            s.hands(heard.clone());
            s.turn_on(ours(&dir, "remind-me"));
            s
        };
        let mut s = begin();
        let place = Place { me: "Rae".into(), server: "Camp".into(), channel: "general".into() };
        for typed in ["30 take the pizza out", "90 feed the cat"] {
            s.ask("remind-me", Request::Command { name: "remind".into(), args: typed.into() }, From::Command(None), place.clone(), None);
            let out = wait("it's set", || Some(s.step()).filter(|o| !o.is_empty()));
            assert!(matches!(&out[..], [Outcome::Toast(t, false)] if t.starts_with("Remind me: I'll remind you ")), "{typed}");
        }
        let (timers, saves) = (dir.join("remind-me.timers.json"), dir.join("remind-me.saves.json"));
        let kept = || serde_json::from_slice::<Vec<Timer>>(&std::fs::read(&timers).unwrap_or_default()).unwrap_or_default();
        wait("both kept", || (kept().len() == 2).then_some(()));
        // From a message's menu, and forgotten there again.
        let first = kept()[0].clone();
        assert!((first.at - pyr_proto::now_ms() - 30 * 60_000).abs() < 10_000, "{first:?}");
        s.ask("remind-me", Request::Menu { id: "remind".into(), message: json!({ "id": 5, "from": "Mara", "text": "Game night" }) }, From::Menu(Pos2::ZERO), place.clone(), None);
        wait("its box", || {
            s.step();
            s.open.as_ref().map(|_| ())
        });
        let forget = format!("forget-{}", first.carry["id"].as_str().unwrap());
        s.ask("remind-me", Request::Did { id: "in-20".into(), value: Value::Null, values: json!({}) }, From::Box, place.clone(), None);
        wait("three", || {
            s.step();
            (kept().len() == 3).then_some(())
        });
        s.ask("remind-me", Request::Did { id: forget, value: Value::Null, values: json!({}) }, From::Box, place, None);
        wait("the pizza's forgotten", || {
            s.step();
            (kept().len() == 2).then_some(())
        });
        // Pyr's closed for an hour: the one from the menu was due forty minutes ago, the cat's half an hour from now.
        drop(s);
        let earlier = |v: &mut Value| v["at"] = json!(v["at"].as_i64().unwrap() - 3_600_000);
        let mut t = serde_json::to_value(kept()).unwrap();
        t.as_array_mut().unwrap().iter_mut().for_each(earlier);
        std::fs::write(&timers, t.to_string()).unwrap();
        let mut k: Value = serde_json::from_slice(&std::fs::read(&saves).unwrap()).unwrap();
        k["set"].as_array_mut().unwrap().iter_mut().for_each(earlier);
        std::fs::write(&saves, k.to_string()).unwrap();
        assert!(heard.0.lock().is_empty());
        let s = begin();
        wait("it to ring", || (!heard.0.lock().is_empty()).then_some(()));
        std::thread::sleep(Duration::from_millis(300));
        let said = heard.0.lock().clone();
        assert!(matches!(&said[..], [one] if one.starts_with("Remind me: Mara in general: Game night (")), "{said:?}");
        wait("off the disk", || (kept().len() == 1).then_some(()));
        assert_eq!(kept()[0].carry["text"], "feed the cat");
        // And it's over: the next Pyr has nothing to say of it.
        drop(s);
        let _s = begin();
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(heard.0.lock().len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Quiet hours, as it's sent in: within them a message makes no sound, and one that names me does; outside them, every one.
    #[test]
    fn quiet_hours_keeps_messages_quiet_and_lets_mentions_through() {
        let dir = super::super::library::temp_dir("scripts-quiet-hours");
        let hour = chrono::Timelike::hour(&chrono::Local::now()) as i32;
        for (from, to, sounds) in [((hour + 23) % 24, (hour + 2) % 24, 1), ((hour + 2) % 24, (hour + 4) % 24, 2)] {
            std::fs::write(dir.join("quiet-hours.saves.json"), json!({ "hours": { "from": from, "to": to, "mentions": true, "on": true } }).to_string()).unwrap();
            let heard = Arc::new(Heard::default());
            let mut s = Scripts::default();
            s.hands(heard.clone());
            s.turn_on(ours(&dir, "quiet-hours"));
            let ping = s.pinged().unwrap();
            assert!(ping(json!({ "from": "Gonz", "mention": false }), note()) && ping(json!({ "from": "Gonz", "mention": true }), note()));
            wait("the last of them", || (heard.0.lock().len() == sounds).then_some(()));
            std::thread::sleep(Duration::from_millis(150));
            assert_eq!(heard.0.lock().len(), sounds, "from {from} to {to}, at {hour}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Polls, as it's sent in: opened from its button and filled in with Enter alone, it's posted with a number to press for each answer, and its box is closed.
    #[test]
    fn a_poll_is_posted_with_a_number_for_each_answer() {
        let dir = super::super::library::temp_dir("scripts-polls");
        let mut s = Scripts::default();
        s.turn_on(ours(&dir, "polls"));
        let (place, here) = (Place { me: "Rae".into(), server: "Camp".into(), channel: "general".into() }, Some(("camp".to_string(), 4)));
        s.ask("polls", Request::Button { id: "poll".into() }, From::Button(Pos2::ZERO), place.clone(), here.clone());
        wait("its box", || {
            s.step();
            s.open.as_ref().map(|_| ())
        });
        let enter = |s: &mut Scripts, id: &str, values: Value| {
            s.ask("polls", Request::Did { id: id.into(), value: values[id].clone(), values }, From::Box, place.clone(), here.clone());
            let mut out = Vec::new();
            wait("an answer", || {
                out.extend(s.step());
                (!s.busy("polls")).then_some(())
            });
            out
        };
        // At the first answer it's on to the next; with one answer, what's missing is said; with two, it's posted.
        assert!(enter(&mut s, "answer-0", json!({ "question": "Game night?", "answer-0": "Friday", "answer-1": "" })).is_empty());
        assert!(enter(&mut s, "answer-1", json!({ "question": "Game night?", "answer-0": "", "answer-1": "Saturday" })).is_empty());
        let says = |s: &Scripts| format!("{:?}", s.open.as_ref().map(|o| &o.widgets));
        assert!(says(&s).contains("It needs two answers"), "{}", says(&s));
        let out = enter(&mut s, "answer-1", json!({ "question": "Game night?", "answer-0": "Friday", "answer-1": "Saturday" }));
        let text = "📊 **Game night?**\n1️⃣ Friday\n2️⃣ Saturday";
        assert!(matches!(&out[..], [Outcome::Send { text: t, channel: 4, reply_to: None, .. }, Outcome::React { emoji, .. }] if t == text && emoji[..] == ["1️⃣", "2️⃣"]), "{}", out.len());
        assert!(s.open.is_none(), "and its box is closed");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// What a panel of one of them shows, once it's been drawn.
    fn drawn(s: &mut Scripts, id: &str, at: &str, place: &Place) -> String {
        wait("its panel", || {
            s.step();
            s.panel(id, at, place).filter(|p| !p.widgets.is_empty()).map(|p| format!("{:?}", p.widgets))
        })
    }

    /// One that says how long there is to go is drawn again by itself, as often as it asks to be; one that doesn't ask stays as it is. And half a letter in an answer is no
    /// reason not to read the rest.
    #[test]
    fn a_panel_is_drawn_again_as_time_goes_by() {
        let dir = super::super::library::temp_dir("scripts-every");
        let mut s = Scripts::default();
        s.turn_on(on(&dir, "clock", "Clock", &["panel"], "let n = 0, m = 0; pyr.panel('side', () => [pyr.text(`${++n} times`)], { every: 60 }); pyr.panel('channels', () => [pyr.text(`${++m} times`)])"));
        s.turn_on(on(&dir, "half", "Half", &["panel"], "pyr.panel('side', () => [pyr.text('🔥🔥'.slice(0, 3)), pyr.text('a \\\\ud83d b')])"));
        let place = Place { me: "Rae".into(), ..Default::default() };
        assert_eq!((s.every("clock", "side"), s.every("clock", "channels")), (Some(Duration::from_secs(60)), None));
        for (at, after) in [("side", "2 times"), ("channels", "1 times")] {
            assert!(drawn(&mut s, "clock", at, &place).contains("1 times"));
            // (A minute later.)
            s.shown.get_mut(&("clock".to_string(), at.to_string())).unwrap().since = Instant::now().checked_sub(Duration::from_secs(61));
            s.panel("clock", at, &place);
            let t = Instant::now();
            while !drawn(&mut s, "clock", at, &place).contains(after) || t.elapsed() < Duration::from_millis(300) {
                assert!(t.elapsed() < Duration::from_secs(10), "{at}: {}", drawn(&mut s, "clock", at, &place));
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        let half = drawn(&mut s, "half", "side", &place);
        assert!(half.contains("🔥\u{fffd}") && half.contains("ud83d b"), "{half}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn it_says_where_to_look() {
        use super::super::addon::{AddonInfo, CommandInfo, Handle};
        let i = |panels: &[&str], buttons: usize, menus: usize, command: Option<&str>| AddonInfo {
            panels: panels.iter().map(|p| p.to_string()).collect(),
            buttons: vec![Handle::default(); buttons],
            menus: vec![Handle::default(); menus],
            commands: command.map(|c| CommandInfo { name: c.into(), help: String::new() }).into_iter().collect(),
            ..Default::default()
        };
        assert_eq!(whereabouts(&i(&[], 0, 0, None)), "");
        assert_eq!(whereabouts(&i(&["side"], 0, 0, None)), "beside the chat");
        assert_eq!(whereabouts(&i(&["window", "channels"], 2, 1, Some("due"))), "in a window of its own, over your channels, by the message box, in a message's menu and as /due");
    }

    /// A day that's picked stays picked when the days move on at midnight, for as long as it's still one of them. What the plugin says is in a box of its own, or in a switch, it
    /// has the last word on.
    #[test]
    fn what_was_picked_stays_as_the_days_move_on() {
        let choice = |days: &[&str], v: &str| Widget::Choice { id: "day".into(), among: days.iter().map(|d| d.to_string()).collect(), value: v.into() };
        let at = |days: &[&str], v: &str, on: bool| vec![Widget::Row { widgets: vec![choice(days, v)] }, Widget::Toggle { id: "loud".into(), label: "Loud".into(), on }];
        let picked = |v: &str| BTreeMap::from([("day".to_string(), json!(v)), ("loud".to_string(), json!(true))]);
        let after = |was: &[Widget], now: &[Widget], v: &str| {
            let mut values = picked(v);
            let still = still_there(was, now, &values);
            carry(was, now, &mut values);
            values.extend(still);
            values
        };
        let was = at(&["Today, Dec 26", "Sun, Dec 27", "Mon, Dec 28"], "Today, Dec 26", false);
        let now = at(&["Today, Dec 27", "Mon, Dec 28", "Tue, Dec 29"], "Today, Dec 27", false);
        assert_eq!(after(&was, &now, "Mon, Dec 28"), picked("Mon, Dec 28"));
        assert_eq!(after(&was, &now, "Sun, Dec 27"), BTreeMap::from([("loud".to_string(), json!(true))]), "that one's called something else now: it's the plugin's word");
        assert_eq!(after(&was, &at(&["Today, Dec 26", "Sun, Dec 27", "Mon, Dec 28"], "Sun, Dec 27", true), "Mon, Dec 28"), BTreeMap::new(), "of the same few it says another is picked, and that it's loud");
        assert_eq!(after(&was, &was, "Mon, Dec 28"), picked("Mon, Dec 28"));
    }

    /// Scoreboard, as it's sent in: names go in one after another, each into a box of its own, the points count up and down with everyone in their place, the first three
    /// have a medal (the same one for as many points), and it's posted with whoever has most at the top.
    #[test]
    fn the_scoreboard_keeps_the_score_and_posts_it() {
        let dir = super::super::library::temp_dir("scripts-scoreboard");
        let mut s = Scripts::default();
        s.turn_on(ours(&dir, "scoreboard"));
        let (place, here) = (Place { me: "Rae".into(), ..Default::default() }, Some(("camp".to_string(), 4)));
        drawn(&mut s, "scoreboard", "side", &place);
        let mut did = |id: &str, value: Value| {
            s.ask("scoreboard", Request::Did { id: id.into(), value, values: json!({}) }, From::Panel("side".into()), place.clone(), here.clone());
            let mut out = Vec::new();
            wait("an answer", || {
                out.extend(s.step());
                (!s.busy("scoreboard")).then_some(())
            });
            // (As it is a while later: what's gone in a frame or two nobody reads.)
            for _ in 0..12 {
                s.panel("scoreboard", "side", &place);
                std::thread::sleep(Duration::from_millis(4));
                out.extend(s.step());
            }
            let shown = s.panel("scoreboard", "side", &place).unwrap();
            assert!(shown.wrong.is_none(), "{:?}", shown.wrong);
            let bars: Vec<String> = shown.widgets.iter().filter_map(|w| if let Widget::Bar { label, value, .. } = w { Some(format!("{label} {value}")) } else { None }).collect();
            let box_now = shown.widgets.iter().find_map(|w| if let Widget::Input { id, .. } = w { Some(id.clone()) } else { None });
            let words: Vec<&str> = shown.widgets.iter().filter_map(|w| if let Widget::Text { text, .. } = w { Some(text.as_str()) } else { None }).collect();
            (bars.join(", "), box_now.unwrap_or_default(), out, words.join(" "))
        };
        assert_eq!(did("name-0", json!("Mara")).1, "name-1");
        assert_eq!(did("name-1", json!(" Theo ")).0, "Mara 0, Theo 0");
        let twice = did("name-2", json!("theo"));
        assert!(twice.0 == "Mara 0, Theo 0" && twice.3.contains("theo is playing already"), "{} {}", twice.0, twice.3);
        assert_eq!(did("name-2", json!("Wren")).1, "name-3");
        // (A long one is cut short, and not in the middle of an emoji.)
        let long = format!("{}🔥🔥", "a".repeat(29));
        assert_eq!(did("name-3", json!(long)).0, format!("Mara 0, Theo 0, Wren 0, {}🔥 0", "a".repeat(29)));
        assert_eq!(did("gone-4", Value::Null).1, "name-4");
        let all = [("more-2", "Mara 0, 🥇 Theo 1, Wren 0"), ("more-2", "Mara 0, 🥇 Theo 2, Wren 0"), ("more-3", "Mara 0, 🥇 Theo 2, 🥈 Wren 1"), ("more-1", "🥈 Mara 1, 🥇 Theo 2, 🥈 Wren 1"), ("less-2", "🥇 Mara 1, 🥇 Theo 1, 🥇 Wren 1"), ("more-2", "🥈 Mara 1, 🥇 Theo 2, 🥈 Wren 1")];
        for (id, now) in all {
            assert_eq!(did(id, Value::Null).0, now, "{id}");
        }
        let out = did("post", Value::Null).2;
        let text = "🏆 **Scoreboard**\n🥇 Theo: 2 points\n🥈 Mara: 1 point\n🥈 Wren: 1 point";
        assert!(matches!(&out[..], [Outcome::Send { text: t, channel: 4, .. }] if t == text), "{}", out.len());
        assert_eq!(did("gone-3", Value::Null).0, "🥈 Mara 1, 🥇 Theo 2");
        assert_eq!(did("again", Value::Null).0, "Mara 0, Theo 0");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Event board, as it's sent in: what's put up is over the channels, told in the chat with its day and time, and goes on somebody else's board from that message as
    /// the very same moment; it rings when it starts, once, and what's taken down doesn't.
    #[test]
    fn an_event_goes_from_one_board_to_another_and_rings() {
        let dir = super::super::library::temp_dir("scripts-event-board");
        let begin = |name: &str| {
            let (dir, heard) = (dir.join(name), Arc::new(Heard::default()));
            std::fs::create_dir_all(&dir).unwrap();
            let mut s = Scripts::default();
            s.hands(heard.clone());
            s.turn_on(ours(&dir, "event-board"));
            (s, heard, dir)
        };
        let (place, here) = (Place { me: "Rae".into(), ..Default::default() }, Some(("camp".to_string(), 4)));
        let answer = |s: &mut Scripts, q: Request, from: From| {
            s.ask("event-board", q, from, place.clone(), here.clone());
            let mut out = Vec::new();
            wait("an answer", || {
                out.extend(s.step());
                (!s.busy("event-board")).then_some(())
            });
            out
        };
        let did = |id: &str, values: Value| Request::Did { id: id.into(), value: values.get(id).cloned().unwrap_or_default(), values };
        let window = || From::Panel("window".into());
        let up = |dir: &Path| -> Vec<Value> { serde_json::from_slice::<Value>(&std::fs::read(dir.join("event-board.saves.json")).unwrap()).unwrap()["events"].as_array().unwrap().clone() };
        let timers = |dir: &Path| serde_json::from_slice::<Vec<Timer>>(&std::fs::read(dir.join("event-board.timers.json")).unwrap_or_default()).unwrap_or_default();
        let (mut mine, _, my_dir) = begin("mine");
        drawn(&mut mine, "event-board", "window", &place);
        assert!(drawn(&mut mine, "event-board", "channels", &place).contains("Nothing yet."));
        // Without a name it says so. Then: tomorrow, at half past nine in the evening, by this PC's clock.
        // (Each day by its date.)
        let tomorrow = (chrono::Local::now().date_naive() + chrono::Days::new(1)).and_hms_opt(21, 30, 0).unwrap().and_local_timezone(chrono::Local).unwrap();
        let on = |days: i64, word: &str| format!("{word}, {}", (tomorrow + chrono::TimeDelta::days(days - 1)).format("%b %-d"));
        // (What it says to that is there to be read, for longer than a frame or two.)
        let still = |s: &mut Scripts, words: &str| {
            for _ in 0..30 {
                s.step();
                let now = format!("{:?}", s.panel("event-board", "window", &place).unwrap().widgets);
                assert!(now.contains(words), "{words}: {now}");
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        answer(&mut mine, did("put", json!({ "what-0": " ", "day": on(1, "Tomorrow"), "hour": "9:30 PM" })), window());
        still(&mut mine, "Give it a name");
        assert!(drawn(&mut mine, "event-board", "window", &place).contains(&on(1, "Tomorrow")));
        // (On a board that's been open since the day before yesterday, that day's "Tomorrow" was yesterday.)
        answer(&mut mine, did("put", json!({ "what-0": "Too late", "day": on(-1, "Tomorrow"), "hour": "9:30 PM" })), window());
        still(&mut mine, "been already");
        answer(&mut mine, did("put", json!({ "what-0": "Game night", "day": on(1, "Sun"), "hour": "9:30 PM" })), window());
        let event = up(&my_dir)[0].clone();
        assert_eq!((event["name"].as_str(), event["at"].as_i64()), (Some("Game night"), Some(tomorrow.timestamp_millis())));
        wait("it's over the channels", || drawn(&mut mine, "event-board", "channels", &place).contains("Tomorrow, 9:30 PM").then_some(()));
        wait("both its rings", || (timers(&my_dir).len() == 2).then_some(()));
        // Told: whoever has a board too puts it on theirs.
        let out = answer(&mut mine, did(&format!("tell-{}", event["id"].as_str().unwrap()), json!({})), window());
        let Some(Outcome::Send { text, channel: 4, .. }) = out.first() else { panic!("{} came of it", out.len()) };
        assert!(text.starts_with(&format!("📅 **Game night**\n{}, 9:30 PM (UTC", tomorrow.format("%A, %B %-d, %Y"))), "{text}");
        let (mut theirs, _, their_dir) = begin("theirs");
        let menu = |text: &str| Request::Menu { id: "board".into(), message: json!({ "id": 5, "from": "Rae", "text": text }) };
        for _ in 0..2 {
            let out = answer(&mut theirs, menu(text), From::Menu(Pos2::ZERO));
            assert!(matches!(&out[..], [Outcome::Toast(..)]));
        }
        assert_eq!(up(&their_dir).iter().map(|e| e["at"].clone()).collect::<Vec<_>>(), [event["at"].clone()], "the same moment, and once");
        // From a place where it's another time of day; and one that no board can read.
        answer(&mut theirs, menu("📅 **Breakfast**\nSaturday, January 1, 2095, 12:15 AM (UTC+5:30)"), From::Menu(Pos2::ZERO));
        answer(&mut theirs, menu("📅 **Lunch**\nsome time next week"), From::Menu(Pos2::ZERO));
        let at = chrono::DateTime::parse_from_rfc3339("2095-01-01T00:15:00+05:30").unwrap().timestamp_millis();
        assert_eq!(up(&their_dir).iter().map(|e| (e["name"].as_str().unwrap().to_string(), e["at"].as_i64().unwrap())).collect::<Vec<_>>(), [("Game night".to_string(), tomorrow.timestamp_millis()), ("Breakfast".to_string(), at)]);
        // Taken down again, it doesn't ring.
        answer(&mut mine, did(&format!("down-{}", event["id"].as_str().unwrap()), json!({})), window());
        wait("its rings are gone", || timers(&my_dir).is_empty().then_some(()));
        assert!(up(&my_dir).is_empty());
        // Pyr's closed, and it's as it starts that it's opened again: one ring for that, and nothing of the quarter of an hour before.
        drop(theirs);
        let now = pyr_proto::now_ms();
        let mut saves: Value = serde_json::from_slice(&std::fs::read(their_dir.join("event-board.saves.json")).unwrap()).unwrap();
        saves["events"][0]["at"] = json!(now - 1000);
        std::fs::write(their_dir.join("event-board.saves.json"), saves.to_string()).unwrap();
        let mut t = serde_json::to_value(timers(&their_dir)).unwrap();
        for t in t.as_array_mut().unwrap().iter_mut().filter(|t| t["at"].as_i64().unwrap() <= tomorrow.timestamp_millis()) {
            let soon = t["id"].as_str().unwrap().starts_with("soon");
            t["at"] = json!(now - if soon { 900_000 } else { 1000 });
        }
        std::fs::write(their_dir.join("event-board.timers.json"), t.to_string()).unwrap();
        let (_theirs, heard, _) = begin("theirs");
        wait("it to ring", || (!heard.0.lock().is_empty()).then_some(()));
        std::thread::sleep(Duration::from_millis(1500));
        assert_eq!(*heard.0.lock(), ["Event board: Game night starts now"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// What a script asks for as it starts is done like anything else it asks for; and what it sets each time it starts, it has once.
    #[test]
    fn what_a_script_asks_for_as_it_starts_is_done() {
        let dir = super::super::library::temp_dir("scripts-first");
        let heard = Arc::new(Heard::default());
        let file = dir.join("tick.timers.json");
        for _ in 0..3 {
            let mut s = Scripts::default();
            s.hands(heard.clone());
            s.turn_on(on(&dir, "tick", "Tick", &["pings"], "pyr.ping('up'); pyr.toast('hello'); pyr.after(3600, 'tick'); pyr.after(0, 'soon'); pyr.on('soon', () => pyr.ping('soon'))"));
            wait("all of it", || (heard.0.lock().len() == 3).then_some(()));
            assert_eq!(std::mem::take(&mut *heard.0.lock()), ["Tick: up", "(Tick: hello)", "Tick: soon"]);
            let kept: Vec<Timer> = wait("only its next", || serde_json::from_slice::<Vec<Timer>>(&std::fs::read(&file).ok()?).ok().filter(|k| k.len() == 1));
            assert_eq!(kept[0].id, "tick");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// One that takes longer over its answer than anybody waits is heard all the same; and what it's woken for is on the disk till it has been.
    #[test]
    fn a_late_answer_isnt_lost_and_nothings_off_the_disk_before_it() {
        let dir = super::super::library::temp_dir("scripts-late");
        let heard = Arc::new(Heard::default());
        let file = dir.join("slow.timers.json");
        std::fs::write(&file, json!([{ "at": 5, "id": "due", "carry": "the cat" }]).to_string()).unwrap();
        let mut s = Scripts { patience: Some(Duration::ZERO), ..Default::default() };
        s.hands(heard.clone());
        s.turn_on(on(&dir, "slow", "Slow", &["pings"], "let x = 0; pyr.on('due', what => { for (let i = 0; i < 60_000; i++) x += i % 7; pyr.ping(what) })"));
        let mut before = 0;
        wait("it", || {
            // (Asked for in this order: heard first, or it could be off the disk by then.)
            let not_yet = heard.0.lock().is_empty();
            before += usize::from(not_yet && file.exists());
            (!not_yet).then_some(())
        });
        assert_eq!(*heard.0.lock(), ["Slow: the cat"]);
        assert!(before > 0);
        wait("off the disk", || (!file.exists()).then_some(()));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Reading along: what's new in the open channel, in order, and nothing that was there before.
    #[test]
    fn messages_are_told_once_as_they_come() {
        let dir = super::super::library::temp_dir("scripts-reads");
        let heard = Arc::new(Heard::default());
        let mut s = Scripts::default();
        s.hands(heard.clone());
        s.turn_on(on(&dir, "count", "Count", &["messages", "pings"], "pyr.on('message', m => pyr.ping(`${m.text} in ${pyr.channel}`))"));
        let log = |to: i64| (1..=to).map(|i| (i, json!({ "id": i, "text": i.to_string() })));
        let place = Place { channel: "general".into(), ..Default::default() };
        s.reads_from("camp", 1, 3);
        s.reads("camp", 1, log(3), &place);
        s.reads("camp", 1, log(5), &place);
        s.reads("camp", 1, log(5), &place);
        wait("two", || (heard.0.lock().len() == 2).then_some(()));
        assert_eq!(*heard.0.lock(), ["Count: 4 in general", "Count: 5 in general"]);
        s.reads_from("camp", 2, 5);
        s.reads("camp", 2, log(5), &place);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(heard.0.lock().len(), 2, "another channel's opened: what's there isn't news");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Behind a busy channel read by one that's slow over each message, a ping sounds at once; and that one isn't given more than it can get through. (Each was waited for,
    /// and pings came half a minute late.)
    #[test]
    fn a_ping_doesnt_wait_for_whats_read() {
        let dir = super::super::library::temp_dir("scripts-behind");
        let heard = Arc::new(Heard::default());
        let mut s = Scripts::default();
        s.hands(heard.clone());
        s.turn_on(on(&dir, "slow", "Slow", &["messages"], "let x = 0; pyr.on('message', m => { for (let i = 0; i < 300_000; i++) x += i % 7; pyr.toast(m.text) })"));
        s.turn_on(on(&dir, "quiet", "Quiet", &["pings"], "pyr.on('ping', () => {})"));
        let place = Place { channel: "general".into(), ..Default::default() };
        s.reads_from("camp", 1, 0);
        s.reads("camp", 1, (1..=40).map(|i| (i, json!({ "id": i, "text": i.to_string() }))), &place);
        let t = Instant::now();
        assert!(s.pinged().unwrap()(json!({ "from": "Gonz", "mention": true }), note()));
        wait("its sound", || (!heard.0.lock().is_empty()).then_some(()));
        assert!(t.elapsed() < PATIENCE, "{:?}", t.elapsed());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn whats_typed_stays_unless_the_plugin_says_otherwise() {
        let input = |v: Option<&str>| Widget::Input { id: "q".into(), hint: String::new(), value: v.map(str::to_string) };
        let toggle = |on| Widget::Toggle { id: "t".into(), label: String::new(), on };
        let typed = || BTreeMap::from([("q".to_string(), json!("typed")), ("t".to_string(), json!(true)), ("gone".to_string(), json!(1))]);
        let mut v = typed();
        carry(&[input(None), toggle(false)], &[Widget::Row { widgets: vec![input(None)] }, toggle(false)], &mut v);
        assert_eq!(v, BTreeMap::from([("q".to_string(), json!("typed")), ("t".to_string(), json!(true))]));
        let mut v = typed();
        carry(&[input(None), toggle(false)], &[input(Some("new")), toggle(false)], &mut v);
        assert_eq!(v.keys().collect::<Vec<_>>(), ["t"]);
    }
}
