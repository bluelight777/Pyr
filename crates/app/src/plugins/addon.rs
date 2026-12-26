//! Add-ons: WebAssembly run inside Pyr in a sandbox.
//!
//! A module may import nothing at all (so it can't reach files, the network or anything else
//! on the PC), and gets a fuel budget per call and a memory limit; each runs on a thread of its
//! own, so a slow one never holds up Pyr's window. Pyr and an add-on swap JSON: see the
//! plugin kit (`plugins/kit`) for the other side. An add-on that traps (a panic, running out of
//! fuel) is stopped until it's started again.
//!
//! A plugin made in the Studio (0.17.0) runs the same way: what's in the sandbox is Pyr's own small JavaScript engine
//! (`script/`: QuickJS built to WebAssembly, importing nothing), and the plugin's script is the first thing it's handed. It
//! answers the same questions, and a few more: buttons, menus, pings, timers. One that crashes or takes too long starts
//! again from its script by itself; what it had saved, it still has.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use wasmi::{Config, Engine, Linker, Memory, Module, Store, StoreLimits, StoreLimitsBuilder, TypedFunc, TypedResumableCall};

/// Instructions (roughly) per call, memory, module, answer and data sizes.
pub const FUEL: u64 = 300_000_000;
pub const MEMORY_MAX: usize = 64 << 20;
pub const MODULE_MAX: usize = 8 << 20;
pub const RESPONSE_MAX: usize = 256 << 10;
pub const STORE_MAX: usize = 64 << 10;
/// Longest message an add-on can have sent (a chat message's limit).
pub const SAY_MAX: usize = 4000;
pub const WIDGETS_MAX: usize = 200;
/// A script's call is stopped by the clock, not by a count: what the engine it runs in counts has little to do with how
/// long it takes. It's looked at after each of these many. (By its thread's own clock: on a PC that's busy it isn't to blame
/// for waiting its turn. So much of that, though, whatever it is.)
const SLICE: u64 = 2_000_000_000;
const LONGEST: Duration = Duration::from_millis(1500);
const LONGEST_WAITED: Duration = Duration::from_secs(6);
/// A script that crashes is started again, so often in a minute at most.
const AGAIN: usize = 3;

/// The engine a plugin's script runs in (`script/runner.c`, `prelude.js`; built by `script/build.sh`).
static RUNNER: &[u8] = include_bytes!("../../assets/script-runner.wasm.gz");

/// What an add-on is made of.
#[derive(Clone)]
pub enum Code {
    /// WebAssembly made with the app kit.
    Module(Vec<u8>),
    /// A script made in the Studio: what it's called, its file's name, the script, and what it says it uses.
    Script { name: String, file: String, source: String, uses: Vec<String> },
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct CommandInfo {
    pub name: String,
    #[serde(default)]
    pub help: String,
}

/// A button by the message box, or a line in a message's menu.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Handle {
    pub id: String,
    pub icon: String,
    pub tip: String,
    pub words: String,
    /// A line in the menu of those messages alone that begin with this (all of them, if it's nothing).
    pub starts: String,
}

impl Handle {
    pub fn is_for(&self, message: &str) -> bool {
        message.trim_start().starts_with(self.starts.trim())
    }
}

