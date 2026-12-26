//! How a page in a browser and Pyr talk: a door on this PC alone, for that page alone.
//!
//! The page is asked of `http://127.0.0.1:<port>/<word>/player`, and answered from here, once; what it says comes to
//! `say`, and what it's told is a line on `hear`, which stays open. The port's any that's free, and the word is made
//! up each time: a page in another browser can't tell what it is, and without it there's nothing here. Those last
//! two go by another word, which only the page is given: the first is on the browser's command line, for everyone
//! on the PC to read. YouTube, whose player's in the page, is told the address without either.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use parking_lot::Mutex;

use super::{App, NOT_THESE};

/// What it says goes to `<what>` here: each thing once the one before has come.
macro_rules! post {
    ($what:literal) => {
        concat!(r#"(() => { let last = Promise.resolve(); return (t) => { last = last.then(() => fetch("/{word}/"#, $what, r#"", { method: "POST", body: String(t) })).catch(() => {}); }; })()"#)
    };
}
/// `tell(...)` in the page.
pub const TELL: &str = post!("say");
/// What an app's page may do besides, as a page in a box of its own: run its scripts, be typed in and played in, and ask for a link to be opened. Not put files on the
/// person's PC, nor open a box of the browser's.
const SEALED: &str = "sandbox allow-scripts allow-same-origin allow-forms allow-pointer-lock allow-popups";
/// What's added to a page: it hears what it's told, and says when something in it fills the screen.
const EARS: &str = concat!(
    r#"<script>
new EventSource("/{word}/hear").onmessage = (e) => (0, eval)(JSON.parse(e.data));
{ const full = "#,
    post!("full"),
    r#"; document.addEventListener("fullscreenchange", () => full(document.fullscreenElement ? "on" : "off")); }
</script>"#
);
/// How many rows that puts before an app's page.
pub const ROWS: usize = 3;
/// The longest thing it can say, and as much of what comes with a request as is read. (An app has its own saves to say.)
const LONGEST: u64 = 16 << 10;
const LONGEST_OF_AN_APP: u64 = 3 << 20;
/// No more than this many are heard at once, and none for longer than this.
const MOST: usize = 32;
const PATIENCE: Duration = Duration::from_secs(10);

/// What came through it.
pub enum Came {
    /// The page was asked for.
    Asked,
    Said(String),
    /// Something in it fills the screen, or doesn't any more.
    Full(bool),
}

pub struct Door {
    inside: Arc<Inside>,
    port: u16,
}

struct Inside {
    /// The word for the page, and the one for all the page does.
    word: String,
    its: String,
    page: String,
    /// Or an app's files, each to be had by its name, as often as it's asked for.
    app: Option<Arc<Mutex<App>>>,
    given: AtomicBool,
    port: u16,
    /// Where the page hears what it's told, once it does; and what it's to be told till then.
    ears: Mutex<(Option<TcpStream>, Vec<String>)>,
    shut: AtomicBool,
    heard: AtomicUsize,
}

impl Door {
    /// Opens it for `page`. (`{origin}` in it is the address it has here, as a link writes one.)
    pub fn open(page: &str, came: impl Fn(Came) + Send + Sync + 'static) -> std::io::Result<Self> {
        Self::made(page, None, came)
    }

    /// Opens it for an app: its first page, and any file of it.
    pub fn app(app: Arc<Mutex<App>>, came: impl Fn(Came) + Send + Sync + 'static) -> std::io::Result<Self> {
        Self::made("", Some(app), came)
    }

    fn made(page: &str, app: Option<Arc<Mutex<App>>>, came: impl Fn(Came) + Send + Sync + 'static) -> std::io::Result<Self> {
        let at = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = at.local_addr()?.port();
        let mut any = [0u8; 32];
        std::fs::File::open("/dev/urandom")?.read_exact(&mut any)?;
        let [word, its] = [&any[..16], &any[16..]].map(|b| b.iter().map(|b| format!("{b:02x}")).collect::<String>());
        let page = (page.to_string() + EARS).replace("{origin}", &format!("http%3A%2F%2F127.0.0.1%3A{port}")).replace("{word}", &its);
        let inside = Arc::new(Inside { word, its, page, app, given: AtomicBool::new(false), port, ears: Mutex::default(), shut: AtomicBool::new(false), heard: AtomicUsize::new(0) });
        let (i, came) = (inside.clone(), Arc::new(came));
        std::thread::Builder::new().name("pyr-web-door".into()).spawn(move || {
            for s in at.incoming() {
                if i.shut.load(Ordering::Acquire) {
                    return;
                }
                // (None to be had just now, with too many files open, say: again in a moment, not at once and at once.)
                let Ok(s) = s else {
                    std::thread::sleep(Duration::from_millis(100));
                    continue;
                };
                if i.heard.fetch_add(1, Ordering::AcqRel) >= MOST {
                    i.heard.fetch_sub(1, Ordering::AcqRel);
                    continue;
                }
                let (hears, came) = (i.clone(), came.clone());
                let heard = std::thread::Builder::new().name("pyr-web-hear".into()).spawn(move || {
                    let _ = hears.answer(s, came.as_ref());
                    hears.heard.fetch_sub(1, Ordering::AcqRel);
                });
                if heard.is_err() {
                    i.heard.fetch_sub(1, Ordering::AcqRel);
                }
            }
        })?;
        Ok(Self { inside, port })
    }

    /// Where the page is.
    pub fn at(&self) -> String {
        format!("http://127.0.0.1:{}/{}/player", self.port, self.inside.word)
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// Has an app begin again from its first page. (Not the one it's at: that may be another of its own.)
    pub fn begin(&self) {
        self.tell(&format!("location.replace('/{}/its/')", self.inside.its));
    }

    /// Whether its page is there to hear anything: a line that's been closed says so.
    pub fn hears(&self) -> bool {
        let mut ears = self.inside.ears.lock();
        let there = ears.0.as_ref().is_some_and(|s| {
            let more = s.set_nonblocking(true).and_then(|()| s.peek(&mut [0]));
            let _ = s.set_nonblocking(false);
            matches!(more, Ok(1..)) || matches!(more, Err(e) if e.kind() == std::io::ErrorKind::WouldBlock)
        });
        if !there {
            ears.0 = None;
        }
        there
    }

    /// Has a line of the page's own language run in it (once it's there, if it isn't yet).
    pub fn tell(&self, line: &str) {
        let line = format!("data: {}\n\n", serde_json::Value::from(line));
        let mut ears = self.inside.ears.lock();
        if !ears.0.as_mut().is_some_and(|s| s.write_all(line.as_bytes()).is_ok()) {
            ears.0 = None;
            ears.1.push(line);
        }
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        self.inside.shut.store(true, Ordering::Release);
        self.inside.ears.lock().0 = None;
        // (It's waiting for somebody to come: that's all it takes for it to see it's shut.)
        let _ = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, self.port)), Duration::from_millis(200));
    }
}

