//! An app made in the Studio, running inside Pyr (0.17.0): its page (`webview`), what it's told of who's there, what it asks
//! for, and what it keeps. The same from the Library as from the Studio, where whoever's making it sees what goes wrong too.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, CornerRadius, PointerButton, Pos2, Rect, Sense, Vec2, pos2, vec2};
use pyr_engine::studio::door::{Picture, Ran};
use pyr_proto::made::{self, Manifest};
use serde::Serialize;
use serde_json::{Value, json};

use super::disk::Disk;
use super::last;
use crate::theme;
use crate::webview::keys::{Keys, named};
use crate::webview::{App, Do, Mouse, Said, Size, Web};

/// What it sees as `pyr`.
const BRIDGE: &str = include_str!("page.js");
/// Its picture has this many pixels at most, however big the window is.
const MOST: f32 = 2560.0 * 1440.0;
/// Its size is another once it's stayed so for this long.
const SETTLED: Duration = Duration::from_millis(120);
/// What it says that's kept for whoever's making it.
const LINES: usize = 200;
/// It may write as the person so long after they've pressed something in it, once for each press, and so often. (Any key bought five seconds of it: a game played
/// with the keyboard could write in their name all evening. An outside reader, Dec 25.)
const PRESSED: Duration = Duration::from_secs(5);
const EACH_SAY: Duration = Duration::from_secs(2);
/// What it saves goes to the disk so often at most: a busy disk is heard in a call.
const EACH_SAVE: Duration = Duration::from_millis(1500);
/// The longest link that's opened, in letters.
const A_LINK: usize = 2_000;
/// How long one that's been asked to begin again has for it, before it's taken for stuck.
const STUCK: Duration = Duration::from_secs(8);
/// It has something said in Pyr's corner, or a link opened, so often at most.
const EACH_NOTE: Duration = Duration::from_secs(1);
/// What was asked of it to copy is copied if it comes this soon.
const COPIES: Duration = Duration::from_secs(1);
/// The most of a line it writes that's kept.
const A_LINE: usize = 2000;
/// What it may send to the others, in a second.
const A_SECOND: usize = 20;

/// Someone in the call, or with the app open too.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Person {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub talking: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub host: bool,
}

/// How things are around it.
#[derive(Clone, Debug, PartialEq)]
pub struct Around {
    pub me: Person,
    pub call: Vec<Person>,
    /// The skin's colors, by the names a skin has for them.
    pub theme: Vec<(&'static str, String)>,
}

/// What it asked for that's the window's to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Asked {
    /// Written in the open channel as the person, who has just done something in it.
    Say(String),
    Toast(String),
    /// Something Pyr has to say itself (what went wrong with a file, in the Studio).
    Pyrs(String),
    /// The same, of something that went well.
    Done(String),
    /// To the others who have it open (or to one of them).
    Together { data: String, to: Option<String> },
    Copy(String),
    /// A link of its, elsewhere.
    Link(String),
}

pub struct Running {
    /// Which time it was opened (see `bridge`), and when its page said it was there, lately.
    start: String,
    readies: VecDeque<Instant>,
    /// How much of what's gone wrong and of what it's written an AI has been told; when the person last did something in it; and how big it really is, while it's tried in
    /// another size.
    told: (usize, usize),
    by_hand: Option<Instant>,
    /// They've done something in it (since that was last asked: `been_used`).
    used: bool,
    /// What its page has been asked for an AI (how many times by now), and what it's said to that: what's under a place, and what it reads with how many sounds it's begun.
    questions: u64,
    under: Option<(u64, String, Option<(f64, f64)>)>,
    read: Option<(u64, String, u32)>,
    really: Option<Size>,
    /// What's to be said about how it began.
    words: Option<Asked>,
    pub manifest: Manifest,
    web: Web,
    size: Size,
    next: Option<(Size, Instant)>,
    around: Around,
    /// Who has it open too, me first (`together`).
    people: Vec<Person>,
    /// Where its saves are (none: they go with it), and what they are now.
    saves: Option<PathBuf>,
    saved: Value,
    /// What of it isn't on the disk yet, and when that last went there.
    unwritten: Option<String>,
    wrote: Option<Instant>,
    /// Nothing more of it is to go there (`hold`).
    let_go: Arc<AtomicBool>,
    disk: Disk,
    /// The mouse on it, in its own pixels, and what's held.
    at: Option<(i32, i32)>,
    held: bool,
    last_down: Option<(Instant, (i32, i32), bool)>,
    keys: Keys,
    /// It has the keyboard.
    pub typing: bool,
    /// The pass of the window's its own page was last shown in.
    page: Option<u64>,
    /// The person did something in it last.
    did: Option<Instant>,
    /// They pressed something in it (with the mouse, or Enter), and it hasn't written anything for that yet.
    pays: Option<Instant>,
    said: Option<Instant>,
    noted: Option<Instant>,
    linked: Option<Instant>,
    sent: VecDeque<Instant>,
    /// They pressed Ctrl+C (or X) in it, and what's to be copied hasn't come yet.
    copies: Option<Instant>,
    /// It has said it's there. What it's told before that waits for it, in order.
    pub ready: bool,
    waiting: Vec<String>,
    /// Which page of its that is; and that one has gone, by itself, for another (or the same again).
    here: String,
    left: bool,
    /// It was asked to begin again, of the page it was at. (One that's stuck never hears that.)
    asked_again: bool,
    /// It's been seen: as it begins again its last picture stays till there's another. (Each thing that was written blinked.)
    seen: bool,
    began: Instant,
    /// It's over, and why.
    pub over: Option<String>,
    pub errors: Vec<String>,
    pub log: Vec<String>,
    watched: bool,
    looked_at: bool,
    kept: bool,
    /// It's to make no sound (a pretend friend's: the person's own makes the same beside it); and its page is laid out in no less than this, however small it's shown.
    quiet: bool,
    least: Vec2,
}

/// The colors a page has, by the names it has for them.
pub fn colors() -> Vec<(&'static str, String)> {
    let hex = |c: Color32| format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b());
    let light = |c: Color32| 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32 > 150.0;
    vec![
        ("main", hex(theme::MAIN())),
        ("side", hex(theme::SIDE())),
        ("card", hex(theme::ELEV())),
        ("card_over", hex(theme::ELEV2())),
        ("line", hex(theme::LINE())),
        ("text", hex(theme::TEXT())),
        ("body", hex(theme::BODY())),
        ("muted", hex(theme::MUTED())),
        ("ember", hex(theme::EMBER())),
        ("on_ember", if light(theme::EMBER()) { "#14100e".into() } else { "#ffffff".into() }),
        ("good", hex(theme::ONLINE())),
        ("bad", hex(theme::LIVE())),
    ]
}

fn people(v: &[Person]) -> Value {
    serde_json::to_value(v).unwrap_or_default()
}

fn theme_of(t: &[(&'static str, String)]) -> Value {
    Value::Object(t.iter().map(|(k, v)| (k.to_string(), json!(v))).collect())
}

/// A picture of a page as a file.
pub fn png([w, h]: [u32; 2], pixels: &[u8]) -> Option<Picture> {
    let img = image::RgbaImage::from_raw(w, h, pixels.to_vec())?;
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(img).to_rgb8().write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).ok()?;
    Some(Picture { png, w, h, at: 0, of: String::new(), scale: 1.0 })
}

/// One more, and the oldest gone if there are too many: the last ones are those somebody wants to know. (`told`: how many of them somebody knows.) A game that writes a line for
/// each picture had used all there were in a few seconds.
fn kept(v: &mut Vec<String>, more: String, told: &mut usize) {
    if v.len() >= LINES {
        v.remove(0);
        *told = told.saturating_sub(1);
    }
    v.push(more);
}

/// Writes what it's saved.
fn put(at: &std::path::Path, data: &str) {
    let tmp = at.with_extension("new");
    let put = at.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| pyr_engine::studio::held(|| std::fs::write(&tmp, data).and_then(|()| std::fs::rename(&tmp, at))));
    if let Err(e) = put {
        tracing::warn!("an app's saves couldn't be written: {e}");
    }
}

/// What one that's been held had yet to put on the disk.
pub struct Left {
    at: PathBuf,
    data: String,
}

impl Left {
    /// (On whichever thread may wait for that.)
    pub fn put(self) {
        put(&self.at, &self.data);
        last::done(&self.at.to_string_lossy());
    }
}