/// What an add-on says it is.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct AddonInfo {
    pub name: String,
    #[serde(default)]
    pub commands: Vec<CommandInfo>,
    /// (Scripts', 0.17.0.)
    #[serde(default)]
    pub buttons: Vec<Handle>,
    #[serde(default)]
    pub menus: Vec<Handle>,
    #[serde(default)]
    pub panels: Vec<String>,
    /// Which of those are drawn again by themselves, after how many seconds.
    #[serde(default)]
    pub every: BTreeMap<String, u32>,
    /// What it listens for ("ping", "message", and what it named itself).
    #[serde(default)]
    pub on: Vec<String>,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Panel {
    #[serde(default)]
    pub widgets: Vec<Widget>,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Widget {
    Heading { text: String },
    Text { text: String, #[serde(default)] dim: bool },
    Button { id: String, label: String },
    Input { id: String, #[serde(default)] hint: String, #[serde(default)] value: Option<String> },
    Row { widgets: Vec<Widget> },
    Divider,
    /// One of a few.
    Choice { id: String, among: Vec<String>, #[serde(default)] value: String },
    Toggle { id: String, label: String, #[serde(default)] on: bool },
    /// How much of the most there is: a poll's answers, say.
    Bar { label: String, value: f64, most: f64 },
    /// From a newer kit: skipped.
    #[serde(other)]
    Unknown,
}

/// An add-on's answer, as Pyr takes it (sizes already checked).
#[derive(Deserialize, Clone, Debug, Default)]
pub struct Response {
    #[serde(default)]
    pub info: Option<AddonInfo>,
    #[serde(default)]
    pub say: Option<String>,
    #[serde(default)]
    pub panel: Option<Panel>,
    #[serde(default)]
    pub store: Option<Value>,
    #[serde(default)]
    pub error: Option<String>,
    /// (A script's, 0.17.0.) Where in it something went wrong, and what it wrote in its console.
    #[serde(default, rename = "where")]
    pub at: Option<String>,
    #[serde(default)]
    pub log: Vec<LogLine>,
    #[serde(default)]
    pub toasts: Vec<String>,
    #[serde(default)]
    pub pings: Vec<PingOut>,
    #[serde(default)]
    pub timers: Vec<Timer>,
    #[serde(default)]
    pub cancel: Vec<String>,
    /// Emoji to put under what it says, for others to press.
    #[serde(default)]
    pub react: Vec<String>,
    /// Keep the ping it was asked about quiet.
    #[serde(default)]
    pub hold: bool,
    /// Open its panel ("window", or where it has one), or close what it was asked from.
    #[serde(default)]
    pub open: Option<String>,
    #[serde(default)]
    pub close: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct LogLine {
    pub kind: String,
    pub text: String,
}

/// A ping of a plugin's own.
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct PingOut {
    pub text: String,
}

/// Something to ring later, by its name, with what it's to be told then.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Timer {
    pub at: i64,
    pub id: String,
    pub carry: Value,
}

/// What Pyr tells an add-on about where it's being used.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    pub me: String,
    pub server: String,
    pub channel: String,
}

/// A request to an add-on.
#[derive(Clone, Debug)]
pub enum Request {
    Info,
    Command { name: String, args: String },
    Panel,
    Event { id: String, value: String },
    /// (Scripts', 0.17.0.) Its button by the message box; its line in a message's menu; its panel, where that is; what was
    /// done in one, with all that's in its boxes and switches; a timer of its; a ping that's come; a message in the open
    /// channel.
    Button { id: String },
    Menu { id: String, message: Value },
    PanelAt { at: String },
    Did { id: String, value: Value, values: Value },
    Timer { id: String, carry: Value },
    Ping { ping: Value },
    Message { message: Value },
}

impl Request {
    fn json(&self) -> Value {
        match self {
            Request::Info => json!({ "op": "info" }),
            Request::Command { name, args } => json!({ "op": "command", "name": name, "args": args }),
            Request::Panel => json!({ "op": "panel" }),
            Request::Event { id, value } => json!({ "op": "event", "id": id, "value": value }),
            Request::Button { id } => json!({ "op": "button", "id": id }),
            Request::Menu { id, message } => json!({ "op": "menu", "id": id, "message": message }),
            Request::PanelAt { at } => json!({ "op": "panel", "where": at }),
            Request::Did { id, value, values } => json!({ "op": "event", "id": id, "value": value, "values": values }),
            Request::Timer { id, carry } => json!({ "op": "timer", "id": id, "carry": carry }),
            Request::Ping { ping } => json!({ "op": "ping", "ping": ping }),
            Request::Message { message } => json!({ "op": "message", "message": message }),
        }
    }
}

type Reply = mpsc::Receiver<Result<Response, String>>;

struct Job {
    request: Request,
    place: Place,
    /// As if it were then (an AI that's making one sees what it does at midnight).
    then: Option<i64>,
    reply: mpsc::Sender<Result<Response, String>>,
}

/// A running add-on (its thread stops when this is dropped).
pub struct AddOn {
    pub info: AddonInfo,
    jobs: mpsc::Sender<Job>,
    /// See [`AddOn::first`].
    first: Arc<Mutex<Option<Response>>>,
    held: Arc<Mutex<bool>>,
}

/// Where its data is kept, for as long as nobody's said that nothing more of it is to be (`AddOn::hold`).
#[derive(Clone)]
struct Keeps {
    at: PathBuf,
    held: Arc<Mutex<bool>>,
}

struct Running {
    store: Store<StoreLimits>,
    memory: Memory,
    alloc: TypedFunc<i32, i32>,
    free: TypedFunc<(i32, i32), ()>,
    call: TypedFunc<(i32, i32), i64>,
    data: Value,
    keeps: Option<Keeps>,
    /// What of its data isn't on the disk yet.
    unwritten: Option<Vec<u8>>,
    /// (Tests: a time zone that isn't this PC's.)
    zones: Option<Value>,
    /// It's a script's engine: stopped by the clock, and it does only what it says it uses.
    script: Option<Vec<String>>,
    /// What a script asked for as it started.
    first: Option<Response>,
}

/// Starts what an add-on is made of: a module, or a script in the engine that's Pyr's own (made ready once, for all of them).
fn begin(code: &Code, keeps: Option<Keeps>) -> Result<Running, String> {
    let (name, file, source, uses) = match code {
        Code::Module(bytes) => return start(bytes, keeps),
        Code::Script { name, file, source, uses } => (name, file, source, uses),
    };
    static ENGINE: OnceLock<Result<(Engine, Module), String>> = OnceLock::new();
    let (engine, module) = ENGINE
        .get_or_init(|| {
            let mut bytes = Vec::new();
            std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(RUNNER), &mut bytes).map_err(|e| e.to_string())?;
            compile(&bytes)
        })
        .as_ref()
        .map_err(|e| format!("Pyr's script engine didn't start: {e}"))?;
    let mut r = instance(engine, module, keeps)?;
    r.script = Some(uses.clone());
    let first = json!({ "op": "start", "name": name, "file": file, "source": source, "uses": uses });
    let a = r.asked(first, &Place::default(), None)?;
    match a.error {
        Some(e) => Err(match a.at.as_deref().and_then(|w| w.lines().find_map(|l| place_in(l, file))) {
            Some(at) if !e.contains(&at) => format!("{e} ({at})"),
            _ => e,
        }),
        None => {
            r.first = Some(a);
            Ok(r)
        }
    }
}

/// How far ahead of UTC this PC is, from when on: the changes there are from a year ago to a year from now (seconds, minutes).
fn zones() -> Value {
    static KNOWN: Mutex<Option<(Instant, Value)>> = Mutex::new(None);
    let mut k = KNOWN.lock();
    if let Some((_, v)) = k.as_ref().filter(|k| k.0.elapsed() < Duration::from_secs(3600)) {
        return v.clone();
    }
    let ahead = |t: i64| chrono::TimeZone::timestamp_opt(&chrono::Local, t, 0).single().map_or(0, |d| chrono::Offset::fix(d.offset()).local_minus_utc() / 60);
    let v = changes(ahead, pyr_proto::now_ms() / 1000);
    *k = Some((Instant::now(), v.clone()));
    v
}

fn changes(ahead: impl Fn(i64) -> i32, now: i64) -> Value {
    const WEEK: i64 = 7 * 86_400;
    let mut t = now - 53 * WEEK;
    let mut v = vec![(t, ahead(t))];
    while t < now + 53 * WEEK && v.len() < 8 {
        let (was, next) = (v[v.len() - 1].1, t + WEEK);
        if ahead(next) != was {
            // (Between the two: to the second.)
            let (mut a, mut b) = (t, next);
            while b - a > 1 {
                let m = a + (b - a) / 2;
                if ahead(m) == was { a = m } else { b = m }
            }
            v.push((b, ahead(b)));
        }
        t = next;
    }
    json!(v)
}

/// How long this thread has been at work, since it began.
fn own_time() -> Duration {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::FILETIME;
        use windows::Win32::System::Threading::{GetCurrentThread, GetThreadTimes};
        let mut t = [FILETIME::default(); 4];
        let [made, over, kernel, user] = &mut t;
        // SAFETY: this thread's own times, into four places of ours.
        if unsafe { GetThreadTimes(GetCurrentThread(), made, over, kernel, user) }.is_ok() {
            let n = |f: FILETIME| u64::from(f.dwHighDateTime) << 32 | u64::from(f.dwLowDateTime);
            return Duration::from_nanos((n(t[2]) + n(t[3])) * 100);
        }
    }
    #[cfg(unix)]
    {
        let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        // SAFETY: as above.
        if unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) } == 0 {
            return Duration::new(t.tv_sec as u64, t.tv_nsec as u32);
        }
    }
    // (There's no such clock here: the one on the wall, then.)
    static SINCE: OnceLock<Instant> = OnceLock::new();
    SINCE.get_or_init(Instant::now).elapsed()
}