/// What someone asks, and not a moment after that: however slowly it comes.
struct Till(TcpStream, Instant);

impl Read for Till {
    fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
        let left = self.1.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        self.0.set_read_timeout(Some(left))?;
        self.0.read(to)
    }
}

impl Inside {
    fn answer(&self, mut s: TcpStream, came: &(impl Fn(Came) + ?Sized)) -> std::io::Result<()> {
        s.set_write_timeout(Some(Duration::from_secs(5)))?;
        let longest = if self.app.is_some() { LONGEST_OF_AN_APP } else { LONGEST };
        let mut r = BufReader::new(Till(s.try_clone()?, Instant::now() + PATIENCE).take(longest));
        let (mut line, mut first, mut long, mut host) = (String::new(), String::new(), 0u64, false);
        loop {
            line.clear();
            if r.read_line(&mut line)? == 0 {
                return Ok(());
            }
            let l = line.trim_end();
            if first.is_empty() {
                if l.is_empty() {
                    return Ok(());
                }
                first = l.to_string();
            } else if l.is_empty() {
                break;
            } else if let Some((k, v)) = l.split_once(':') {
                match k.to_ascii_lowercase().as_str() {
                    "content-length" => long = v.trim().parse().unwrap_or(0),
                    // (An address of someone else's that leads here isn't this one.)
                    "host" => host = v.trim() == format!("127.0.0.1:{}", self.port),
                    _ => {}
                }
            }
        }
        let mut words = first.split(' ');
        let (how, to) = (words.next().unwrap_or_default(), words.next().unwrap_or_default());
        let (word, what) = to.strip_prefix('/').and_then(|t| t.split_once('/')).filter(|_| host).unwrap_or_default();
        let mut said = String::new();
        if how == "POST" {
            r.take(long.min(longest)).read_to_string(&mut said)?;
        }
        if let (Some(app), "GET") = (&self.app, how) {
            if what == "player" && word == self.word && !self.given.swap(true, Ordering::AcqRel) {
                came(Came::Asked);
                return write!(s, "HTTP/1.1 302 Found\r\nLocation: /{}/its/\r\nContent-Length: 0\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", self.its);
            }
            if let Some(path) = what.strip_prefix("its/").filter(|_| word == self.its) {
                // (The ears are only for the app's own page, not for one that's inside it.)
                let ears = EARS.replacen("<script>", "<script>if (window === window.top) {", 1).replacen("</script>", "}</script>", 1).replace("{word}", &self.its);
                let (found, policy) = {
                    let app = app.lock();
                    (app.file(path, &ears, Some(&self.its)), format!("{}; {SEALED}", app.policy(&format!("http://127.0.0.1:{}", self.port))))
                };
                let (code, (mime, bytes)) = found.map_or(("404 Not Found", ("text/plain", Vec::new())), |f| ("200 OK", f));
                write!(
                    s,
                    "HTTP/1.1 {code}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nContent-Security-Policy: {}\r\n{NOT_THESE}\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
                    bytes.len(),
                    policy
                )?;
                return s.write_all(&bytes);
            }
        }
        // (These are from the app's own address too, so they're told as much as its pages: with one of them in a frame, a script of the app's was in there with nothing
        // keeping it to its sites.)
        let shut = if self.app.is_some() { format!("Content-Security-Policy: default-src 'none'; sandbox\r\n{NOT_THESE}\r\n") } else { String::new() };
        let mut reply = |code: &str, kind: &str, body: &str| write!(s, "HTTP/1.1 {code}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n{shut}Cache-Control: no-store\r\nConnection: close\r\n\r\n{body}", body.len());
        match (how, what) {
            ("GET", "player") if word == self.word && self.app.is_none() && !self.given.swap(true, Ordering::AcqRel) => {
                came(Came::Asked);
                reply("200 OK", "text/html; charset=utf-8", &self.page)
            }
            ("POST", "say") if word == self.its => {
                came(Came::Said(said));
                reply("204 No Content", "text/plain", "")
            }
            ("POST", "full") if word == self.its => {
                came(Came::Full(said == "on"));
                reply("204 No Content", "text/plain", "")
            }
            ("GET", "hear") if word == self.its => {
                let mut ears = self.ears.lock();
                write!(s, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n{shut}Cache-Control: no-store\r\nConnection: keep-alive\r\n\r\n")?;
                for line in std::mem::take(&mut ears.1) {
                    s.write_all(line.as_bytes())?;
                }
                ears.0 = Some(s);
                Ok(())
            }
            _ => reply("404 Not Found", "text/plain", ""),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn ask(door: &Door, what: &str) -> String {
        let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, door.port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let _ = s.write_all(what.as_bytes());
        let mut all = String::new();
        let _ = s.read_to_string(&mut all);
        all
    }

    /// The page, once, and what it says, for whoever knows the words, and nothing for anybody else.
    #[test]
    fn only_who_knows_the_word_gets_in() {
        let (tx, rx) = mpsc::channel();
        let door = Door::open("<!doctype html><p>{origin}", move |c| {
            let _ = tx.send(match c {
                Came::Asked => "asked".to_string(),
                Came::Said(s) => format!("said {s}"),
                Came::Full(on) => format!("full {on}"),
            });
        })
        .unwrap();
        let (port, word, its) = (door.port, door.inside.word.clone(), door.inside.its.clone());
        assert_ne!(word, its);
        assert_eq!((word.len(), door.at()), (32, format!("http://127.0.0.1:{port}/{word}/player")));
        let host = format!("Host: 127.0.0.1:{port}\r\n");
        let page = ask(&door, &format!("GET /{word}/player HTTP/1.1\r\n{host}\r\n"));
        assert!(page.starts_with("HTTP/1.1 200 OK\r\n") && page.contains(&format!("<p>http%3A%2F%2F127.0.0.1%3A{port}<script>")) && page.contains(&its) && !page.contains(&word), "{page}");
        assert!(ask(&door, &format!("POST /{its}/say HTTP/1.1\r\n{host}Content-Length: 7\r\n\r\nstate 1")).starts_with("HTTP/1.1 204"));
        assert!(ask(&door, &format!("POST /{its}/full HTTP/1.1\r\n{host}content-length: 2\r\n\r\non")).starts_with("HTTP/1.1 204"));
        for wrong in [
            // (Again: whoever read it off the command line.)
            format!("GET /{word}/player HTTP/1.1\r\n{host}\r\n"),
            format!("POST /{word}/say HTTP/1.1\r\n{host}Content-Length: 4\r\n\r\nhaha"),
            format!("GET /{word}/hear HTTP/1.1\r\n{host}\r\n"),
            format!("GET /{its}/player HTTP/1.1\r\n{host}\r\n"),
            format!("GET /player HTTP/1.1\r\n{host}\r\n"),
            format!("GET /{}/player HTTP/1.1\r\n{host}\r\n", "0".repeat(32)),
            format!("GET /{word}player HTTP/1.1\r\n{host}\r\n"),
            format!("POST /{its}/say HTTP/1.1\r\nContent-Length: 4\r\n\r\nhaha"),
            format!("POST /{its}/say HTTP/1.1\r\nHost: evil.example:{port}\r\nContent-Length: 4\r\n\r\nhaha"),
            format!("GET /{word}/../../etc/passwd HTTP/1.1\r\n{host}\r\n"),
            format!("POST /0/say HTTP/1.1\r\n{host}Content-Length: 4\r\n\r\nhaha"),
            format!("GET /{its}/say HTTP/1.1\r\n{host}\r\n"),
        ] {
            assert!(ask(&door, &wrong).starts_with("HTTP/1.1 404"), "{wrong}");
        }
        // (Nonsense, and far too much of it.)
        assert_eq!([ask(&door, "\r\n\r\n"), ask(&door, &"x".repeat(100_000))], ["", ""]);
        assert_eq!(rx.try_iter().collect::<Vec<_>>(), ["asked", "said state 1", "full true"]);
    }

    /// Everything an app's page can get from here comes with what it may do, what isn't one of its files too: a page of the app's could be put round any answer, and
    /// a script run in there with nothing to keep it in.
    #[test]
    fn no_answer_is_without_its_rules() {
        let app = App { files: [("index.html".to_string(), ("text/html; charset=utf-8", b"<p>hello".to_vec())), ("a.js".to_string(), ("text/javascript", b"1".to_vec()))].into(), bridge: String::new(), sites: Vec::new(), sound: false };
        let door = Door::app(Arc::new(Mutex::new(app)), |_| {}).unwrap();
        let (word, its, host) = (door.inside.word.clone(), door.inside.its.clone(), format!("Host: 127.0.0.1:{}\r\n", door.port));
        assert!(ask(&door, &format!("GET /{word}/player HTTP/1.1\r\n{host}\r\n")).starts_with("HTTP/1.1 302"));
        for (what, long) in [("its/", ""), ("its/a.js", ""), ("its/none.png", ""), ("say", ""), ("nothing", ""), ("full", "")] {
            let a = ask(&door, &format!("GET /{its}/{what} HTTP/1.1\r\n{host}{long}\r\n"));
            let head = a.split("\r\n\r\n").next().unwrap_or_default();
            assert!(head.contains("Content-Security-Policy: default-src 'none'") && head.contains("; sandbox") && head.contains(NOT_THESE), "{what}: {head}");
            assert!(!head.contains("allow-downloads") && !head.contains("allow-modals"), "{what}: {head}");
        }
        let a = ask(&door, &format!("POST /{its}/say HTTP/1.1\r\n{host}Content-Length: 2\r\n\r\nhi"));
        assert!(a.starts_with("HTTP/1.1 204") && a.contains("default-src 'none'; sandbox"), "{a}");
        let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, door.port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        write!(s, "GET /{its}/hear HTTP/1.1\r\n{host}\r\n").unwrap();
        let mut head = String::new();
        let mut r = BufReader::new(s);
        while !head.ends_with("\r\n\r\n") {
            assert!(r.read_line(&mut head).unwrap() > 0, "{head}");
        }
        assert!(head.contains("default-src 'none'; sandbox"), "{head}");
    }

    /// The rows that are put before an app's page are as many as it's said there are: where something went wrong is counted by them.
    #[test]
    fn the_ears_are_so_many_rows() {
        assert_eq!(EARS.matches('\n').count(), ROWS);
    }

    /// What it's told before it listens it hears first, and each line comes whole, whatever's in it.
    #[test]
    fn what_its_told_comes_in_order_and_whole() {
        let door = Door::open("", |_| {}).unwrap();
        door.tell("one()");
        door.tell("two(\"a\nb\")");
        let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, door.port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        write!(s, "GET /{}/hear HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n", door.inside.its, door.port).unwrap();
        let mut r = BufReader::new(s);
        let mut next = || {
            let mut l = String::new();
            while !l.starts_with("data: ") {
                l.clear();
                assert!(r.read_line(&mut l).unwrap() > 0);
            }
            serde_json::from_str::<String>(l["data: ".len()..].trim_end()).unwrap()
        };
        assert_eq!([next(), next()], ["one()", "two(\"a\nb\")"]);
        door.tell("three()");
        assert_eq!(next(), "three()");
        // Shut, it's let go of, and nobody else gets in.
        let port = door.port;
        drop(door);
        let mut rest = String::new();
        assert!(matches!(r.read_to_string(&mut rest), Ok(n) if n <= 2), "{rest:?}");
        std::thread::sleep(Duration::from_millis(100));
        assert!(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_err());
    }
}