/// What's been saved there (none: nothing has). What will never be read, by what's in it, is put by for whoever may want to look at it. (An error: it's there, and can't be read just
/// now. That isn't nothing: it'd be saved over.)
pub fn saved_at(at: &std::path::Path, fits: impl Fn(&Value) -> bool) -> std::io::Result<Option<Value>> {
    let Some(b) = pyr_engine::studio::there(at)? else { return Ok(None) };
    let had = serde_json::from_slice(&b).ok().filter(fits);
    if had.is_none() && !b.is_empty() {
        let _ = std::fs::rename(at, at.with_extension("unreadable"));
    }
    Ok(had)
}

/// Where what it saves is kept (none: nowhere), and what it had saved. (Read by whoever may wait for the disk, before it's started.)
pub struct Saves {
    pub at: Option<PathBuf>,
    pub had: Value,
    /// There's something there that it isn't to begin on, and why.
    left: Option<&'static str>,
}

impl Saves {
    /// Kept nowhere, with this to begin with.
    pub fn nowhere(had: Value) -> Saves {
        Saves { at: None, had, left: None }
    }

    /// (What's there and can't be read isn't taken for nothing: that was saved over it. Something else may have it open for a moment.)
    pub fn read(at: &std::path::Path) -> Saves {
        match saved_at(at, Value::is_object) {
            Ok(had) => Saves { at: Some(at.to_path_buf()), had: had.unwrap_or_else(|| json!({})), left: None },
            Err(e) => {
                tracing::warn!("what an app had saved can't be read: {e}");
                Saves::left("can't be read just now")
            }
        }
    }

    /// Left alone, and why: "What Tally had saved ...".
    pub fn left(why: &'static str) -> Saves {
        Saves { at: None, had: json!({}), left: Some(why) }
    }
}

/// What an app is, in a few letters: the same for the same files, and for no others.
pub fn digest(files: &[(String, Vec<u8>)]) -> String {
    let mut all: Vec<&(String, Vec<u8>)> = files.iter().collect();
    all.sort();
    let each: String = all.iter().map(|(p, b)| format!("{p} {}\n", pyr_proto::release::sha256_hex(b))).collect();
    pyr_proto::release::sha256_hex(each.as_bytes())[..32].to_string()
}

/// What one that isn't in the Library goes by to the others in a call ([`pyr_engine::Engine::play_open`]): the same for the same files alone, and starting
/// alike for whatever has the same name, so that who has another version of it open can be told. (What it's called stays here.)
pub fn goes_by(name: &str, files: &[(String, Vec<u8>)]) -> String {
    let name = pyr_proto::release::sha256_hex(format!("an app called {}", name.trim().to_lowercase()).as_bytes());
    format!("~{}@{}", &name[..12], digest(files))
}

/// Where something went wrong, by a line of the browser's, if that's in one of the app's own files: "game.js:12". (`before`: how many rows of a page are Pyr's, before its
/// own go on: the browser counts those too, and every error in a page was told a hundred rows too far down. One that's in those is Pyr's: the next line may say who asked.)
fn place(line: &str, before: u32) -> Option<String> {
    let line = line.trim().trim_end_matches(')');
    let at = line.rfind("app.pyr.gg/").map(|n| n + "app.pyr.gg/".len()).or_else(|| line.rfind("/its/").map(|n| n + "/its/".len()))?;
    let mut parts = line[at..].split(':');
    let (file, row) = (parts.next()?, parts.next().and_then(|r| r.parse::<u32>().ok()).unwrap_or(0));
    let file = file.split(['?', '#']).next().unwrap_or_default();
    let file = if file.is_empty() { "index.html" } else { file };
    let page = made::sort_of(file).is_some_and(|(_, mime)| mime.starts_with("text/html"));
    match row {
        0 => Some(file.to_string()),
        r if page && r <= before => None,
        r => Some(format!("{file}:{}", if page { r - before } else { r })),
    }
}

/// The first of these that's in one of the app's own files. (Of fifty: a page may say a million of them, and the window waits for this.)
fn first_place(lines: &str, before: u32) -> Option<String> {
    lines.lines().take(50).find_map(|l| place(l, before))
}

/// The script before anything of its own, that knows how things are.
/// (`start`: which time it was opened. What a page has kept in its tab since is this one's, and no other's: also when it's begun again, by itself, by "Start it again", or with
/// what's been written in it. It has what was saved in the last moment, which hadn't been said yet: that was lost.)
fn bridge(m: &Manifest, around: &Around, with: &[Person], saved: &Value, start: &str) -> String {
    let first = json!({
        "start": start,
        "uses": m.uses, "me": around.me, "theme": theme_of(&around.theme), "saved": if m.uses("saves") { saved.clone() } else { json!({}) },
        "call": if m.uses("call") { people(&around.call) } else { json!([]) },
        "people": if m.uses("together") { people(with) } else { json!([]) },
    });
    // (Nothing in it can end the script it's written into.)
    let first = first.to_string().replace('<', "\\u003c").replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029");
    // (Our own words first: somebody in the call may be called one of them.)
    BRIDGE.replace("{tell}", crate::webview::TELL).replace("{first}", &first)
}

/// What one opening of it goes by.
fn new_start() -> String {
    pyr_proto::crypto::random_bytes::<8>().iter().map(|b| format!("{b:02x}")).collect()
}

/// Its files as the page gets them.
fn made_of(files: &[(String, Vec<u8>)], m: &Manifest, around: &Around, with: &[Person], saved: &Value, start: &str) -> App {
    App {
        files: files.iter().filter_map(|(p, b)| made::sort_of(p).map(|(_, mime)| (p.clone(), (mime, b.clone())))).collect(),
        bridge: bridge(m, around, with, saved, start),
        sites: if m.uses("internet") { m.sites.iter().filter(|s| made::valid_site(s)).take(made::MAX_SITES).cloned().collect() } else { Vec::new() },
        sound: m.uses("sound"),
    }
}

/// The way from one place to the next, in steps a hand might take, the last one there.
pub fn between(from: (i32, i32), to: (i32, i32)) -> Vec<(i32, i32)> {
    let (dx, dy) = (f64::from(to.0) - f64::from(from.0), f64::from(to.1) - f64::from(from.1));
    // (A step's 16 pixels or so; and however far it is, it's there in no more than forty.)
    let n = (dx.hypot(dy) / 16.0).ceil().clamp(1.0, 40.0) as i32;
    (1..=n).map(|i| {
        let k = f64::from(i) / f64::from(n);
        ((f64::from(from.0) + dx * k).round() as i32, (f64::from(from.1) + dy * k).round() as i32)
    }).collect()
}

/// How big its page is in a picture `r` big, where a point is `scale` pixels. (`least`: with no room for that much it's as big as that, in the same shape, and its picture's shown
/// smaller. Not by how fine it's drawn: a browser on Linux keeps to what that was as it began.)
fn sized(r: Vec2, scale: f32, least: Vec2) -> Size {
    let r = r.max(Vec2::splat(1.0));
    let r = r * (least.x / r.x).max(least.y / r.y).max(1.0);
    let (w, h) = ((r.x * scale).round().max(2.0), (r.y * scale).round().max(2.0));
    let k = (MOST / (w * h)).sqrt().min(1.0);
    Size { w: (w * k).round() as u32, h: (h * k).round() as u32, scale: scale * k }
}

/// Without a sound, if that's how it's to be.
fn hushed(app: App, quiet: bool) -> App {
    App { sound: app.sound && !quiet, ..app }
}

impl Running {
    /// (`saves`: where they're kept, and what's there.)
    pub fn start(ctx: &egui::Context, files: &[(String, Vec<u8>)], manifest: Manifest, around: Around, saves: Saves, disk: Disk, r: Vec2) -> Running {
        Running::starts(ctx, files, manifest, around, saves, disk, (r, Vec2::ZERO), false)
    }

    /// As a pretend friend has it: without a sound, and nothing of it is kept. (`size`: how big it's shown, and what it's laid out in at the least.)
    pub fn quiet(ctx: &egui::Context, files: &[(String, Vec<u8>)], manifest: Manifest, around: Around, disk: Disk, size: (Vec2, Vec2)) -> Running {
        Running::starts(ctx, files, manifest, around, Saves::nowhere(json!({})), disk, size, true)
    }