/// Where in its script a line of what went wrong is: "main.js:12".
pub fn place_in(line: &str, file: &str) -> Option<String> {
    let at = line.find(&format!("{file}:"))?;
    let row: String = line[at + file.len() + 1..].chars().take_while(char::is_ascii_digit).collect();
    (!row.is_empty()).then(|| format!("{file}:{row}"))
}

/// Compiles and starts a module: checked to import nothing and to export what the kit does.
fn start(bytes: &[u8], keeps: Option<Keeps>) -> Result<Running, String> {
    let (engine, module) = compile(bytes)?;
    instance(&engine, &module, keeps)
}

fn compile(bytes: &[u8]) -> Result<(Engine, Module), String> {
    if bytes.len() > MODULE_MAX {
        return Err(format!("the add-on is bigger than {} MB", MODULE_MAX >> 20));
    }
    let mut config = Config::default();
    config.consume_fuel(true);
    // (As deep as there's stack for, which is what's counted: at a thousand calls, a script a few hundred deep was stopped as crashed, where the engine it runs
    // in says "stack overflow" itself, and the script goes on.)
    config.set_max_recursion_depth(20_000);
    let engine = Engine::new(&config);
    let module = Module::new(&engine, bytes).map_err(|e| format!("not a valid add-on: {e}"))?;
    if let Some(i) = module.imports().next() {
        return Err(format!(
            "add-ons can't use anything from outside their sandbox, and this one asks for {}::{}",
            i.module(),
            i.name()
        ));
    }
    Ok((engine, module))
}

fn instance(engine: &Engine, module: &Module, keeps: Option<Keeps>) -> Result<Running, String> {
    let limits = StoreLimitsBuilder::new().memory_size(MEMORY_MAX).instances(1).memories(1).tables(2).table_elements(100_000).build();
    let mut store = Store::new(engine, limits);
    store.limiter(|l| l);
    store.set_fuel(FUEL).map_err(|e| e.to_string())?;
    let linker = <Linker<StoreLimits>>::new(engine);
    let instance = linker.instantiate_and_start(&mut store, module).map_err(|e| format!("the add-on didn't start: {e}"))?;
    let memory = instance.get_memory(&store, "memory").ok_or("the add-on has no memory to talk through")?;
    let need = |e: wasmi::Error| format!("it isn't a Pyr add-on (made with the app kit): {e}");
    // `pyr_alloc`, `pyr_free` and `pyr_call` (the kit since 0.9.1), or the same under the name
    // from before the rename (every add-on made before; see `pyr_proto::legacy`).
    let export = |f: &str| {
        let new = format!("pyr_{f}");
        if instance.get_export(&store, &new).is_some() { new } else { format!("{}_{f}", pyr_proto::legacy::APP_ID) }
    };
    let alloc = instance.get_typed_func::<i32, i32>(&store, &export("alloc")).map_err(need)?;
    let free = instance.get_typed_func::<(i32, i32), ()>(&store, &export("free")).map_err(need)?;
    let call = instance.get_typed_func::<(i32, i32), i64>(&store, &export("call")).map_err(need)?;
    // (What's there and can't be read just now isn't nothing: a list was begun anew, and written over, for somebody else having had it open for a moment. An outside reader, Dec 26.)
    let data = match &keeps {
        Some(k) => crate::studio::running::saved_at(&k.at, |_| true).map_err(|e| format!("what it has saved can't be read just now, so it wasn't started: {e}"))?,
        None => None,
    };
    Ok(Running { store, memory, alloc, free, call, data: data.unwrap_or(Value::Null), keeps, unwritten: None, zones: None, script: None, first: None })
}

fn clip(s: &mut String, max: usize) {
    if s.chars().count() > max {
        *s = s.chars().take(max).collect();
    }
}

/// Keeps what an add-on sends within bounds: text lengths, widget counts, ids.
fn tidy_panel(p: &mut Panel) {
    let mut left = WIDGETS_MAX;
    fn walk(ws: &mut Vec<Widget>, left: &mut usize, depth: usize) {
        ws.retain(|w| !matches!(w, Widget::Unknown));
        if ws.len() > *left {
            ws.truncate(*left);
        }
        *left -= ws.len();
        for w in ws.iter_mut() {
            match w {
                Widget::Heading { text } | Widget::Text { text, .. } => clip(text, 2000),
                Widget::Button { id, label } => {
                    clip(id, 64);
                    clip(label, 60);
                }
                Widget::Input { id, hint, value } => {
                    clip(id, 64);
                    clip(hint, 120);
                    if let Some(v) = value {
                        clip(v, 2000);
                    }
                }
                Widget::Choice { id, among, value } => {
                    clip(id, 64);
                    clip(value, 60);
                    among.truncate(50);
                    among.iter_mut().for_each(|a| clip(a, 60));
                }
                Widget::Toggle { id, label, .. } => {
                    clip(id, 64);
                    clip(label, 60);
                }
                Widget::Bar { label, value, most } => {
                    clip(label, 60);
                    for n in [value, most] {
                        if !n.is_finite() {
                            *n = 0.0;
                        }
                    }
                }
                Widget::Row { widgets } => {
                    if depth > 1 {
                        widgets.clear();
                    } else {
                        walk(widgets, left, depth + 1);
                    }
                }
                Widget::Divider | Widget::Unknown => {}
            }
        }
    }
    walk(&mut p.widgets, &mut left, 0);
}

