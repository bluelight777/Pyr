//! What's made in Pyr's Studio (Pyr 0.17.0): **apps**, which a person opens (a game, a tool, a board for their
//! server), and **plugins**, which change how Pyr works (a button, a command, a panel). Each is a folder with a few
//! files of text, pictures and sounds in it, and one that says what it is:
//!
//! ```json
//! { "name": "Trivia Night", "version": "1.0", "summary": "Ten quick questions for a call.", "author": "Blue",
//!   "kind": "game", "uses": ["call", "together", "saves", "sound"] }
//! ```
//!
//! - An app has `app.json` and `index.html`: a page, shown inside Pyr by the browser the PC has already, that can go
//!   nowhere and see nothing but what Pyr hands it (`pyr` in its scripts).
//! - A plugin has `plugin.json` and `main.js`: a script, run by a small engine inside the same sandbox add-ons have. It
//!   answers when Pyr asks it something, and draws with Pyr's own buttons and words.
//!
//! Neither is a program: there's nothing in one to build, and nothing in one can reach the PC. What it `uses` is asked
//! for here, shown to whoever gets it, and all it gets: Pyr doesn't do for it what it didn't say ([`CANS`]).
//!
//! What's in one is a stranger's work: everything here is looked at before Pyr runs it, wherever it comes from (the
//! Studio, a friend's "try it", the Library), by the same rules ([`check`]).

use serde::{Deserialize, Serialize};

use crate::control::{image_dimensions_ok, sniff_image};
use crate::library::valid_path;

/// Which of the two it is.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "lowercase")]
pub enum What {
    #[default]
    App,
    Plugin,
}

impl What {
    /// The file that says what it is, at the top of its folder.
    pub fn manifest(self) -> &'static str {
        match self {
            What::App => "app.json",
            What::Plugin => "plugin.json",
        }
    }

    /// The file it starts with.
    pub fn starts_with(self) -> &'static str {
        match self {
            What::App => "index.html",
            What::Plugin => "main.js",
        }
    }

    /// In a sentence: "an app".
    pub fn a(self) -> &'static str {
        match self {
            What::App => "an app",
            What::Plugin => "a plugin",
        }
    }

    /// The kind of one sent in to the Library (`PluginSubmission::kind`; "addon" and "program" are the Rust ones).
    pub fn sent_as(self) -> &'static str {
        match self {
            What::App => "app",
            What::Plugin => "plugin",
        }
    }

    pub fn of_sent(kind: &str) -> Option<What> {
        [What::App, What::Plugin].into_iter().find(|w| w.sent_as() == kind)
    }

    /// Most of it in all (bytes), and how many files.
    pub fn most(self) -> (usize, usize) {
        match self {
            What::App => (20_000_000, 200),
            What::Plugin => (1_000_000, 40),
        }
    }
}

/// The biggest single file, and the biggest one of text.
pub const MAX_FILE: usize = 5_000_000;
pub const MAX_TEXT: usize = 1_000_000;
/// The first Pyr that runs them.
pub const SINCE: &str = "0.17.0";

/// Something an app or a plugin can use, if it says so.
pub struct Can {
    /// As its manifest writes it.
    pub key: &'static str,
    pub app: bool,
    pub plugin: bool,
    /// The Studio's switch for it.
    pub label: &'static str,
    /// What whoever gets it reads, under "It can" and under "It can't" (nothing: no need to say).
    pub can: &'static str,
    pub cant: &'static str,
}

impl Can {
    pub fn is_for(&self, what: What) -> bool {
        match what {
            What::App => self.app,
            What::Plugin => self.plugin,
        }
    }
}

const fn can(key: &'static str, app: bool, plugin: bool, label: &'static str, can: &'static str, cant: &'static str) -> Can {
    Can { key, app, plugin, label, can, cant }
}