    #[allow(clippy::too_many_arguments)]
    fn starts(ctx: &egui::Context, files: &[(String, Vec<u8>)], manifest: Manifest, around: Around, saves: Saves, disk: Disk, (r, least): (Vec2, Vec2), quiet: bool) -> Running {
        let size = sized(r, ctx.pixels_per_point(), least);
        let (Saves { at: saves, had: saved, left: why }, name) = (saves, manifest.name.trim().to_string());
        let alone = vec![Person { host: true, ..around.me.clone() }];
        let start = new_start();
        let web = Web::app(ctx, hushed(made_of(files, &manifest, &around, &alone, &saved, &start), quiet), size);
        Running {
            start,
            readies: VecDeque::new(),
            told: (0, 0),
            by_hand: None,
            used: false,
            questions: 0,
            under: None,
            read: None,
            really: None,
            words: why.map(|why| Asked::Pyrs(format!("What {name} had saved {why}. It isn't touched, and what's done now isn't kept: close it, and open it again in a moment."))),
            manifest,
            web,
            size,
            next: None,
            around,
            people: alone,
            saves,
            saved,
            unwritten: None,
            wrote: None,
            let_go: Arc::default(),
            disk,
            at: None,
            held: false,
            last_down: None,
            keys: Keys::default(),
            typing: false,
            page: None,
            did: None,
            pays: None,
            said: None,
            noted: None,
            linked: None,
            sent: VecDeque::new(),
            copies: None,
            ready: false,
            waiting: Vec::new(),
            here: String::new(),
            left: false,
            asked_again: false,
            seen: false,
            began: Instant::now(),
            over: None,
            errors: Vec::new(),
            log: Vec::new(),
            watched: true,
            looked_at: false,
            kept: false,
            quiet,
            least,
        }
    }

    /// It's laid out in no less than this from now on, however small it's shown.
    pub fn at_least(&mut self, least: Vec2) {
        self.least = least;
    }

    /// From the start, with these files. (Its browser stays, if it can: that's a moment rather than a second. `with`: what it's to begin with, and not what it had saved
    /// by now.)
    pub fn anew(&mut self, ctx: &egui::Context, files: &[(String, Vec<u8>)], manifest: Manifest, with: Option<Value>) {
        if let Some(v) = with {
            // (What its page has kept in its tab isn't this one's either.)
            (self.saved, self.unwritten, self.start) = (v, None, new_start());
        }
        let app = hushed(made_of(files, &manifest, &self.around, &self.people, &self.saved, &self.start), self.quiet);
        self.begins();
        self.manifest = manifest;
        if self.over.take().is_some() || !self.web.anew(app) {
            let app = hushed(made_of(files, &self.manifest, &self.around, &self.people, &self.saved, &self.start), self.quiet);
            (self.web, self.seen, self.asked_again) = (Web::app(ctx, app, self.size), false, false);
        }
    }

    /// It begins, with how things are now: nothing's waiting for it, and nothing's gone wrong yet.
    fn begins(&mut self) {
        self.waiting.clear();
        (self.errors, self.log, self.ready, self.began, self.kept, self.told) = (Vec::new(), Vec::new(), false, Instant::now(), false, (0, 0));
        (self.left, self.asked_again, self.used) = (false, true, false);
    }

    /// One that's been asked to begin again and hasn't, for so long that it never heard it: a loop in it that never ends, say. It's given a page of its own then, in a
    /// browser of its own. (The old picture stayed, "Start it again" did nothing, and mending the loop mended nothing. An outside reader, Dec 26.)
    fn unstuck(&mut self) {
        if !self.asked_again || self.ready || self.over.is_some() || self.began.elapsed() < STUCK {
            return;
        }
        self.begins();
        self.asked_again = false;
        self.keep_error("It was stuck where it was, perhaps in a loop that never ends: it was started in a new page".into());
        let b = bridge(&self.manifest, &self.around, &self.people, &self.saved, &self.start);
        self.web.afresh(b, self.size);
    }

    /// From the start, as it is.
    pub fn from_the_start(&mut self, ctx: &egui::Context) {
        let b = bridge(&self.manifest, &self.around, &self.people, &self.saved, &self.start);
        self.begins();
        let ended = self.over.take().is_some();
        self.asked_again = !ended;
        self.web.restart(ctx, b, self.size, ended);
    }

    /// Whoever else has it open.
    pub fn others(&self) -> &[Person] {
        self.people.get(1..).unwrap_or_default()
    }