fn tidy_info(i: &mut AddonInfo) -> Result<(), String> {
    clip(&mut i.name, 40);
    if i.name.trim().is_empty() {
        return Err("the add-on has no name".into());
    }
    i.commands.truncate(20);
    for c in &mut i.commands {
        c.name = c.name.trim_start_matches('/').to_lowercase();
        if c.name.is_empty() || c.name.len() > 24 || !c.name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') {
            return Err(format!("/{} isn't a command name Pyr can use (letters, digits and dashes)", c.name));
        }
        clip(&mut c.help, 120);
    }
    i.buttons.truncate(4);
    i.menus.truncate(4);
    i.panels.truncate(3);
    i.on.truncate(100);
    for h in i.buttons.iter_mut().chain(&mut i.menus) {
        clip(&mut h.id, 32);
        clip(&mut h.icon, 32);
        clip(&mut h.tip, 60);
        clip(&mut h.words, 40);
        clip(&mut h.starts, 40);
    }
    Ok(())
}

/// What's in its console when it wants to write with nobody having pressed anything. (It was left out without a word, and whoever made it looked for the fault in it.)
pub const UNASKED: &str = "pyr.say wasn't sent: a plugin writes only right after you've pressed something in it, or typed a command of its.";

/// Leaves out what a script gives back that it doesn't say it uses, whatever it's asked for. (`op`: what it was asked. It may
/// write only as something's pressed or typed for it.)
fn keep_to(r: &mut Response, uses: &[String], op: &str) {
    let has = |u: &str| uses.iter().any(|x| x == u);
    if let Some(i) = &mut r.info {
        i.commands.retain(|_| has("commands"));
        i.buttons.retain(|_| has("button"));
        i.menus.retain(|_| has("menu"));
        i.panels.retain(|_| has("panel"));
        i.on.retain(|o| match o.as_str() {
            "ping" => has("pings"),
            "message" => has("messages"),
            _ => true,
        });
    }
    let pressed = matches!(op, "command" | "button" | "menu" | "event");
    if !(pressed && has("chat") || op == "command" && has("commands")) {
        if r.say.take().is_some_and(|s| !s.trim().is_empty()) && !pressed {
            r.log.push(LogLine { kind: "warn".into(), text: UNASKED.into() });
        }
        r.react = Vec::new();
    }
    if !has("pings") {
        (r.pings, r.hold) = (Vec::new(), false);
    }
    if !has("saves") {
        r.store = None;
    }
}

/// Keeps what a script asks for within bounds.
fn tidy_asks(r: &mut Response) {
    r.react.truncate(10);
    r.react.iter_mut().for_each(|e| clip(e, 16));
    r.toasts.truncate(3);
    r.toasts.iter_mut().for_each(|t| clip(t, 200));
    r.pings.truncate(3);
    r.pings.iter_mut().for_each(|p| clip(&mut p.text, 300));
    r.timers.truncate(20);
    r.timers.iter_mut().for_each(|t| {
        clip(&mut t.id, 32);
        if serde_json::to_string(&t.carry).is_ok_and(|s| s.len() > 4000) {
            t.carry = Value::Null;
        }
    });
    r.cancel.truncate(50);
    r.log.truncate(200);
    r.log.iter_mut().for_each(|l| clip(&mut l.text, 2000));
}

impl Running {
    /// One call: the request (with where it's used, its data and fresh random bits) in, the
    /// answer out.
    fn call(&mut self, request: &Request, place: &Place, then: Option<i64>) -> Result<Response, String> {
        self.asked(request.json(), place, then)
    }

    fn asked(&mut self, mut msg: Value, place: &Place, then: Option<i64>) -> Result<Response, String> {
        let seed = u64::from_le_bytes(pyr_proto::crypto::random_bytes::<8>());
        msg["ctx"] = json!({
            "store": self.data,
            "seed": seed,
            "now_ms": then.unwrap_or_else(pyr_proto::now_ms),
            "zones": if self.script.is_some() { self.zones.clone().unwrap_or_else(zones) } else { Value::Null },
            "me": place.me,
            "server": place.server,
            "channel": place.channel,
        });
        let input = serde_json::to_vec(&msg).map_err(|e| e.to_string())?;
        self.store.set_fuel(FUEL).map_err(|e| e.to_string())?;
        let trap = |e: wasmi::Error| {
            let s = e.to_string();
            if s.contains("fuel") { "it took too long, so it was stopped".to_string() } else { format!("it crashed ({s})") }
        };
        let ptr = self.alloc.call(&mut self.store, input.len() as i32).map_err(trap)?;
        self.memory.write(&mut self.store, ptr as u32 as usize, &input).map_err(|_| "it gave Pyr memory it doesn't have".to_string())?;
        let packed = if self.script.is_some() { self.by_the_clock((ptr, input.len() as i32)).map_err(trap)? } else { self.call.call(&mut self.store, (ptr, input.len() as i32)).map_err(trap)? };
        let (rptr, rlen) = (((packed as u64) >> 32) as usize, (packed as u64 & 0xffff_ffff) as usize);
        if rlen > RESPONSE_MAX {
            return Err("its answer was too big".into());
        }
        let mut out = vec![0u8; rlen];
        self.memory.read(&self.store, rptr, &mut out).map_err(|_| "its answer wasn't in its memory".to_string())?;
        let _ = self.free.call(&mut self.store, (rptr as i32, rlen as i32));
        let mut r: Response = serde_json::from_slice(&out).map_err(|e| format!("Pyr couldn't read its answer: {e}"))?;
        if let Some(s) = &mut r.say {
            clip(s, SAY_MAX);
        }
        if let Some(e) = &mut r.error {
            clip(e, 300);
        }
        if let Some(p) = &mut r.panel {
            tidy_panel(p);
        }
        tidy_asks(&mut r);
        if let Some(uses) = &self.script {
            keep_to(&mut r, uses, msg["op"].as_str().unwrap_or_default());
        }
        if let Some(i) = &mut r.info {
            tidy_info(i)?;
        }
        if let Some(new) = r.store.take() {
            let bytes = serde_json::to_vec(&new).unwrap_or_default();
            if bytes.len() > STORE_MAX {
                r.error.get_or_insert_with(|| format!("its data grew past {} KB, so it wasn't kept", STORE_MAX >> 10));
            } else {
                (self.data, self.unwritten) = (new, Some(bytes));
            }
        }
        // (Not what it saves as it starts, till it's said what it is after that: one that had emptied a list and then fell over was no version of it, and the one before went on with
        // what that had left. An outside reader, Dec 26.)
        if msg["op"] != "start" {
            self.put();
        }
        Ok(r)
    }