/// All of them, in the order they're shown.
pub const CANS: &[Can] = &[
    can("commands", false, true, "Commands", "Add commands to the message box, like /roll, and answer as you when you use one", ""),
    can("button", false, true, "A button in the chat", "Add a button by the message box", ""),
    can("menu", false, true, "A message's menu", "Add to a message's menu, and see the one message you use it on", ""),
    can("panel", false, true, "A panel", "Show a panel of its own", ""),
    can("pings", false, true, "Pings", "Hold back your pings, and make its own", "Touch your pings"),
    can("messages", false, true, "Reading the channel", "Read the messages in the channel you have open", "Read your messages"),
    can("call", true, false, "Who's in the call", "See who's in the call with you", "See who's in your call"),
    can("together", true, false, "Playing together", "Play with whoever in your call has it open too", ""),
    can("chat", true, true, "Writing in the chat", "Write in the chat as you, when you press something in it", "Write anything as you"),
    can("saves", true, true, "Its own saves", "Keep its own saves on this PC", ""),
    can("sound", true, false, "Sound", "Play sounds", ""),
    can("internet", true, false, "The internet", "Use the internet", "Use the internet"),
];

/// Pyr's own icons, drawn in the colors of whatever skin's worn: `icon` can name one, and so can a plugin's button.
pub const ICONS: &[&str] = &["bell", "book", "calendar", "chat", "clock", "dice", "gear", "globe", "image", "moon", "music", "pencil", "people", "play", "poll", "puzzle", "smile", "star", "trophy"];

pub fn can_of(key: &str) -> Option<&'static Can> {
    CANS.iter().find(|c| c.key == key)
}

/// The places in Pyr's window a plugin changes: what's lit up on its card.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Chat,
    MessageBox,
    Channels,
    Side,
    Pings,
}

impl Part {
    pub const ALL: [Part; 5] = [Part::MessageBox, Part::Chat, Part::Channels, Part::Side, Part::Pings];

    pub fn name(self) -> &'static str {
        match self {
            Part::Chat => "Chat",
            Part::MessageBox => "Message box",
            Part::Channels => "Channel list",
            Part::Side => "Side panel",
            Part::Pings => "Pings",
        }
    }
}

/// `app.json` or `plugin.json`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Manifest {
    pub name: String,
    pub version: String,
    /// One line about it.
    pub summary: String,
    pub author: String,
    /// An app: "game" or "tool".
    #[serde(skip_serializing_if = "String::is_empty")]
    pub kind: String,
    /// What it uses ([`CANS`]' keys).
    pub uses: Vec<String>,
    /// The sites an app that uses the internet may reach, and no others ("api.example.com").
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sites: Vec<String>,
    /// Where a plugin's panel goes: "side" (the default), "channels" or "window".
    #[serde(skip_serializing_if = "String::is_empty")]
    pub panel: String,
    /// Its icon (a square picture, or the name of one of Pyr's own: [`ICONS`]), and its cover (a wide picture: an app's, or a plugin
    /// at work), by their paths in it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub icon: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub cover: String,
}

impl Manifest {
    pub fn uses(&self, key: &str) -> bool {
        self.uses.iter().any(|u| u == key)
    }

    /// What it uses, switched on or off, in [`CANS`]' order (and any this Pyr doesn't know, after).
    pub fn set_uses(&mut self, key: &str, on: bool) {
        self.uses.retain(|u| u != key);
        if on {
            self.uses.push(key.to_string());
        }
        self.uses.sort_by_key(|u| CANS.iter().position(|c| c.key == u.as_str()).unwrap_or(CANS.len()));
    }

    /// The parts of Pyr's window a plugin changes.
    pub fn parts(&self) -> Vec<Part> {
        Part::ALL
            .into_iter()
            .filter(|p| match p {
                Part::Chat => self.uses("menu") || self.uses("messages") || self.uses("chat"),
                Part::MessageBox => self.uses("button") || self.uses("commands"),
                Part::Channels => self.uses("panel") && self.panel == "channels",
                Part::Side => self.uses("panel") && matches!(self.panel.as_str(), "" | "side"),
                Part::Pings => self.uses("pings"),
            })
            .collect()
    }