    /// Tells its page something. (One that isn't there yet is told once it is. On Windows it was said to nobody: whoever opened a game somebody was in already was alone
    /// in it, by what it knew. And no more of it is kept than a page could make sense of.)
    fn tell(&mut self, what: &str, v: &Value) {
        let line = format!("__pyr({}, {})", json!(what), v.to_string().replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029"));
        if self.ready {
            self.web.does(Do::Run(line));
        } else if self.waiting.len() < 500 {
            self.waiting.push(line);
        }
    }

    /// How things are around it now: it's told of what's changed, as far as it's its to know.
    pub fn around(&mut self, now: Around) {
        if self.around == now {
            return;
        }
        if self.manifest.uses("call") && now.call != self.around.call {
            self.tell("call", &people(&now.call));
        }
        if now.theme != self.around.theme {
            self.tell("theme", &theme_of(&now.theme));
        }
        self.around = now;
    }

    /// Who has it open too, now.
    pub fn with(&mut self, now: Vec<Person>) {
        if self.people != now {
            self.people = now;
            if self.manifest.uses("together") {
                self.tell("people", &people(&self.people));
            }
        }
    }

    /// Something another's sent it.
    pub fn heard(&mut self, data: &str, from: &Person) {
        if self.manifest.uses("together") {
            self.tell("heard", &json!({ "data": data, "from": from }));
        }
    }

    fn keep_error(&mut self, text: String) {
        let text: String = text.chars().take(A_LINE).collect();
        if self.errors.last() != Some(&text) {
            kept(&mut self.errors, text, &mut self.told.0);
        }
    }

    /// Whether its page has said it's there more often than one can be.
    fn too_often(&mut self) -> bool {
        self.readies.retain(|t| t.elapsed() < Duration::from_secs(5));
        if self.readies.len() >= 20 {
            return true;
        }
        self.readies.push_back(Instant::now());
        false
    }

    /// Whether it may have something said in Pyr's corner now: not one after another.
    fn may_note(&mut self) -> bool {
        let may = self.noted.is_none_or(|t| t.elapsed() > EACH_NOTE);
        if may {
            self.noted = Some(Instant::now());
        }
        may
    }

    /// A link of its, that leads elsewhere. (Only one they've pressed: a page that wants to be somewhere else by itself stays where it is. Not one after another, whatever
    /// it says in the corner. And none as long as a book: the box that asks has all of it in it.)
    fn link(&mut self, to: String) -> Option<Asked> {
        if to.len() > A_LINK {
            self.keep_error(format!("a link of {} letters isn't opened: {A_LINK} at most", to.len()));
            return None;
        }
        let may = self.did.is_some_and(|t| t.elapsed() < PRESSED) && self.linked.is_none_or(|t| t.elapsed() > EACH_NOTE);
        may.then(|| {
            self.linked = Some(Instant::now());
            Asked::Link(to)
        })
    }

    /// What it's said since: its saves are kept, what goes wrong is noted, and the rest is handed on. (Its page can say
    /// anything here, whatever its own `pyr` would have let it: what it may is looked at here.)
    pub fn step(&mut self) -> Vec<Asked> {
        let mut out: Vec<Asked> = self.words.take().into_iter().collect();
        for s in self.web.said() {
            match s {
                Said::Words(w) => {
                    let Ok(v) = serde_json::from_str::<Value>(&w) else { continue };
                    let word = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
                    match word("m").as_str() {
                        // (A page may say it's there as often as it likes. It's told how things are each time, and that's no more often than a page can load.)
                        "ready" if self.too_often() => {}
                        "ready" => {
                            // (The one it was at went by itself, and this one has the script as it was made when the app began: it's told how things are now.)
                            let again = std::mem::replace(&mut self.ready, true) || self.left;
                            (self.here, self.left, self.asked_again) = (word("page"), false, false);
                            self.web.does(Do::White);
                            if again {
                                let was = std::mem::take(&mut self.waiting);
                                self.how_things_are();
                                was.into_iter().for_each(|line| self.web.does(Do::Run(line)));
                            }
                            for line in std::mem::take(&mut self.waiting) {
                                self.web.does(Do::Run(line));
                            }
                        }
                        // (Which one that is, as one that's gone may be heard after the next has come.)
                        // (The next is on its way from now: it isn't one that's been at it since the app began.)
                        "gone" if self.ready && word("page") == self.here => (self.ready, self.left, self.began) = (false, true, Instant::now()),
                        "kept" => self.kept = true,
                        "error" => {
                            let (text, wher) = (word("text"), word("where"));
                            // (Where it went wrong, in the app's own files. In the first lines of it: a page may say this itself, and a million of them held the window up.)
                            let wher = first_place(&wher, self.web.rows_before()).unwrap_or_default();
                            self.keep_error(if wher.is_empty() { text } else { format!("{text} ({wher})") });
                        }
                        // (For whoever asked it that, and no other: a page may say anything here.)
                        "at" if v.get("n").and_then(Value::as_u64) == Some(self.questions) => {
                            let at = |k: &str| v.get(k).and_then(Value::as_f64).filter(|n| n.is_finite());
                            self.under = Some((self.questions, word("text").chars().take(1000).collect(), at("x").zip(at("y"))));
                        }
                        "reads" if v.get("n").and_then(Value::as_u64) == Some(self.questions) => {
                            let sounds = v.get("sounds").and_then(Value::as_u64).unwrap_or(0).min(9_999) as u32;
                            self.read = Some((self.questions, word("text").chars().take(1500).collect(), sounds));
                        }
                        "log" => kept(&mut self.log, word("text").chars().take(A_LINE).collect(), &mut self.told.1),
                        "save" if self.manifest.uses("saves") => self.save(&word("data")),
                        // (Its page says where one leads: on Linux the browser doesn't.)
                        "link" => out.extend(self.link(word("to"))),
                        "toast" if self.may_note() => out.push(Asked::Toast(word("text").chars().take(200).collect())),
                        "say" if self.manifest.uses("chat") => {
                            // (Only just after they've pressed something in it, once for that, and not one after another.)
                            let may = self.pays.is_some_and(|t| t.elapsed() < PRESSED) && self.said.is_none_or(|t| t.elapsed() > EACH_SAY);
                            let text: String = word("text").chars().take(2000).collect();
                            if may && !text.trim().is_empty() {
                                (self.said, self.pays) = (Some(Instant::now()), None);
                                out.push(Asked::Say(text));
                            } else {
                                self.keep_error("pyr.say came to nothing: it writes only right after something's been pressed (a click, or Enter), once for each press, and once every 2 seconds".into());
                            }
                        }
                        "together" if self.manifest.uses("together") => {
                            let now = Instant::now();
                            self.sent.retain(|t| now.duration_since(*t) < Duration::from_secs(1));
                            let data = word("data");
                            if self.sent.len() >= A_SECOND {
                                self.keep_error(format!("pyr.together.send came to nothing: {A_SECOND} a second at most"));
                            } else if data.len() <= 4096 {
                                self.sent.push_back(now);
                                out.push(Asked::Together { data, to: v.get("to").and_then(Value::as_str).map(str::to_string) });
                            }
                        }
                        // (Only what they've just asked for: nothing else gets into what's copied.)
                        "copy" if self.copies.take().is_some_and(|t| t.elapsed() < COPIES) => {
                            let text = word("text");
                            if !text.is_empty() {
                                out.push(Asked::Copy(text));
                                if v.get("cut") == Some(&Value::Bool(true)) {
                                    self.tell("cut", &Value::Null);
                                }
                            }
                        }
                        _ => {}
                    }
                }
                Said::Link(to) => out.extend(self.link(to)),
                Said::Full(_) => {}
                Said::Over(why) => self.over = Some(why),
            }
        }
        self.unstuck();
        self.write(false);
        out
    }

    /// Tells a page of its that has come by itself how things are, as far as it's its to know.
    fn how_things_are(&mut self) {
        if self.manifest.uses("call") {
            self.tell("call", &people(&self.around.call));
        }
        if self.manifest.uses("together") {
            self.tell("people", &people(&self.people));
        }
        self.tell("theme", &theme_of(&self.around.theme));
    }

    fn save(&mut self, data: &str) {
        // (How long it is first: a page may say anything here.)
        if data.len() > 1_000_000 {
            return;
        }
        // (`page.js` lets nothing by that can't be kept. It was refused here without a word, and so was all that was saved after it.)
        let Some(v) = serde_json::from_str::<Value>(data).ok().filter(Value::is_object) else {
            return self.keep_error("what's in pyr.saved couldn't be read, so it wasn't kept: it has to be an object".into());
        };
        self.saved = v;
        self.unwritten = Some(data.to_string());
        // (Pyr may be gone before it's time to.)
        if let Some(at) = self.saves.clone() {
            let (data, name) = (data.to_string(), at.to_string_lossy().into_owned());
            last::keep(&name, move || put(&at, &data));
        }
    }

    /// Puts what it's saved on the disk, if it's time to (`now`: it is, it's closing).
    fn write(&mut self, now: bool) {
        if !now && self.wrote.is_some_and(|t| t.elapsed() < EACH_SAVE) {
            return;
        }
        let Some((at, data)) = self.saves.clone().zip(self.unwritten.take()) else { return };
        self.wrote = Some(Instant::now());
        last::done(&at.to_string_lossy());
        let gone = self.let_go.clone();
        self.disk.does(move || {
            if !gone.load(Ordering::Acquire) {
                put(&at, &data);
            }
        });
    }

    /// It's to be closed in a moment: it's asked for what it has yet to save.
    pub fn leave(&mut self) {
        self.kept = false;
        if self.manifest.uses("saves") && self.ready && self.over.is_none() {
            self.tell("keep", &Value::Null);
        } else {
            self.kept = true;
        }
    }

    /// It has said all it had to, once it's been asked to.
    pub fn has_left(&self) -> bool {
        self.kept || self.over.is_some()
    }

    /// It's closing: what it has yet to save is saved first (a moment is waited for that, not by the window).
    pub fn close(mut self) {
        self.write(true);
        // (Asked and answered already: `leave`.)
        if self.kept || !self.manifest.uses("saves") || !self.ready || self.over.is_some() {
            return;
        }
        self.tell("keep", &Value::Null);
        let busy = super::disk::at_work();
        let _ = std::thread::Builder::new().name("pyr-app-closing".into()).spawn(move || {
            let _busy = busy;
            let t = Instant::now();
            while !self.kept && self.over.is_none() && t.elapsed() < Duration::from_millis(600) {
                std::thread::sleep(Duration::from_millis(5));
                self.step();
            }
            self.write(true);
        });
    }

    /// How it's going, for whoever's making it.
    pub fn ran(&self) -> Ran {
        let mut errors = self.errors.clone();
        if let Some(why) = &self.over {
            errors.push(format!("It isn't running: {why}"));
        } else if !self.ready && self.began.elapsed() > STUCK {
            errors.push("Its page never came to its end: perhaps there's a loop in it that never ends".into());
        }
        Ran { running: self.ready && self.over.is_none(), errors, log: self.log.clone(), busy: !self.ready && self.over.is_none() }
    }

    /// Whether it's had time to say what's wrong with it.
    pub fn settled(&self) -> bool {
        self.over.is_some() || (self.ready && self.began.elapsed() > Duration::from_millis(900)) || self.began.elapsed() > Duration::from_secs(12)
    }

    /// Its last picture, as it is ([`png`] makes a file of it, which takes a while: not with anything held that the window waits for).
    pub fn pixels(&self) -> Option<([u32; 2], std::sync::Arc<Vec<u8>>)> {
        self.web.pixels()
    }

    /// Somebody who isn't at the window is to have a look at it (`on`), or has had it: it's drawn meanwhile, whoever else can see it. How many pictures of it
    /// there have been.
    pub fn looked_at(&mut self, on: bool) -> u64 {
        self.looked_at = on;
        self.web.does(Do::Watched(on || self.watched));
        self.web.pictures()
    }

    pub fn pictures(&self) -> u64 {
        self.web.pictures()
    }

    /// What's gone wrong in it, and what it's written in its console, that an AI hasn't been told (it's told once); and whether the person's at it.
    pub fn news(&mut self) -> (Vec<String>, Vec<String>, bool) {
        let (e, l) = std::mem::replace(&mut self.told, (self.errors.len(), self.log.len()));
        // (The last of what it's written: one that writes a line for each picture has no end of them.)
        let new = &self.log[l.min(self.log.len())..];
        let log = new[new.len().saturating_sub(20)..].iter().map(|l| l.chars().take(300).collect()).collect();
        (self.errors[e.min(self.errors.len())..].to_vec(), log, self.in_use())
    }

    /// (Tests: as if it had been begun a minute ago.)
    #[cfg(test)]
    pub fn long_ago(&mut self) {
        self.began = Instant::now().checked_sub(Duration::from_secs(60)).unwrap_or(self.began);
    }

    /// The person did something in it a moment ago.
    pub fn in_use(&self) -> bool {
        self.by_hand.is_some_and(|t| t.elapsed() < Duration::from_secs(8))
    }

    /// They've done something in it since that was last asked.
    pub fn been_used(&mut self) -> bool {
        std::mem::take(&mut self.used)
    }

    /// Whether what it saves is kept.
    pub fn keeps(&self) -> bool {
        self.saves.is_some()
    }

    /// What it's said is to be saved goes to the disk now, before whatever's given to it next.
    pub fn flush(&mut self) {
        self.write(true);
    }

    /// How many of its picture's pixels one of the page's own is.
    pub fn scale(&self) -> f32 {
        self.size.scale
    }

    /// Nothing it saves is kept from now on, nor what's on its way to the disk: what's there is to be what it's begun with next.
    /// (What it has said and isn't there yet is to go there first, by whoever asked: "Put it back" had all but the last second and a half.)
    pub fn hold(&mut self) -> Option<Left> {
        self.let_go.store(true, Ordering::Release);
        // (What's on its way to the disk goes nowhere now, either: it's all of what's saved, then, and not what's new of it alone.)
        let (at, data) = (self.saves.take()?, self.unwritten.take().or_else(|| self.wrote.map(|_| self.saved.to_string())));
        if data.is_none() {
            last::done(&at.to_string_lossy());
        }
        Some(Left { at, data: data? })
    }

    /// Whether what's drawn of it is as big as it is now.
    pub fn is_as_big(&self) -> bool {
        self.pixels().is_some_and(|(z, _)| z == [self.size.w, self.size.h])
    }

    /// As it'd be that wide and high, for a moment, for whoever wants to see that; or (none) as big again as it was. (By a page's own measure, on a screen like this one: a
    /// browser on Linux keeps the scale it began with, and 640 across was laid out as 320 on one that's at 200%.)
    pub fn as_big(&mut self, size: Option<(u32, u32)>) {
        let now = match size {
            Some((w, h)) => {
                let was = *self.really.get_or_insert(self.size);
                let px = |n: u32| (n as f32 * was.scale).round() as u32;
                Size { w: px(w), h: px(h), scale: was.scale }
            }
            None => self.really.take().unwrap_or(self.size),
        };
        if now != self.size {
            (self.size, self.next) = (now, None);
            self.web.does(Do::Size(now));
        }
    }

    /// A press at a place in its picture, and keys by their names, as an AI tries it.
    pub fn press(&mut self, x: i32, y: i32) {
        (self.did, self.pays) = (Some(Instant::now()), Some(Instant::now()));
        for what in [Mouse::Move, Mouse::Down, Mouse::Up] {
            self.web.does(Do::Mouse(what, x, y, what == Mouse::Down));
        }
    }

    /// Held down there, moved on to there, or let go.
    pub fn drags(&mut self, what: Mouse, (x, y): (i32, i32)) {
        self.did = Some(Instant::now());
        if what == Mouse::Down {
            self.pays = self.did;
            self.web.does(Do::Mouse(Mouse::Move, x, y, false));
        }
        self.web.does(Do::Mouse(what, x, y, what != Mouse::Up));
    }

    /// (True: that's no names of keys, so it's typed as the words it is.)
    pub fn type_keys(&mut self, what: &str) -> bool {
        self.did = Some(Instant::now());
        let all = named(what);
        let words = matches!(all[..], [Do::Type(_)]);
        for d in all {
            self.web.does(d);
        }
        words
    }

    pub fn types(&mut self, text: &str) {
        self.did = Some(Instant::now());
        self.web.does(Do::Type(text.to_string()));
    }

    /// Asks its page what's under a place of its picture: which question that is ([`under`](Running::under)).
    pub fn asks_whats_at(&mut self, (x, y): (i32, i32)) -> u64 {
        self.questions += 1;
        let k = f64::from(self.size.scale.max(0.01));
        self.tell("at", &json!({ "n": self.questions, "x": f64::from(x) / k, "y": f64::from(y) / k }));
        self.questions
    }

    pub fn under(&self, question: u64) -> Option<String> {
        self.under.as_ref().filter(|u| u.0 == question).map(|u| u.1.clone())
    }

    /// Asks it where something is by what's written on it.
    pub fn asks_where(&mut self, words: &str) -> u64 {
        self.questions += 1;
        self.tell("find", &json!({ "n": self.questions, "words": words }));
        self.questions
    }

    /// Where that is, in its picture's pixels, and what it is (`Err`: it isn't there, and that's what is).
    pub fn found(&self, question: u64) -> Option<Result<((i32, i32), String), String>> {
        let (_, text, at) = self.under.as_ref().filter(|u| u.0 == question)?;
        let k = f64::from(self.size.scale);
        Some(at.map(|(x, y)| (((x * k).round() as i32, (y * k).round() as i32), text.clone())).ok_or_else(|| text.clone()))
    }

    /// Asks it what it reads now, and how many sounds it's begun since it was asked that last.
    pub fn asks_what_it_reads(&mut self) -> u64 {
        self.questions += 1;
        self.tell("reads", &json!({ "n": self.questions }));
        self.questions
    }

    pub fn reads(&self, question: u64) -> Option<(String, u32)> {
        self.read.as_ref().filter(|r| r.0 == question).map(|r| (r.1.clone(), r.2))
    }

    pub fn again(&self) {
        self.web.again();
    }

    /// Whether anyone can see it.
    pub fn watched(&mut self, on: bool) {
        if std::mem::replace(&mut self.watched, on) != on {
            self.web.does(Do::Watched(on || self.looked_at));
        }
    }

    /// On a page of its own, with nothing else there to type in, it has the keyboard as soon as it comes up: whoever opened a game and pressed 2 for the second answer had
    /// pressed nothing, till they'd clicked in it once. (Beside the code it's being written in, it has to be clicked first.)
    pub fn on_its_own_page(&mut self, ctx: &egui::Context) {
        let now = crate::casino::size::pass(ctx);
        // (A frame may be a few passes. Gone for longer, it's come up again.)
        if self.page.is_none_or(|p| now > p + 8) && ctx.memory(|m| m.focused().is_none()) {
            self.typing = true;
        }
        self.page = Some(now);
    }

    /// Its picture in `r`, and the mouse and the keyboard on it. (`taken`: something of Pyr's is over it.)
    pub fn show(&mut self, ui: &mut egui::Ui, r: Rect, round: CornerRadius, taken: bool) {
        let ctx = ui.ctx().clone();
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        p.rect_filled(r, round, theme::MAIN());
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        match self.web.picture().filter(|_| self.ready || self.seen || self.began.elapsed() > Duration::from_secs(3)) {
            Some((tex, [w, h])) => {
                self.seen = true;
                // (Tried in another shape for a moment, it isn't pulled into this one's.)
                let its = if self.really.is_some() { Rect::from_center_size(r.center(), vec2(w as f32, h as f32) * (r.width() / w.max(1) as f32).min(r.height() / h.max(1) as f32)) } else { r };
                p.add(egui::epaint::RectShape::filled(its, round, Color32::WHITE).with_texture(tex, whole));
            }
            None if self.over.is_none() => crate::films::spinner(ui, r.center(), 20.0),
            None => {}
        }
        let want = sized(r.size(), ctx.pixels_per_point(), self.least);
        if want == self.size || self.really.is_some() {
            self.next = None;
        } else {
            let since = self.next.filter(|n| n.0 == want).map_or_else(Instant::now, |n| n.1);
            self.next = Some((want, since));
            if since.elapsed() >= SETTLED {
                (self.size, self.next) = (want, None);
                self.web.does(Do::Size(want));
            } else {
                ctx.request_repaint_after(SETTLED - since.elapsed().min(SETTLED));
            }
        }
        // (And whatever of Pyr's is open over everything: a menu, or a box that's to be answered first.)
        let taken = taken || self.really.is_some() || ctx.memory(|m| m.top_modal_layer().is_some()) || egui::Popup::is_any_open(&ctx);
        self.mouse(ui, r, taken);
        self.keyboard(&ctx, taken);
    }

    fn mouse(&mut self, ui: &mut egui::Ui, r: Rect, taken: bool) {
        let ctx = ui.ctx().clone();
        let resp = ui.interact(r, ui.id().with("an-app"), Sense::click_and_drag());
        let over = !taken && (resp.contains_pointer() || resp.is_pointer_button_down_on());
        let k = vec2(self.size.w as f32 / r.width().max(1.0), self.size.h as f32 / r.height().max(1.0));
        let within = |q: Pos2| (((q.x - r.left()) * k.x).round() as i32, ((q.y - r.top()) * k.y).round() as i32);
        // (Each move and each press by itself, in the order they came: a quick hand lets go and presses again within one picture of the window's, and what was drawn so was one line
        // from end to end. A drawing game, Dec 26.)
        let (hand, at, down, held, wheel) = ctx.input(|i| {
            let hand: Vec<(Pos2, Option<(bool, bool)>)> = i.events.iter().filter_map(|e| match e {
                egui::Event::PointerMoved(q) => Some((*q, None)),
                egui::Event::PointerButton { pos, button: PointerButton::Primary, pressed, .. } => Some((*pos, Some((true, *pressed)))),
                egui::Event::PointerButton { pos, button: PointerButton::Secondary, pressed, .. } => Some((*pos, Some((false, *pressed)))),
                _ => None,
            }).collect();
            let at = i.pointer.latest_pos().map(within);
            // (In notches, as a wheel turns: a touchpad's many small ones come to the same.)
            let wheel = i.events.iter().fold(Vec2::ZERO, |a, e| match e {
                egui::Event::MouseWheel { unit, delta, .. } => a + match unit {
                    egui::MouseWheelUnit::Line => *delta,
                    egui::MouseWheelUnit::Page => *delta * 8.0,
                    egui::MouseWheelUnit::Point => *delta / 50.0,
                },
                _ => a,
            });
            (hand, at, i.pointer.primary_pressed(), i.pointer.primary_down(), wheel)
        });
        // Pressed in it, it has the keyboard; pressed anywhere else, it hasn't. (While it's in another size for an AI's look, that's as it was.)
        if down && self.really.is_none() {
            let its = over && resp.contains_pointer();
            if self.typing && !its {
                for d in self.keys.let_go() {
                    self.web.does(d);
                }
            }
            self.typing = its;
        }
        for (q, button) in hand {
            // (What's before the mouse came to it, and after it's gone, isn't its.)
            if !self.held && !(over && r.contains(q)) {
                continue;
            }
            let (x, y) = within(q);
            if self.at != Some((x, y)) {
                self.web.does(Do::Mouse(Mouse::Move, x, y, self.held));
                self.at = Some((x, y));
            }
            match button {
                Some((true, true)) if !self.held => {
                    let twice = self.last_down.is_some_and(|(t, (a, b), second)| !second && t.elapsed() < Duration::from_millis(500) && (a - x).abs() <= 5 && (b - y).abs() <= 5);
                    self.web.does(Do::Mouse(if twice { Mouse::Twice } else { Mouse::Down }, x, y, true));
                    (self.last_down, self.held, self.did, self.pays) = (Some((Instant::now(), (x, y), twice)), true, Some(Instant::now()), Some(Instant::now()));
                    (self.by_hand, self.used) = (self.did, true);
                }
                Some((true, false)) if self.held => {
                    self.web.does(Do::Mouse(Mouse::Up, x, y, false));
                    self.held = false;
                }
                Some((false, pressed)) if over => self.web.does(Do::Right(pressed, x, y)),
                _ => {}
            }
        }
        // (Let go of where nobody heard it, it isn't held for good.)
        if self.held && !held {
            let (x, y) = at.or(self.at).unwrap_or_default();
            self.web.does(Do::Mouse(Mouse::Up, x, y, false));
            self.held = false;
        }
        if let Some((x, y)) = at.filter(|_| over || self.held) {
            if self.at != at {
                self.web.does(Do::Mouse(Mouse::Move, x, y, self.held));
            }
            if over && wheel != Vec2::ZERO {
                self.web.does(Do::Wheel(wheel.x, wheel.y, x, y));
            }
        }
        if !over && !self.held && self.at.is_some() {
            self.web.does(Do::Mouse(Mouse::Leave, 0, 0, false));
            self.at = None;
        } else if over || self.held {
            self.at = at;
        }
        if over {
            ctx.set_cursor_icon(self.web.cursor());
        }
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, self.manifest.name.clone()));
    }

    /// (Under a box of Pyr's it hasn't got them: Enter pressed there was one in the game behind it, which let that write in the chat.)
    fn keyboard(&mut self, ctx: &egui::Context, taken: bool) {
        // (A box of Pyr's that's being written in has it.)
        let its = !taken && self.typing && ctx.memory(|m| m.focused().is_none()) && ctx.input(|i| i.focused);
        if !its {
            for d in self.keys.let_go() {
                self.web.does(d);
            }
            return;
        }
        let (events, with) = ctx.input(|i| (i.events.clone(), i.modifiers));
        for e in &events {
            match e {
                egui::Event::Copy | egui::Event::Cut => {
                    self.copies = Some(Instant::now());
                    self.tell("copy", &json!(matches!(e, egui::Event::Cut)));
                }
                _ => {}
            }
        }
        if events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Enter, pressed: true, repeat: false, .. })) {
            self.pays = Some(Instant::now());
        }
        let told = self.keys.hear(&events, with);
        if !told.is_empty() {
            self.did = Some(Instant::now());
            (self.by_hand, self.used) = (self.did, true);
        }
        for d in told {
            self.web.does(d);
        }
        // (Tab and the arrows are its own: Pyr's window doesn't go from button to button by them meanwhile.)
        ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { key: egui::Key::Tab | egui::Key::ArrowUp | egui::Key::ArrowDown | egui::Key::ArrowLeft | egui::Key::ArrowRight | egui::Key::Space | egui::Key::Enter, .. })));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn around() -> Around {
        let me = Person { id: "a".into(), name: "Rae </script><b>".into(), talking: false, host: true };
        Around { me: me.clone(), call: vec![me], theme: vec![("main", "#101010".into())] }
    }

    /// What it knows from the start is what it says it uses, and nothing in a name can end the script that's written into.
    #[test]
    fn it_starts_with_what_is_its_to_know() {
        let m: Manifest = serde_json::from_str(r#"{"name":"A","version":"1","uses":["saves"],"sites":["a.org"]}"#).unwrap();
        let a = made_of(&[("index.html".into(), b"<p>".to_vec()), ("odd.exe".into(), b"MZ".to_vec())], &m, &around(), &[around().me], &json!({ "best": 12 }), "a1");
        assert_eq!(a.files.keys().collect::<Vec<_>>(), ["index.html"]);
        assert!(a.bridge.contains(r#""best":12"#) && a.bridge.contains(r#""call":[]"#) && !a.bridge.contains("</script>") && a.bridge.contains("\\u003c/script>"));
        assert!(a.sites.is_empty() && !a.sound, "it names a site and doesn't say it uses the internet");
        let page = a.file("/", "", None).unwrap();
        assert!(page.0.starts_with("text/html") && page.1.starts_with(b"<script>") && page.1.ends_with(b"</script><p>"));
    }

    #[test]
    fn a_hand_goes_step_by_step() {
        assert_eq!(between((0, 0), (40, 0)), [(13, 0), (27, 0), (40, 0)]);
        assert_eq!(between((5, 5), (5, 5)), [(5, 5)]);
        let far = between((i32::MIN, 0), (i32::MAX, 9));
        assert!(far.len() == 40 && far.last() == Some(&(i32::MAX, 9)));
    }

    /// Beside a pretend friend's there's less room: its page is as big as the least there may be then, in the shape of the place it's shown in, and its picture's shown smaller.
    #[test]
    fn in_a_small_place_its_shown_smaller() {
        let least = vec2(640.0, 400.0);
        let of = |w: f32, h: f32, scale: f32| {
            let s = sized(vec2(w, h), scale, least);
            (s.w, s.h, s.scale)
        };
        assert_eq!(sized(vec2(700.0, 800.0), 1.5, least), sized(vec2(700.0, 800.0), 1.5, Vec2::ZERO), "there's room");
        assert_eq!(of(320.0, 300.0, 1.5), (960, 900, 1.5));
        assert_eq!(of(900.0, 200.0, 2.0), (3600, 800, 2.0));
        assert_eq!(sized(vec2(320.0, 300.0), 1.5, Vec2::ZERO).w, 480);
        // (Never more than there may be, however thin the place.)
        let (w, h, _) = of(1200.0, 20.0, 2.0);
        assert!((w as f32 * h as f32) < MOST * 1.01, "{w} x {h}");
    }

    /// A link in it that leads elsewhere is asked about, with where it leads, whether it's for a window of its own or not (its page says so itself: on Linux the browser
    /// says nothing of one, and the other took the app's place); and the app stays where it is.
    #[test]
    fn a_link_in_it_is_asked_about_and_it_stays() {
        if !crate::webview::can() {
            println!("no web view here: not tried");
            return;
        }
        let place = |x: i32| format!("position:absolute;left:{x}px;top:0;width:200px;height:300px");
        let long = "x".repeat(A_LINK);
        let page = format!(
            r#"<!doctype html><body style="margin:0;background:#234"><a href="https://example.com/one" style="{}"></a><a href="https://example.com/two" target="_blank" style="{}"></a><a href="https://example.com/{long}" style="{}"></a>"#,
            place(0),
            place(200),
            place(400)
        );
        let m: Manifest = serde_json::from_str(r#"{"name":"Links","version":"1"}"#).unwrap();
        let mut r = Running::start(&egui::Context::default(), &[("index.html".into(), page.into_bytes())], m, around(), Saves::nowhere(json!({})), Disk::new(), egui::vec2(600.0, 300.0));
        // (Pressed again now and then: on a PC with much to do, with other browsers beside it, the first may come before there's anything to press.)
        let wait = |r: &mut Running, what: &str, at: Option<i32>, f: &dyn Fn(&Running, &[Asked]) -> bool| {
            let (t, mut all, mut pressed) = (Instant::now(), Vec::new(), None::<Instant>);
            loop {
                if let Some(x) = at.filter(|_| pressed.is_none_or(|p| p.elapsed() > Duration::from_secs(3))) {
                    pressed = Some(Instant::now());
                    r.press(x, 150);
                }
                all.extend(r.step());
                if f(r, &all) {
                    return;
                }
                assert!(t.elapsed() < Duration::from_secs(40), "{what}: {:?}", r.ran().errors);
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        wait(&mut r, "it's there", None, &|r, _| r.ready && r.pictures() > 0);
        for (x, to) in [(100, "https://example.com/one"), (300, "https://example.com/two")] {
            wait(&mut r, to, Some(x), &|_, all| all.iter().any(|a| matches!(a, Asked::Link(l) if l == to)));
            std::thread::sleep(EACH_NOTE + Duration::from_millis(100));
        }
        wait(&mut r, "one as long as a book", Some(500), &|r, all| {
            assert!(!all.iter().any(|a| matches!(a, Asked::Link(l) if l.len() > 100)));
            r.ran().errors.iter().any(|e| e.contains("isn't opened"))
        });
        std::thread::sleep(Duration::from_millis(300));
        r.step();
        assert!(r.ran().running, "it's where it was: {:?}", r.over);
    }

    /// Whoever's in it already, and what they say, is known to a page that isn't there yet as it comes to be: opened second, a game had only me in it.
    #[test]
    fn what_its_told_before_its_there_waits_for_it() {
        if !crate::webview::can() {
            println!("no web view here: not tried");
            return;
        }
        let page = r#"<!doctype html><body><script>
            let said = 'nothing'
            pyr.on('heard', (what, from) => { said = `${what} from ${from.name}` })
            setInterval(() => console.log(`${pyr.together.people.length} here, ${pyr.together.host.name} first: ${said}`), 100)
        </script>"#;
        let m: Manifest = serde_json::from_str(r#"{"name":"Two","version":"1","uses":["together"]}"#).unwrap();
        let mut r = Running::start(&egui::Context::default(), &[("index.html".into(), page.into())], m, around(), Saves::nowhere(json!({})), Disk::new(), egui::vec2(300.0, 200.0));
        let mara = Person { id: "m".into(), name: "Mara".into(), talking: false, host: true };
        r.with(vec![Person { host: false, ..around().me }, mara.clone()]);
        r.heard("\"hello\"", &mara);
        assert!(!r.ready, "it can't be there yet");
        let t = Instant::now();
        while !r.ran().log.iter().any(|l| l == "2 here, Mara first: hello from Mara") {
            assert!(t.elapsed() < Duration::from_secs(40), "{:?}", r.ran());
            r.step();
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn till(r: &mut Running, what: &str, f: &dyn Fn(&Running) -> bool) {
        let t = Instant::now();
        while !f(r) {
            assert!(t.elapsed() < Duration::from_secs(40), "{what}: {:?}", r.ran());
            r.step();
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// A quick hand lifts its pen and puts it down elsewhere within one picture of the window's: two lines, and each where it was drawn.
    #[test]
    fn a_quick_hand_draws_two_lines() {
        if !crate::webview::can() {
            println!("no web view here: not tried");
            return;
        }
        let page = r#"<!doctype html><body style="margin:0;background:#123"><script>
            addEventListener('pointermove', () => console.log('hears'), { once: true })
            for (const on of ['pointerdown', 'pointerup', 'contextmenu']) addEventListener(on, e => console.log(`${on} ${e.clientX} ${e.clientY}`))
        </script>"#;
        let ctx = egui::Context::default();
        let m: Manifest = serde_json::from_str(r#"{"name":"Draws","version":"1"}"#).unwrap();
        let mut r = Running::start(&ctx, &[("index.html".into(), page.into())], m, around(), Saves::nowhere(json!({})), Disk::new(), vec2(300.0, 200.0));
        till(&mut r, "it's there", &|r| r.ready && r.settled() && r.pictures() > 0);
        let place = Rect::from_min_size(pos2(40.0, 30.0), vec2(300.0, 200.0));
        let mut frame = |r: &mut Running, events: Vec<egui::Event>| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))), events, ..Default::default() };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().frame(egui::Frame::new()).show(ctx, |ui| r.show(ui, place, CornerRadius::ZERO, false));
            });
        };
        let to = |x: f32, y: f32| egui::Event::PointerMoved(pos2(40.0 + x, 30.0 + y));
        let button = |x: f32, y: f32, pressed: bool| egui::Event::PointerButton { pos: pos2(40.0 + x, 30.0 + y), button: PointerButton::Primary, pressed, modifiers: Default::default() };
        // (A press on a page that has only just been drawn may go nowhere, and beside seven others that are beginning too that goes on for a while: it stopped 0.17.3's release once.
        // So the pointer goes over it till the page says that it hears.)
        let t = Instant::now();
        while r.log.is_empty() {
            assert!(t.elapsed() < Duration::from_secs(40), "it never heard the pointer: {:?}", r.ran());
            for x in [10.0, 20.0] {
                frame(&mut r, vec![to(x, 20.0)]);
            }
            r.step();
            std::thread::sleep(Duration::from_millis(20));
        }
        frame(&mut r, vec![to(20.0, 20.0)]);
        frame(&mut r, vec![to(50.0, 50.0), button(50.0, 50.0, true), to(80.0, 50.0), button(80.0, 50.0, false), to(120.0, 90.0), button(120.0, 90.0, true)]);
        frame(&mut r, vec![to(150.0, 90.0), button(150.0, 90.0, false), to(500.0, 90.0), button(500.0, 90.0, true)]);
        frame(&mut r, vec![button(500.0, 90.0, false)]);
        till(&mut r, "both", &|r| r.log.len() >= 5);
        std::thread::sleep(Duration::from_millis(200));
        r.step();
        assert_eq!(r.log, ["hears", "pointerdown 50 50", "pointerup 80 50", "pointerdown 120 90", "pointerup 150 90"]);
    }

    /// "Play again" is `location.reload()` in many a game, and one of several pages goes from one to the next: what's been saved is there, and who's in it, whichever page of it
    /// that is. (It had what was saved as Pyr began it, and put that over everything since.)
    #[test]
    fn one_that_loads_itself_again_has_what_it_saved() {
        if !crate::webview::can() {
            println!("no web view here: not tried");
            return;
        }
        let page = r#"<!doctype html><body><script>
            const at = location.pathname.split('/').pop() || 'first'
            pyr.saved.n = (pyr.saved.n || 0) + 1
            console.log(`${at}: ${pyr.saved.n}`)
            setTimeout(() => console.log(`${at} ${pyr.saved.n}, with ${pyr.together.people.map(p => p.name)}`), 400)
            if (pyr.saved.n === 6) setTimeout(() => location.reload(), 900)
            if (pyr.saved.n === 7) setTimeout(() => { pyr.saved.last = 'as it goes'; location.href = 'other.html' }, 500)
        </script>"#;
        let m: Manifest = serde_json::from_str(r#"{"name":"Again","version":"1","uses":["together","saves"]}"#).unwrap();
        let at = std::env::temp_dir().join(format!("pyr-again-{}-{}.json", std::process::id(), pyr_proto::now_ms()));
        let files = [("index.html".to_string(), page.into()), ("other.html".to_string(), page.into())];
        let mut r = Running::start(&egui::Context::default(), &files, m, around(), Saves { at: Some(at.clone()), had: json!({ "n": 5, "best": 90 }), left: None }, Disk::new(), egui::vec2(300.0, 200.0));
        let mara = Person { id: "m".into(), name: "Mara".into(), talking: false, host: false };
        r.with(vec![Person { host: true, ..around().me }, mara]);
        till(&mut r, "the third page", &|r| r.log.iter().any(|l| l.starts_with("other.html 8, with")));
        let me = around().me.name;
        for wants in ["first: 6".to_string(), "first: 7".into(), format!("first 7, with {me},Mara"), "other.html: 8".into(), format!("other.html 8, with {me},Mara")] {
            assert!(r.log.contains(&wants), "{wants}: {:?}", r.log);
        }
        till(&mut r, "it's saved", &|r| r.saved == json!({ "n": 8, "best": 90, "last": "as it goes" }));
        // Begun again by whoever's making it, and at once once more: what it had changed in that moment is there, though it hadn't said so yet.
        for n in ["first: 9", "first: 10"] {
            r.from_the_start(&egui::Context::default());
            till(&mut r, n, &|r| !r.log.is_empty());
            assert_eq!(r.log[0], n, "{:?}", r.log);
        }
        let _ = std::fs::remove_file(at);
    }

    /// Half an emoji, which is what a name cut short may end in, is kept as the mark for a letter nobody can read, and the rest with it. (Pyr couldn't read it, nor anything
    /// that was saved after it; and what an app said with one in it was lost.) What isn't an object is no place to keep things in, and that's said.
    #[test]
    fn half_a_letter_loses_nothing() {
        if !crate::webview::can() {
            println!("no web view here: not tried");
            return;
        }
        let page = r#"<!doctype html><body><script>
            pyr.saved.name = '🔥🔥'.slice(0, 3)
            pyr.saved.code = '\ud83d and \\ud83d'
            try { pyr.saved = [1, 2] } catch (e) { console.log(e.message) }
            console.log('and ' + '🔥'.slice(1) + ' that')
        </script>"#;
        let m: Manifest = serde_json::from_str(r#"{"name":"Half","version":"1","uses":["saves"]}"#).unwrap();
        let at = std::env::temp_dir().join(format!("pyr-half-{}-{}.json", std::process::id(), pyr_proto::now_ms()));
        let mut r = Running::start(&egui::Context::default(), &[("index.html".to_string(), page.into())], m, around(), Saves { at: Some(at.clone()), had: json!({}), left: None }, Disk::new(), egui::vec2(300.0, 200.0));
        till(&mut r, "it's saved", &|r| r.saved.get("name").is_some());
        assert_eq!(r.saved, json!({ "name": "🔥\u{fffd}", "code": "\u{fffd} and \\ud83d" }));
        assert!(r.log.iter().any(|l| l.contains("is an object")) && r.log.iter().any(|l| l == "and \u{fffd} that"), "{:?}", r.log);
        // And one that says it by itself, whatever `pyr` would have let it, is told what came of it.
        r.save("[1]");
        assert!(r.errors.iter().any(|e| e.contains("it has to be an object")), "{:?}", r.errors);
        let _ = std::fs::remove_file(at);
    }

    /// A loop that never ends, mended: it's given a page of its own then, as the one that's stuck hears nothing any more; and what was the matter is said.
    #[test]
    fn one_thats_stuck_is_given_another_page() {
        if !crate::webview::can() {
            println!("no web view here: not tried");
            return;
        }
        let (ctx, m) = (egui::Context::default(), serde_json::from_str::<Manifest>(r#"{"name":"Stuck","version":"1"}"#).unwrap());
        let of = |page: &str| vec![("index.html".to_string(), page.as_bytes().to_vec())];
        let mut r = Running::start(&ctx, &of("<!doctype html><script>setTimeout(() => { console.log('in a moment'); setTimeout(() => { while (true) {} }, 200) }, 100)</script><p>hello"), m.clone(), around(), Saves::nowhere(json!({})), Disk::new(), egui::vec2(300.0, 200.0));
        till(&mut r, "it's about to be", &|r| r.ready && r.log.iter().any(|l| l == "in a moment"));
        std::thread::sleep(Duration::from_millis(1500));
        r.anew(&ctx, &of("<!doctype html><script>console.log('mended')</script>"), m, None);
        till(&mut r, "it runs again", &|r| r.ready && r.log.iter().any(|l| l == "mended"));
        assert!(r.errors.iter().any(|e| e.contains("It was stuck")), "{:?}", r.ran());
    }

    /// Where something's wrong is told by the row it's on in the file, not by the browser's count, which has Pyr's own script in it; and where that's in there, by who asked.
    /// And a word game's own `{word}` is its own.
    #[test]
    fn whats_wrong_is_told_by_its_own_row() {
        let t = Instant::now();
        assert_eq!(first_place(&("\n".repeat(1_500_000) + "https://app.pyr.gg/index.html:129:5"), 105), None);
        assert_eq!(first_place("at Object.look (built in)\nat play (https://app.pyr.gg/game.js:7:5)\nat https://app.pyr.gg/index.html:129:5", 105).as_deref(), Some("game.js:7"));
        assert!(t.elapsed() < Duration::from_millis(200), "{:?}", t.elapsed());
        assert_eq!(place("https://app.pyr.gg/index.html:129:5", 105).as_deref(), Some("index.html:24"));
        assert_eq!(place("at play (https://app.pyr.gg/?again:129:5)", 105).as_deref(), Some("index.html:24"));
        assert_eq!(place("at Object.send (https://app.pyr.gg/:60:5)", 105), None);
        assert_eq!(place("at draw (http://127.0.0.1:4000/3fa9/its/art/board.js:12:7)", 108).as_deref(), Some("art/board.js:12"));
        assert_eq!(place("at https://elsewhere.org/a.js:1:1", 105), None);
        if !crate::webview::can() {
            println!("no web view here: not tried");
            return;
        }
        let page = "<!doctype html>\n<body>\n<script>\nconst {word} = { word: 'cat' }\nconsole.log(`it is ${word}, and ${pyr.saved.note}`)\n</script>\n<script>\n\nsetTimeout(() => nobody(), 50)\nsetTimeout(() => {\n  pyr.say('hello')\n}, 50)\n</script>\n<script src=\"b.js\"></script>";
        let files = [("index.html".to_string(), page.into()), ("b.js".to_string(), b"\n\nsetTimeout(() => { throw new Error('in b') }, 50)".to_vec())];
        let m: Manifest = serde_json::from_str(r#"{"name":"Rows","version":"1","uses":["saves"]}"#).unwrap();
        let at = std::env::temp_dir().join(format!("pyr-rows-{}-{}.json", std::process::id(), pyr_proto::now_ms()));
        let mut r = Running::start(&egui::Context::default(), &files, m, around(), Saves { at: Some(at), had: json!({ "note": "{word} {first} {tell}" }), left: None }, Disk::new(), egui::vec2(300.0, 200.0));
        till(&mut r, "all three", &|r| r.errors.len() >= 3);
        for (what, at) in [("nobody is not defined", "(index.html:9)"), ("needs \"chat\"", "(index.html:11)"), ("in b", "(b.js:3)")] {
            assert!(r.errors.iter().any(|e| e.contains(what) && e.ends_with(at)), "{what} {at}: {:?}", r.errors);
        }
        assert_eq!(r.log, ["it is cat, and {word} {first} {tell}"]);
    }

    /// Whoever's called one of the words the script's put together with is only somebody with a funny name.
    #[test]
    fn a_name_is_only_a_name() {
        let m: Manifest = serde_json::from_str(r#"{"name":"A","version":"1","uses":["call","internet"],"sites":["a.org","*","b.org --no-sandbox"]}"#).unwrap();
        let who = |name: &str| Person { id: name.into(), name: name.into(), talking: false, host: false };
        let around = Around { me: who("Rae"), call: vec![who("{tell}"), who("{first}")], theme: Vec::new() };
        let a = made_of(&[], &m, &around, &[], &json!({}), "a1");
        assert!(a.bridge.contains(r#""name":"{tell}""#) && a.bridge.contains(r#""name":"{first}""#), "{}", &a.bridge[..600]);
        assert_eq!((a.bridge.matches(crate::webview::TELL).count(), a.sites), (1, vec!["a.org".to_string()]));
    }
}