    /// Puts what it's saved on the disk, unless nobody's to have that any more. (Where it can't be, it goes with what it saves next.)
    fn put(&mut self) {
        let Some((Keeps { at, held }, bytes)) = self.keeps.as_ref().zip(self.unwritten.take()) else { return };
        let (tmp, began) = (at.with_extension("json.tmp"), Instant::now());
        loop {
            let r = {
                // (While it's being written nobody can say that it's not to be: once they have, nothing more comes.)
                let held = held.lock();
                if *held {
                    return;
                }
                at.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&tmp, &bytes)).and_then(|()| std::fs::rename(&tmp, at))
            };
            match r {
                Ok(()) => return,
                // (Whoever's looking it over has it open. Nobody's kept waiting for that but whoever asked it something.)
                Err(e) if pyr_engine::studio::elsewhere(&e) && began.elapsed() < Duration::from_secs(2) => std::thread::sleep(Duration::from_millis(40)),
                Err(e) => {
                    tracing::warn!("what {} is to have couldn't be written: {e}", at.display());
                    self.unwritten = Some(bytes);
                    return;
                }
            }
        }
    }
}

impl Running {
    /// A script's call, a slice at a time, till it's done or has taken too long.
    fn by_the_clock(&mut self, args: (i32, i32)) -> Result<i64, wasmi::Error> {
        let (t, began) = (Instant::now(), own_time());
        self.store.set_fuel(SLICE)?;
        let mut now = self.call.call_resumable(&mut self.store, args)?;
        loop {
            now = match now {
                TypedResumableCall::Finished(r) => return Ok(r),
                TypedResumableCall::OutOfFuel(more) if own_time().saturating_sub(began) < LONGEST && t.elapsed() < LONGEST_WAITED => {
                    self.store.set_fuel(SLICE.max(more.required_fuel()))?;
                    more.resume(&mut self.store)?
                }
                // (There's nothing outside for it to have called.)
                _ => return Err(wasmi::Error::new("out of fuel")),
            };
        }
    }
}

impl AddOn {
    /// Starts an add-on on a thread of its own and asks what it is. `data_path`: where its data
    /// is kept (`None`: nowhere, for one being tried out).
    pub fn load(id: &str, bytes: Vec<u8>, data_path: Option<PathBuf>, repaint: Arc<dyn Fn() + Send + Sync>) -> Result<AddOn, String> {
        AddOn::run(id, Code::Module(bytes), data_path, repaint)
    }

    /// (`load`, for a script too.)
    pub fn run(id: &str, code: Code, data_path: Option<PathBuf>, repaint: Arc<dyn Fn() + Send + Sync>) -> Result<AddOn, String> {
        AddOn::run_till_held(id, code, data_path, Arc::default(), repaint)
    }