    /// What it can do, and what it can't, as whoever gets it reads them.
    pub fn says(&self, what: What) -> (Vec<String>, Vec<&'static str>) {
        let (mut can, mut cant) = (Vec::new(), Vec::new());
        for c in CANS.iter().filter(|c| c.is_for(what) || !c.cant.is_empty()) {
            if !self.uses(c.key) {
                // (What a command answers is sent as whoever typed it: that it can't write as them wouldn't be true.)
                if !c.cant.is_empty() && !(c.key == "chat" && self.uses("commands")) {
                    cant.push(c.cant);
                }
            } else if c.key == "internet" && !self.sites.is_empty() {
                can.push(format!("{}: {} only", c.can, self.sites.join(", ")));
            } else {
                can.push(c.can.to_string());
            }
        }
        cant.push("Touch your files");
        (can, cant)
    }
}

/// What looking one over found: what's wrong (it can't run, or be sent, till it's put right) and what's worth a look.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub what: What,
    pub manifest: Manifest,
    pub problems: Vec<String>,
    pub notes: Vec<String>,
}

impl Report {
    pub fn ok(&self) -> bool {
        self.problems.is_empty()
    }
}

/// What a file of it is, by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Text,
    Picture,
    Sound,
    Font,
}

/// What a file is by its ending, and how a browser's told (none: nothing an app or a plugin has).
pub fn sort_of(path: &str) -> Option<(Sort, &'static str)> {
    let end = path.rsplit_once('.')?.1.to_ascii_lowercase();
    Some(match end.as_str() {
        "html" => (Sort::Text, "text/html; charset=utf-8"),
        "js" | "mjs" => (Sort::Text, "text/javascript; charset=utf-8"),
        "css" => (Sort::Text, "text/css; charset=utf-8"),
        "json" => (Sort::Text, "application/json; charset=utf-8"),
        "svg" => (Sort::Text, "image/svg+xml"),
        "txt" | "md" | "csv" | "glsl" | "vert" | "frag" => (Sort::Text, "text/plain; charset=utf-8"),
        "png" => (Sort::Picture, "image/png"),
        "jpg" | "jpeg" => (Sort::Picture, "image/jpeg"),
        "gif" => (Sort::Picture, "image/gif"),
        "webp" => (Sort::Picture, "image/webp"),
        "mp3" => (Sort::Sound, "audio/mpeg"),
        "ogg" => (Sort::Sound, "audio/ogg"),
        "wav" => (Sort::Sound, "audio/wav"),
        "woff2" => (Sort::Font, "font/woff2"),
        "ttf" => (Sort::Font, "font/ttf"),
        "otf" => (Sort::Font, "font/otf"),
        _ => return None,
    })
}

/// Whether a file is what its name says, by its first bytes.
fn is_that(sort: Sort, mime: &str, b: &[u8]) -> bool {
    match sort {
        Sort::Text => std::str::from_utf8(b).is_ok(),
        Sort::Picture => sniff_image(b) == Some(mime) && image_dimensions_ok(b),
        Sort::Sound => match mime {
            "audio/mpeg" => b.starts_with(b"ID3") || (b.len() > 2 && b[0] == 0xff && b[1] & 0xe0 == 0xe0),
            "audio/ogg" => b.starts_with(b"OggS"),
            _ => b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WAVE",
        },
        Sort::Font => b.starts_with(b"wOF2") || crate::skin::is_font(b),
    }
}

/// A site's name as `sites` writes it: letters, digits, dots and dashes, with a dot in it, and no address of a machine.
pub fn valid_site(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    (4..=100).contains(&s.len())
        && parts.len() >= 2
        && parts.iter().all(|p| (1..=63).contains(&p.len()) && !p.starts_with('-') && !p.ends_with('-') && p.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'))
        && parts.last().is_some_and(|t| t.len() >= 2 && t.bytes().all(|b| b.is_ascii_lowercase()))
        && !matches!(*parts.last().unwrap_or(&""), "local" | "internal" | "lan" | "home" | "localhost" | "example" | "test" | "invalid" | "onion")
}

/// How many sites it may name.
pub const MAX_SITES: usize = 5;

/// How many addresses are told of, of all it names and doesn't say it goes to.
const TOLD: usize = 24;

/// The addresses on the internet a text names ("https://cdn.example.com"), each once, and so many of them at the most. (A server looks over whatever anybody sends
/// it: a file that was nothing but addresses took it minutes, each held against all those before it.)
fn addresses(text: &str) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for start in ["https://", "http://", "wss://", "ws://"] {
        for (at, _) in text.match_indices(start) {
            let rest = &text[at + start.len()..];
            let host = &rest[..rest.bytes().take(254).take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')).count()];
            // (What a drawing or a page says it's written in isn't somewhere it goes.)
            if host.contains('.') && host != "www.w3.org" && !out.contains(&host) {
                out.push(host);
                if out.len() >= TOLD {
                    return out;
                }
            }
        }
    }
    out
}

/// Whether a text has something in it that isn't seen where it's read: a character that's none of writing's. (A line of "\0" had a whole file shown as "binary" to
/// whoever was to say yes to it, and it ran all the same.) Nor letters that take no room, or stand for others: a whole sentence can be written in those, for whoever reads by
/// machine. (What joins the parts of an emoji, or of a Persian word, is writing's own.)
fn unseen(text: &str) -> bool {
    // (England's, Scotland's and Wales's flags are a black one and six marks that are seen nowhere else.)
    let (mut flag, mut joined) = (0, false);
    text.char_indices().any(|(at, c)| {
        // (One joins two letters; more in a row join nothing.)
        let twice = std::mem::replace(&mut joined, matches!(c, '\u{200c}' | '\u{200d}')) && joined;
        let mark = matches!(c, '\u{e0000}'..='\u{e007f}');
        if mark && flag > 0 {
            flag -= 1;
            return false;
        }
        flag = if c == '\u{1f3f4}' { 6 } else { 0 };
        mark || twice || c.is_control() && !matches!(c, '\n' | '\r' | '\t' | '\u{c}')
            || matches!(c, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}' | '\u{fe00}'..='\u{fe0d}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{ffa0}' | '\u{e0100}'..='\u{e01ef}')
            // (Where a text begins, it's how some editors write one down.)
            || c == '\u{feff}' && at > 0
    })
}

/// Whether Windows takes a part of this name for something else: a device of its own ("nul.js"), or the name without the dot
/// it ends in.
pub fn windows_takes(path: &str) -> bool {
    path.split('/').any(|part| {
        let stem = part.split('.').next().unwrap_or_default().to_ascii_lowercase();
        let numbered = stem.len() == 4 && (stem.starts_with("com") || stem.starts_with("lpt")) && stem.ends_with(|c: char| c.is_ascii_digit());
        part.ends_with('.') || numbered || matches!(stem.as_str(), "con" | "prn" | "aux" | "nul")
    })
}

/// Looks an app or a plugin over (its files: path, bytes): the same rules wherever it goes.
pub fn check(files: &[(String, Vec<u8>)]) -> Report {
    let mut r = Report::default();
    let find = |p: &str| files.iter().find(|(path, _)| path == p).map(|(_, b)| b.as_slice());
    let (what, raw) = match (find(What::App.manifest()), find(What::Plugin.manifest())) {
        (Some(raw), None) => (What::App, raw),
        (None, Some(raw)) => (What::Plugin, raw),
        (Some(_), Some(_)) => {
            r.problems.push("It has an app.json and a plugin.json: it's one or the other.".into());
            return r;
        }
        (None, None) => {
            r.problems.push("There's no app.json or plugin.json at the top of its folder.".into());
            return r;
        }
    };
    r.what = what;
    let its = what.manifest();
    let (most, count) = what.most();
    if files.len() > count {
        r.problems.push(format!("It has {} files: {count} at most.", files.len()));
    }
    let mut total = 0usize;
    let mut paths = std::collections::HashSet::new();
    for (path, bytes) in files {
        total += bytes.len();
        // (Nowhere in the Library's addresses are there two dots together.)
        if !valid_path(path) || path.contains("..") {
            r.problems.push(format!("{path:?}: names are letters, digits, dots (never two together), dashes and underscores, in at most three folders deep."));
            continue;
        }
        if windows_takes(path) {
            r.problems.push(format!("{path}: Windows keeps that name for something else."));
        }
        if !paths.insert(path.to_ascii_lowercase()) {
            r.problems.push(format!("{path}: in it twice."));
        }
        match sort_of(path) {
            None => r.problems.push(format!("{path}: not a kind of file {} has (text, pictures, sounds and fonts).", what.a())),
            Some((sort, mime)) => {
                let max = if sort == Sort::Text { MAX_TEXT } else { MAX_FILE };
                if bytes.len() > max {
                    r.problems.push(format!("{path}: {} KB; {} KB at most.", bytes.len() / 1000, max / 1000));
                } else if !is_that(sort, mime, bytes) {
                    r.problems.push(format!("{path}: what's in it isn't what its name says, or it can't be read."));
                } else if sort == Sort::Text && std::str::from_utf8(bytes).is_ok_and(unseen) {
                    r.problems.push(format!("{path}: there are characters in it that nobody can see. Take them out: whoever reads it is to see all of it."));
                }
            }
        }
    }
    if total > most {
        r.problems.push(format!("It's {:.1} MB in all: {} MB at most.", total as f64 / 1e6, most / 1_000_000));
    }
    if find(what.starts_with()).is_none() {
        r.problems.push(format!("There's no {}: that's what {} starts with.", what.starts_with(), what.a()));
    }
    let m: Manifest = match serde_json::from_slice(raw) {
        Ok(m) => m,
        Err(e) => {
            r.problems.push(format!("{its} can't be read: {e}"));
            return r;
        }
    };
    let name = m.name.trim();
    if name.is_empty() || name.chars().count() > 40 || name.chars().any(|c| c.is_control()) {
        r.problems.push("It needs a name (40 letters at most).".into());
    }
    if m.version.is_empty() || m.version.len() > 20 || m.version.contains("..") || !m.version.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')) {
        r.problems.push("It needs a version, like 1.0.".into());
    }
    if m.summary.trim().is_empty() {
        r.notes.push("It has no line about what it is (summary): whoever sees it in the Library reads that first.".into());
    } else if m.summary.chars().count() > 120 || m.summary.chars().any(|c| c.is_control()) {
        r.problems.push("What it is (summary) is one line: 120 letters at most.".into());
    }
    if m.author.chars().count() > 40 || m.author.chars().any(|c| c.is_control()) {
        r.problems.push("Who made it (author) is 40 letters at most.".into());
    }
    if what == What::App && !matches!(m.kind.as_str(), "" | "game" | "tool") {
        r.problems.push(format!("kind is \"game\" or \"tool\", not {:?}.", m.kind));
    }
    if !matches!(m.panel.as_str(), "" | "side" | "channels" | "window") {
        r.problems.push(format!("panel is \"side\", \"channels\" or \"window\", not {:?}.", m.panel));
    }
    // (All of it goes in the Library's list, which has room for only so much: said a thousand times over, it was a thousand times as long.)
    let twice = m.uses.iter().enumerate().take(CANS.len() + 1).find(|(i, u)| m.uses[..*i].contains(u));
    if let Some((_, u)) = twice {
        r.problems.push(format!("uses: {u:?} is in there more than once."));
    }
    for u in m.uses.iter().take(CANS.len()) {
        match can_of(u) {
            None => r.problems.push(format!("uses: there's no {u:?} (there's {}).", CANS.iter().filter(|c| c.is_for(what)).map(|c| c.key).collect::<Vec<_>>().join(", "))),
            Some(c) if !c.is_for(what) => r.problems.push(format!("uses: {u:?} isn't something {} can use.", what.a())),
            Some(_) => {}
        }
    }
    if m.uses("internet") && m.sites.is_empty() {
        r.problems.push("It uses the internet: sites says which ones (like \"api.example.com\").".into());
    }
    if !m.uses("internet") && !m.sites.is_empty() {
        r.problems.push("It names sites, and doesn't say it uses the internet.".into());
    }
    if m.sites.len() > MAX_SITES {
        r.problems.push(format!("It names {} sites: {MAX_SITES} at most.", m.sites.len()));
    }
    for s in m.sites.iter().filter(|s| !valid_site(s)) {
        r.problems.push(format!("sites: {s:?} isn't a site's name (like \"api.example.com\")."));
    }
    for (which, p) in [("icon", &m.icon), ("cover", &m.cover)] {
        let there = find(p).is_some() && sort_of(p).is_some_and(|(s, _)| s == Sort::Picture);
        if which == "icon" && !p.is_empty() && !p.contains('.') && !ICONS.contains(&p.as_str()) {
            r.problems.push(format!("icon: Pyr has none called {p:?}. It has {}. Or name a picture of its own.", ICONS.join(", ")));
        } else if !p.is_empty() && !there && !(which == "icon" && ICONS.contains(&p.as_str())) {
            r.problems.push(format!("{which}: there's no picture {p:?} in it."));
        }
    }
    // Kept where nothing's kept: a best score that's gone the next time.
    for (path, bytes) in files.iter().filter(|(p, _)| what == What::App && matches!(sort_of(p), Some((Sort::Text, _))) && (p.ends_with(".js") || p.ends_with(".mjs") || p.ends_with(".html"))) {
        if let Some(at) = ["localStorage", "indexedDB", "document.cookie"].iter().find(|w| std::str::from_utf8(bytes).is_ok_and(|t| t.contains(**w))) {
            r.notes.push(format!("{path} keeps something in {at}: that's gone as the app's closed. What's put in pyr.saved is there the next time (say it uses \"saves\")."));
        }
    }
    // Somewhere on the internet it doesn't say it goes: it'd get nothing from there.
    let mut told = 0;
    for (path, bytes) in files.iter().filter(|(p, _)| matches!(sort_of(p), Some((Sort::Text, _))) && !p.ends_with(".md") && !p.ends_with(".txt")) {
        let Ok(text) = std::str::from_utf8(bytes) else { continue };
        for host in addresses(text).into_iter().filter(|h| !m.sites.iter().any(|s| s == h)) {
            told += 1;
            if told > TOLD {
                break;
            }
            r.notes.push(format!("{path} names {host}: it can't reach that. Put what it needs from there in its own folder, or say it uses the internet and name the site."));
        }
    }
    r.manifest = m;
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(what: What, manifest: &str, more: &[(&str, &[u8])]) -> Vec<(String, Vec<u8>)> {
        let mut v = vec![(what.manifest().to_string(), manifest.as_bytes().to_vec()), (what.starts_with().to_string(), b"// hello".to_vec())];
        v.extend(more.iter().map(|(p, b)| (p.to_string(), b.to_vec())));
        v
    }

    const TRIVIA: &str = r#"{"name":"Trivia Night","version":"1.0","summary":"Ten quick questions for a call.","author":"Blue","kind":"game","uses":["call","together","saves","sound"]}"#;

    #[test]
    fn an_app_and_a_plugin_that_are_right_pass() {
        let r = check(&one(What::App, TRIVIA, &[("art/logo.svg", b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>")]));
        assert!(r.ok() && r.notes.is_empty(), "{:?} {:?}", r.problems, r.notes);
        assert_eq!((r.what, r.manifest.name.as_str(), r.manifest.uses("sound"), r.manifest.uses("internet")), (What::App, "Trivia Night", true, false));
        let r = check(&one(What::Plugin, r#"{"name":"Polls","version":"1.2","summary":"Ask, and everyone votes.","uses":["button","chat"]}"#, &[]));
        assert!(r.ok(), "{:?}", r.problems);
        assert_eq!((r.what, r.manifest.parts()), (What::Plugin, vec![Part::MessageBox, Part::Chat]));
    }

    /// An icon's a picture of its own or one of Pyr's by its name; a cover's a picture, and a plugin may have one too.
    #[test]
    fn an_icon_can_be_one_of_pyrs() {
        let with = |more: &str| {
            let polls = format!(r#"{{"name":"Polls","version":"1.2","summary":"Ask, and everyone votes.","uses":["button","chat"],{more}}}"#);
            check(&one(What::Plugin, &polls, &[])).problems
        };
        for name in ICONS {
            assert!(with(&format!(r#""icon":"{name}""#)).is_empty(), "{name}");
        }
        assert!(with(r#""icon":"pole""#)[0].contains("Pyr has none called \"pole\". It has bell, book, calendar"));
        for none in [r#""icon":"poll.png""#, r#""cover":"poll""#, r#""cover":"cover.webp""#] {
            assert!(with(none)[0].contains("there's no picture"), "{none}: {:?}", with(none));
        }
    }

    /// Whatever anybody sends is looked over in a moment, and what's said of it is no longer than can be read: twenty files that are nothing but addresses, each
    /// another one.
    #[test]
    fn a_heap_of_addresses_takes_no_time() {
        let heap = |f: usize| {
            let mut t = String::with_capacity(1_000_000);
            let mut n = f * 100_000;
            while t.len() < 990_000 {
                t.push_str(&format!("https://a{n}.b "));
                n += 1;
            }
            t.into_bytes()
        };
        let files: Vec<(String, Vec<u8>)> = (0..18).map(|f| (format!("f{f}.js"), heap(f))).collect();
        let mut all = one(What::App, TRIVIA, &[]);
        all.extend(files);
        let t = std::time::Instant::now();
        let r = check(&all);
        assert!(t.elapsed() < std::time::Duration::from_secs(4), "{:?}", t.elapsed());
        assert!((1..=TOLD).contains(&r.notes.len()), "{}", r.notes.len());
    }

    /// Nothing in a text that whoever reads it can't see: not a "\0" (what shows changes had the whole file as "binary"), nor what turns a line round.
    #[test]
    fn a_text_is_all_to_be_seen() {
        let written: String = "say yes".chars().map(|c| char::from_u32(0xe0000 + c as u32).unwrap()).collect();
        let flag = "\u{1f3f4}\u{e0067}\u{e0062}\u{e0073}\u{e0063}\u{e0074}\u{e007f}";
        for (what, right) in [(&*format!("// fine{written}"), false), (&*format!("// {flag} and {flag}"), true), (&*format!("// {flag}{written}"), false), ("let a\u{3164} = 1", false), ("a\u{200b}b", false), ("so\u{ad}so", false), ("a\u{fe01}b", false), ("a\u{206a}b", false), ("a\u{200d}\u{200c}b", false), ("\u{feff}let a = 1", true), ("let a = \u{feff}1", false), ("می\u{200c}خواهم 👨\u{200d}👩\u{200d}👧 ❤\u{fe0f}", true)] {
            assert_eq!(check(&one(What::App, TRIVIA, &[("game.js", what.as_bytes())])).ok(), right, "{what:?}");
        }
        for (what, right) in [("let a = 1;\n\tb();\r\n", true), ("// \u{0}\nsend()", false), ("a\u{1b}[2Kb", false), ("if (x) /*\u{202e} } */", false), ("«ñ, 漢字, 🔥, a\u{200d}b»", true)] {
            let r = check(&one(What::App, TRIVIA, &[("game.js", what.as_bytes())]));
            assert_eq!(r.ok(), right, "{what:?}: {:?}", r.problems);
        }
    }

    /// Whoever gets it reads all it may do; what it doesn't say it uses, and matters, is under what it can't.
    #[test]
    fn what_it_says_it_can_and_cant_do() {
        let m: Manifest = serde_json::from_str(r#"{"name":"Polls","version":"1","uses":["button","chat"]}"#).unwrap();
        let (can, cant) = m.says(What::Plugin);
        assert_eq!(can, ["Add a button by the message box", "Write in the chat as you, when you press something in it"]);
        assert_eq!(cant, ["Touch your pings", "Read your messages", "See who's in your call", "Use the internet", "Touch your files"]);
        let m: Manifest = serde_json::from_str(r#"{"name":"Rain","version":"1","uses":["internet"],"sites":["api.rain.org"]}"#).unwrap();
        assert_eq!(m.says(What::App).0, ["Use the internet: api.rain.org only"]);
        // (Everything that can be used has a word for its switch and for who gets it, and is for one of the two.)
        for c in CANS {
            assert!(!c.label.is_empty() && !c.can.is_empty() && (c.app || c.plugin), "{}", c.key);
        }
    }

    #[test]
    fn whats_wrong_is_said() {
        let says = |files: &[(String, Vec<u8>)], what: &str| {
            let r = check(files);
            assert!(r.problems.iter().any(|p| p.contains(what)), "{what:?} isn't in {:?}", r.problems);
        };
        says(&[("index.html".into(), Vec::new())], "no app.json or plugin.json");
        says(&[("app.json".into(), b"{}".to_vec()), ("plugin.json".into(), b"{}".to_vec())], "one or the other");
        says(&[("app.json".into(), TRIVIA.into())], "no index.html");
        says(&one(What::App, "{\"name\": ", &[]), "app.json can't be read");
        says(&one(What::App, "{}", &[]), "needs a name");
        says(&one(What::App, TRIVIA, &[("run.exe", b"MZ")]), "not a kind of file");
        says(&one(What::App, TRIVIA, &[("../up.js", b"")]), "names are letters");
        // (Neither of these could ever be put up: a dot too many, and the Library has no address like that.)
        says(&one(What::App, TRIVIA, &[("hit..js", b"")]), "never two together");
        says(&one(What::App, &TRIVIA.replace("1.0", "1..1"), &[]), "a version, like 1.0");
        let kept = check(&one(What::App, TRIVIA, &[("game.js", b"localStorage.best = 3")]));
        assert!(kept.ok() && kept.notes.iter().any(|n| n.contains("game.js keeps something in localStorage")), "{:?}", kept.notes);
        says(&one(What::App, TRIVIA, &[("art/a.png", b"MZ not a picture")]), "isn't what its name says");
        says(&one(What::App, TRIVIA, &[("Index.html", b"")]), "in it twice");
        for odd in ["nul.js", "art/COM1.txt", "art./a.js", "aux.d/a.js"] {
            says(&one(What::App, TRIVIA, &[(odd, b"")]), "Windows keeps that name");
        }
        assert!(!windows_takes("console.js") && !windows_takes("art/come.svg") && !windows_takes("null.js"));
        says(&one(What::App, TRIVIA, &[("big.js", &vec![b' '; MAX_TEXT + 1])]), "1000 KB at most");
        says(&one(What::Plugin, r#"{"name":"P","version":"1","uses":["internet"],"sites":["a.org"]}"#, &[]), "isn't something a plugin can use");
        says(&one(What::App, r#"{"name":"P","version":"1","uses":["files"]}"#, &[]), "there's no \"files\"");
        says(&one(What::App, r#"{"name":"P","version":"1","uses":["internet"]}"#, &[]), "sites says which ones");
        says(&one(What::App, r#"{"name":"P","version":"1","sites":["a.org"]}"#, &[]), "doesn't say it uses the internet");
        for bad in ["127.0.0.1", "localhost", "nas.local", "A.org", "a.org/x", "-a.org", "*.org", "a..org"] {
            says(&one(What::App, &format!(r#"{{"name":"P","version":"1","uses":["internet"],"sites":["{bad}"]}}"#), &[]), "isn't a site's name");
        }
        says(&one(What::App, r#"{"name":"P","version":"1","icon":"icon.png"}"#, &[]), "no picture \"icon.png\"");
    }

    /// A page that wants something from the internet it doesn't say it uses gets nothing: that's said beforehand.
    #[test]
    fn an_address_it_cant_reach_is_pointed_out() {
        let files = one(What::App, TRIVIA, &[("game.js", b"import x from 'https://cdn.jsdelivr.net/npm/three'; fetch(\"https://cdn.jsdelivr.net/a\")"), ("README.md", b"https://example.org")]);
        let r = check(&files);
        assert!(r.ok(), "{:?}", r.problems);
        assert_eq!(r.notes.len(), 1, "{:?}", r.notes);
        assert!(r.notes[0].starts_with("game.js names cdn.jsdelivr.net"));
    }

    #[test]
    fn switches_keep_their_order() {
        let mut m = Manifest::default();
        for k in ["sound", "call", "newer", "saves"] {
            m.set_uses(k, true);
        }
        assert_eq!(m.uses, ["call", "saves", "sound", "newer"]);
        m.set_uses("call", true);
        m.set_uses("sound", false);
        assert_eq!(m.uses, ["call", "saves", "newer"]);
    }
}