    /// The same, where somebody has it in hand already that it's to keep nothing more (`hold`): also while it starts, which may take a while.
    pub fn run_till_held(id: &str, code: Code, data_path: Option<PathBuf>, held: Arc<Mutex<bool>>, repaint: Arc<dyn Fn() + Send + Sync>) -> Result<AddOn, String> {
        let (jobs, rx) = mpsc::channel::<Job>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
        // Why it stopped, once it has (it answers nothing after that).
        let stop: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        let first: Arc<Mutex<Option<Response>>> = Arc::default();
        let its_first = first.clone();
        let keeps = data_path.map(|at| Keeps { at, held: held.clone() });
        std::thread::Builder::new()
            .name(format!("pyr-addon-{id}"))
            .stack_size(8 << 20)
            .spawn(move || {
                let mut running = match begin(&code, keeps.clone()) {
                    Ok(mut r) => {
                        *its_first.lock() = r.first.take();
                        let _ = ready_tx.send(Ok(()));
                        r
                    }
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                // (A module's bytes aren't wanted any more; a script may be started again.)
                let code = Some(code).filter(|c| matches!(c, Code::Script { .. }));
                let mut fell: Vec<Instant> = Vec::new();
                while let Ok(job) = rx.recv() {
                    if let Some(why) = stop.lock().clone() {
                        let _ = job.reply.send(Err(why));
                        continue;
                    }
                    let r = running.call(&job.request, &job.place, job.then);
                    if let Err(e) = &r {
                        // Whatever it was in the middle of may be broken now: stop it. (A script starts again from what it
                        // was and what it had saved, unless it keeps falling over.)
                        fell.retain(|t| t.elapsed() < Duration::from_secs(60));
                        fell.push(Instant::now());
                        let anew = code.as_ref().filter(|_| fell.len() <= AGAIN).and_then(|c| begin(c, keeps.clone()).ok());
                        tracing::warn!("add-on {}: {e}", if anew.is_some() { "started again" } else { "stopped" });
                        match anew {
                            Some(mut a) => {
                                *its_first.lock() = a.first.take();
                                running = a;
                            }
                            None => *stop.lock() = Some(e.clone()),
                        }
                    }
                    let _ = job.reply.send(r);
                    repaint();
                }
            })
            .map_err(|e| e.to_string())?;
        ready_rx.recv_timeout(Duration::from_secs(20)).map_err(|_| "the add-on didn't start in time".to_string())??;
        let mut addon = AddOn { info: AddonInfo::default(), jobs, first, held };
        let info = addon
            .ask(Request::Info, Place::default())
            .recv_timeout(Duration::from_secs(20))
            .map_err(|_| "the add-on didn't answer".to_string())??;
        addon.info = info.info.ok_or("the add-on didn't say what it is")?;
        Ok(addon)
    }

    /// Asks it something; the answer comes on the returned channel (and the window repaints).
    pub fn ask(&self, request: Request, place: Place) -> Reply {
        self.ask_then(request, place, None)
    }

    /// The same, as if it were then (ms since 1970).
    pub fn ask_then(&self, request: Request, place: Place, then: Option<i64>) -> Reply {
        let (reply, rx) = mpsc::channel();
        if self.jobs.send(Job { request, place, then, reply: reply.clone() }).is_err() {
            let _ = reply.send(Err("the add-on isn't running".into()));
        }
        rx
    }

    /// What a script asked for as it started, to whoever asks for that first: nobody had asked it anything, so it's nobody's answer. (Its timers, its pings and
    /// what it wrote in its console then were dropped.)
    pub fn first(&self) -> Option<Response> {
        self.first.lock().take()
    }

    /// Nothing it saves is kept from now on, whatever it's still at: what's on the disk is somebody else's to change.
    pub fn hold(&self) {
        *self.held.lock() = true;
    }

    pub fn is_held(&self) -> bool {
        *self.held.lock()
    }

    pub fn has_command(&self, name: &str) -> bool {
        self.info.commands.iter().any(|c| c.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dice() -> Vec<u8> {
        // Built from plugins/dice (see the fixture's README).
        std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/dice.wasm")).unwrap()
    }

    fn wait(rx: Reply) -> Result<Response, String> {
        rx.recv_timeout(Duration::from_secs(30)).unwrap()
    }

    #[test]
    fn dice_rolls_and_keeps_its_data() {
        let dir = super::super::library::temp_dir("addon");
        let data = dir.join("data/dice.json");
        let a = AddOn::load("dice", dice(), Some(data.clone()), Arc::new(|| {})).unwrap();
        assert_eq!(a.info.name, "Dice");
        assert!(a.has_command("roll"));
        let place = Place { me: "Rae".into(), server: "Camp".into(), channel: "General".into() };
        let r = wait(a.ask(Request::Command { name: "roll".into(), args: "2d6+1".into() }, place.clone())).unwrap();
        let say = r.say.unwrap();
        assert!(say.starts_with("🎲 2d6+1: "), "{say}");
        // Its data (the last rolls) is kept on disk.
        let kept: Value = serde_json::from_slice(&std::fs::read(&data).unwrap()).unwrap();
        assert_eq!(kept["last"][0], json!(say));
        let r = wait(a.ask(Request::Panel, place.clone())).unwrap();
        let shown = format!("{:?}", r.panel.unwrap());
        assert!(shown.contains("Button { id: \"d20\""), "{shown}");
        let r = wait(a.ask(Request::Command { name: "roll".into(), args: "lots".into() }, place)).unwrap();
        assert!(r.say.is_none() && r.error.unwrap().contains("can't read"));
        // A new start picks its data up again.
        drop(a);
        let a = AddOn::load("dice", dice(), Some(data), Arc::new(|| {})).unwrap();
        let r = wait(a.ask(Request::Panel, Place::default())).unwrap();
        assert!(format!("{:?}", r.panel.unwrap()).contains("2d6+1"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn modules_that_reach_outside_or_run_away_are_stopped() {
        let wat = |src: &str| wat::parse_str(src).unwrap();
        // Asking for anything from outside: refused before it runs.
        let imports = wat(r#"(module (import "env" "open_file" (func)) (memory (export "memory") 1))"#);
        let err = AddOn::load("x", imports, None, Arc::new(|| {})).err().unwrap();
        assert!(err.contains("env::open_file"), "{err}");
        // Not made with the kit.
        let bare = wat(r#"(module (memory (export "memory") 1))"#);
        assert!(AddOn::load("x", bare, None, Arc::new(|| {})).err().unwrap().contains("isn't a Pyr add-on"));
        // Too much memory from the start.
        let huge = wat(r#"(module (memory (export "memory") 2000))"#);
        assert!(AddOn::load("x", huge, None, Arc::new(|| {})).is_err());
        // Loops forever when asked what it is: out of fuel, stopped (and doesn't hang Pyr).
        let spin = wat(
            r#"(module (memory (export "memory") 1)
                 (func (export "pyr_alloc") (param i32) (result i32) i32.const 16)
                 (func (export "pyr_free") (param i32 i32))
                 (func (export "pyr_call") (param i32 i32) (result i64) (loop br 0) i64.const 0))"#,
        );
        let started = std::time::Instant::now();
        let err = AddOn::load("spin", spin, None, Arc::new(|| {})).err().unwrap();
        assert!(err.contains("took too long"), "{err}");
        assert!(started.elapsed() < Duration::from_secs(20));
        // Claims an answer far outside its memory.
        let liar = wat(
            r#"(module (memory (export "memory") 1)
                 (func (export "pyr_alloc") (param i32) (result i32) i32.const 16)
                 (func (export "pyr_free") (param i32 i32))
                 (func (export "pyr_call") (param i32 i32) (result i64) i64.const 0x7fff000000000100))"#,
        );
        assert!(AddOn::load("liar", liar, None, Arc::new(|| {})).err().unwrap().contains("wasn't in its memory"));
    }

    #[test]
    fn what_add_ons_send_is_kept_in_bounds() {
        let mut p = Panel { widgets: (0..500).map(|i| Widget::Text { text: "x".repeat(i * 10), dim: false }).collect() };
        tidy_panel(&mut p);
        assert_eq!(p.widgets.len(), WIDGETS_MAX);
        assert!(p.widgets.iter().all(|w| matches!(w, Widget::Text { text, .. } if text.chars().count() <= 2000)));
        let mut i = AddonInfo { name: "Ok".into(), commands: vec![CommandInfo { name: "Roll Dice".into(), help: String::new() }], ..Default::default() };
        assert!(tidy_info(&mut i).is_err());
        let mut i = AddonInfo { name: "Ok".into(), commands: vec![CommandInfo { name: "/Roll".into(), help: "h".repeat(500) }], ..Default::default() };
        tidy_info(&mut i).unwrap();
        assert_eq!((i.commands[0].name.as_str(), i.commands[0].help.len()), ("roll", 120));
    }

    fn script(source: &str, data: Option<PathBuf>) -> Result<AddOn, String> {
        uses(source, data, &["commands", "button", "menu", "panel", "chat", "pings", "messages", "saves"])
    }

    fn uses(source: &str, data: Option<PathBuf>, uses: &[&str]) -> Result<AddOn, String> {
        AddOn::run("polls", Code::Script { name: "Polls".into(), file: "main.js".into(), source: source.into(), uses: uses.iter().map(|u| u.to_string()).collect() }, data, Arc::new(|| {}))
    }

    /// It does what it says it uses and nothing else: its maker's told as it starts, and what gets round that is left out.
    #[test]
    fn a_script_does_only_what_it_says_it_uses() {
        for (does, needs) in [
            ("pyr.command('a', '', () => 1)", "commands"),
            ("pyr.button('a', {}, () => 1)", "button"),
            ("pyr.menu('a', 'A', () => 1)", "menu"),
            ("pyr.panel('side', () => [])", "panel"),
            ("pyr.on('ping', () => 1)", "pings"),
            ("pyr.on('message', () => 1)", "messages"),
            ("pyr.saved.a = 1", "saves"),
            ("pyr.saved.a", "saves"),
            ("pyr.say('hi')", "chat"),
            ("pyr.ping('hi')", "pings"),
        ] {
            let e = uses(does, None, &[]).err().unwrap_or_default();
            assert!(e.contains(&format!("needs \"{needs}\" in plugin.json's uses")) && e.contains("main.js:1"), "{does}: {e:?}");
            assert!(uses(does, None, &[needs]).is_ok(), "{does}");
        }
        // (By way of what it's given back: only what it says, and it writes only as something's pressed.)
        let all = || Response {
            info: Some(AddonInfo { name: "P".into(), commands: vec![CommandInfo::default()], buttons: vec![Handle::default()], menus: vec![Handle::default()], panels: vec!["side".into()], on: vec!["ping".into(), "message".into(), "post".into()], ..Default::default() }),
            say: Some("hi".into()),
            store: Some(json!({})),
            pings: vec![PingOut::default()],
            hold: true,
            ..Default::default()
        };
        let kept = |uses: &[&str], op: &str| {
            let mut r = all();
            keep_to(&mut r, &uses.iter().map(|u| u.to_string()).collect::<Vec<_>>(), op);
            r
        };
        let r = kept(&[], "button");
        let i = r.info.unwrap();
        assert!(i.commands.is_empty() && i.buttons.is_empty() && i.menus.is_empty() && i.panels.is_empty() && i.on == ["post"], "{i:?}");
        assert!(r.say.is_none() && r.store.is_none() && r.pings.is_empty() && !r.hold);
        assert!(kept(&["chat"], "button").say.is_some() && kept(&["commands"], "command").say.is_some());
        for op in ["timer", "ping", "message", "panel", "info", "start"] {
            assert!(kept(&["chat", "commands"], op).say.is_none(), "it wrote by itself at {op}");
        }
        assert!(kept(&["commands"], "button").say.is_none());
    }

    /// The engine there is has `prelude.js` in it as that is here: it's built apart (`script/build.sh`), and a change to the one without the other did nothing.
    #[test]
    fn the_engine_has_the_words_that_are_here() {
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(RUNNER), &mut bytes).unwrap();
        let ours = include_bytes!("script/prelude.js");
        assert!(bytes.windows(ours.len()).any(|w| w == ours), "prelude.js has changed: run script/build.sh");
    }

    /// A plugin's script says what it adds, answers what it's asked, and keeps what it saves.
    #[test]
    fn a_script_answers_as_an_add_on_does() {
        let dir = super::super::library::temp_dir("script");
        let data = dir.join("data/polls.json");
        let source = r#"
            pyr.command('roll', 'Rolls', args => { pyr.saved.rolls = (pyr.saved.rolls || 0) + 1; console.log('rolled', args); return `🎲 ${args} for ${pyr.me.name} in ${pyr.channel}` });
            pyr.button('poll', { icon: 'poll', tip: 'Start a poll' }, () => [pyr.heading('New poll'), pyr.input('q', 'Ask'), pyr.choice('days', ['Friday', 'Saturday'], 'Friday'), pyr.toggle('many', 'More than one', true), pyr.action('post', 'Post it')]);
            pyr.on('post', (_, all) => { pyr.say(`**${all.q}** ${all.days} ${all.many}`); pyr.close() });
            pyr.menu('later', 'Remind me later', m => { pyr.after(60, 'due', { id: m.id }); pyr.toast('In a minute') });
            pyr.menu('board', 'Put it on my board', () => {}, { starts: '📅' });
            pyr.on('due', c => pyr.ping(`It's time: ${c.id}`));
            pyr.on('ping', p => { if (!p.mention) pyr.hold() });
            pyr.panel('side', async () => { await null; return [pyr.bar('Friday', 7, 10), pyr.dim(`${pyr.saved.rolls || 0} rolls`)] });
            console.log('ready'); pyr.after(60, 'tick'); pyr.say('hello');
        "#;
        let a = script(source, Some(data.clone())).unwrap();
        let first = a.first().unwrap();
        assert_eq!((first.log[0].text.as_str(), first.timers[0].id.as_str(), first.say.is_none()), ("ready", "tick", true), "what it asked for as it started");
        assert!(a.first().is_none(), "once");
        assert_eq!((a.info.name.as_str(), a.info.commands[0].name.as_str(), a.info.buttons[0].tip.as_str(), a.info.menus[0].words.as_str(), a.info.panels.as_slice()), ("Polls", "roll", "Start a poll", "Remind me later", &["side".to_string()][..]));
        let for_these = |m: &str| a.info.menus.iter().filter(|h| h.is_for(m)).map(|h| h.id.as_str()).collect::<Vec<_>>().join(" ");
        assert_eq!((for_these("hi").as_str(), for_these("📅 **Game night**").as_str()), ("later", "later board"), "a line may be for some messages alone");
        let place = Place { me: "Rae".into(), server: "Camp".into(), channel: "General".into() };
        let r = wait(a.ask(Request::Command { name: "roll".into(), args: "2d6".into() }, place.clone())).unwrap();
        assert_eq!((r.say.as_deref(), r.log[0].text.as_str()), (Some("🎲 2d6 for Rae in General"), "rolled 2d6"));
        assert_eq!(serde_json::from_slice::<Value>(&std::fs::read(&data).unwrap()).unwrap(), json!({ "rolls": 1 }));
        let w = wait(a.ask(Request::Button { id: "poll".into() }, place.clone())).unwrap().panel.unwrap().widgets;
        assert!(matches!(&w[2], Widget::Choice { among, value, .. } if among.len() == 2 && value == "Friday") && matches!(&w[3], Widget::Toggle { on: true, .. }), "{w:?}");
        let r = wait(a.ask(Request::Did { id: "post".into(), value: Value::Null, values: json!({ "q": "Game night?", "days": "Saturday", "many": false }) }, place.clone())).unwrap();
        assert_eq!((r.say.as_deref(), r.close), (Some("**Game night?** Saturday false"), true));
        let r = wait(a.ask(Request::Menu { id: "later".into(), message: json!({ "id": 7, "from": "Mag", "text": "hi" }) }, place.clone())).unwrap();
        assert_eq!((r.timers[0].id.as_str(), &r.timers[0].carry, r.toasts.as_slice()), ("due", &json!({ "id": 7 }), &["In a minute".to_string()][..]));
        assert!((r.timers[0].at - pyr_proto::now_ms() - 60_000).abs() < 5_000);
        assert_eq!(wait(a.ask(Request::Timer { id: "due".into(), carry: json!({ "id": 7 }) }, place.clone())).unwrap().pings[0].text, "It's time: 7");
        assert!(wait(a.ask(Request::Ping { ping: json!({ "from": "Gonz", "mention": false }) }, place.clone())).unwrap().hold);
        assert!(!wait(a.ask(Request::Ping { ping: json!({ "from": "Gonz", "mention": true }) }, place.clone())).unwrap().hold);
        let w = wait(a.ask(Request::PanelAt { at: "side".into() }, place)).unwrap().panel.unwrap().widgets;
        assert_eq!(w, [Widget::Bar { label: "Friday".into(), value: 7.0, most: 10.0 }, Widget::Text { text: "1 rolls".into(), dim: true }]);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The time of day in a script is this PC's, summer and winter.
    #[test]
    fn a_script_knows_the_time_of_day_here() {
        // New York's: an hour less ahead from the second Sunday in March (2027: the 14th, 2 in the morning) to November's first.
        let (spring, autumn) = (1_805_007_600i64, 1_825_567_200i64);
        let york = |t: i64| if (spring..autumn).contains(&t) { -240 } else { -300 };
        let v = changes(york, 1_798_100_000);
        assert_eq!(v, json!([[1_798_100_000 - 53 * 7 * 86_400, -300], [spring, -240], [autumn, -300]]));
        let code = Code::Script { name: "T".into(), file: "main.js".into(), source: "pyr.command('t', '', s => { const d = new Date(Number(s) * 1000); return `${d.getDate()}. ${d.getHours()}:${d.getMinutes()} ${d.getTimezoneOffset()}` })".into(), uses: vec!["commands".into()] };
        let mut r = begin(&code, None).unwrap();
        r.zones = Some(v);
        for (t, want) in [(spring - 60, "14. 1:59 300"), (spring, "14. 3:0 240"), (autumn - 60, "7. 1:59 240"), (autumn, "7. 1:0 300")] {
            let a = r.call(&Request::Command { name: "t".into(), args: t.to_string() }, &Place::default(), None).unwrap();
            assert_eq!(a.say.as_deref(), Some(want), "{:?}", a.error);
        }
        // And this PC's own, as the rest of Pyr has it.
        r.zones = None;
        for t in [1_798_100_000i64, 1_811_000_000] {
            let a = r.call(&Request::Command { name: "t".into(), args: t.to_string() }, &Place::default(), None).unwrap().say.unwrap();
            let here = chrono::TimeZone::timestamp_opt(&chrono::Local, t, 0).unwrap();
            assert!(a.contains(&chrono::DateTime::format(&here, "%-H:").to_string()), "{a} isn't {here}");
        }
    }

    /// All a plugin has saved can be put in at once, as an app's can; what isn't an object isn't taken; and once it's held nothing more goes to the disk.
    #[test]
    fn all_thats_saved_is_put_in_at_once() {
        let dir = super::super::library::temp_dir("all-saved");
        let at = dir.join("a.json");
        let a = script("pyr.saved = { items: [pyr.saved.was || 'nothing'] }\npyr.command('more', '', () => { pyr.saved.items.push(2); pyr.saved = pyr.saved; return JSON.stringify(pyr.saved) })\npyr.command('list', '', () => { pyr.saved = [1] })\npyr.command('none', '', () => { pyr.saved = null; return JSON.stringify(pyr.saved) })", Some(at.clone())).unwrap();
        let does = |name: &str| wait(a.ask(Request::Command { name: name.into(), args: String::new() }, Place::default())).unwrap();
        let has = || std::fs::read_to_string(&at).unwrap();
        assert_eq!((does("more").say.as_deref(), has().as_str()), (Some(r#"{"items":["nothing",2]}"#), r#"{"items":["nothing",2]}"#));
        assert!(does("list").error.unwrap().contains("a list goes in it under a name"));
        a.hold();
        assert_eq!((does("none").say.as_deref(), has().as_str()), (Some("{}"), r#"{"items":["nothing",2]}"#));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// What's wrong with a script is said, with where in it; and one that crashes or never ends is stopped in good time and
    /// goes on after that, with what it had saved.
    #[test]
    fn a_script_that_goes_wrong_starts_again() {
        let e = |s: &str| script(s, None).err().unwrap();
        assert!(e("let a = 1\nlet b = ;").contains("main.js:2"), "{}", e("let a = 1\nlet b = ;"));
        assert!(e("pyr.nothing()").contains("not a function") && e("pyr.command('No Good', '', () => 1)").contains("isn't a name"));
        assert!(e("fetch('https://a.org')").contains("fetch") && e("require('fs')").contains("require") && e("document.cookie").contains("document"));
        let dir = super::super::library::temp_dir("script-again");
        let a = script("pyr.command('spin', '', () => { for (;;) {} }); pyr.command('eat', '', () => { const v = []; for (;;) v.push(new Uint8Array(4e6).fill(1)) }); pyr.command('n', '', () => String(pyr.saved.n = (pyr.saved.n || 0) + 1)); pyr.command('deep', '', () => { const f = () => f() + 1; return f() })", Some(dir.join("a.json"))).unwrap();
        let does = |name: &str| wait(a.ask(Request::Command { name: name.into(), args: String::new() }, Place::default()));
        assert_eq!(does("n").unwrap().say.as_deref(), Some("1"));
        let t = Instant::now();
        assert!(does("spin").unwrap_err().contains("took too long"));
        assert!(t.elapsed() < Duration::from_secs(9), "{:?}", t.elapsed());
        assert_eq!(does("n").unwrap().say.as_deref(), Some("2"), "it didn't go on");
        // (Too much memory, or too deep: that's an error in the script, not the end of it.)
        assert!(does("eat").unwrap().error.is_some() && does("deep").unwrap().error.unwrap().contains("stack"));
        assert_eq!(does("n").unwrap().say.as_deref(), Some("3"));
        // One that keeps falling over is left alone.
        for _ in 0..AGAIN {
            assert!(does("spin").is_err());
        }
        assert!(does("n").unwrap_err().contains("took too long"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
