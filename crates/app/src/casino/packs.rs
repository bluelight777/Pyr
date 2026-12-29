//! (0.18) The slots' pictures, films and sounds. Each machine's are in one file, its pack, that's fetched the first time it's played (`pyr_stage::files`): all of them are 250 MB, and in
//! Pyr itself every update would be that much bigger for everybody, whatever they play.
//!
//! With the casino open the others come by themselves, one after another and gently, so that a machine's there before I am. What's come is kept, in the folder `slots` beside the Library's,
//! and it's looked over (its length and its SHA-256, which are in Pyr itself) before it's used.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use pyr_proto::release::sha256_hex;
use pyr_stage::files::{PACKS, Pack};

use crate::plugins::install;

/// Where they are (`PYR_SLOTS_URL` overrides it, for testing). They're put there by scripts/make-release.sh.
const URL: &str = "https://pyr.gg/library/slots";
/// The casino's been open for this long before one's fetched that nobody has asked for.
const SETTLED: Duration = Duration::from_secs(2);
/// One that couldn't be had is asked for again after this long, if I'm waiting for it; and for this long after it nothing's fetched that I'm not waiting for.
const AGAIN: Duration = Duration::from_secs(15);
const REST: Duration = Duration::from_secs(120);
/// One I'm waiting for, and nothing more of it has come for so long: the line's dead (a laptop that slept, a wireless that went), and it's asked for anew.
const STALLED: Duration = Duration::from_secs(20);

/// How many bytes a second one's fetched with at the most. (None: as fast as it comes.) A call goes first: its voices come down the same line.
fn pace(wanted: bool, others_wait: bool, call: bool) -> Option<u64> {
    match (wanted, others_wait, call) {
        (true, _, false) => None,
        (true, _, true) => Some(3_000_000),
        (false, true, _) => Some(100_000),
        (false, false, false) => Some(4_000_000),
        (false, false, true) => Some(400_000),
    }
}

/// The longest it waits between two pieces of one: I may want it in the meantime.
const PAUSE: f64 = 0.4;

/// Keeps a download to a pace: how far ahead of that it is, in seconds.
struct Paced {
    ahead: f64,
    last: Instant,
}

impl Paced {
    /// `n` more bytes have come: how long it's to wait before it takes any more.
    fn waits(&mut self, n: u64, pace: Option<u64>, now: Instant) -> Duration {
        let went = now.duration_since(self.last).as_secs_f64();
        self.last = now;
        let Some(pace) = pace else {
            self.ahead = 0.0;
            return Duration::ZERO;
        };
        // (What it was too slow for a while ago isn't made up for all at once.)
        self.ahead = ((self.ahead - went).max(-0.1) + n as f64 / pace as f64).min(PAUSE);
        Duration::from_secs_f64(self.ahead.max(0.0))
    }
}

/// One that's on its way.
struct Coming {
    begun: Instant,
    /// When the last of it came, in milliseconds since then.
    last: AtomicU64,
    /// How much of it has come (nothing, as long as it isn't known whether it's kept already).
    came: AtomicU64,
    /// It's being fetched: it wasn't here.
    fetched: AtomicBool,
    /// I'm waiting for it.
    wanted: AtomicBool,
    /// One before it stalled: if this one does too, that's said.
    again: bool,
}

impl Coming {
    fn new(wanted: bool, again: bool) -> Coming {
        Coming { begun: Instant::now(), last: AtomicU64::new(0), came: AtomicU64::new(0), fetched: AtomicBool::new(false), wanted: AtomicBool::new(wanted), again }
    }

    fn stalled(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.begun + Duration::from_millis(self.last.load(Relaxed))) >= STALLED
    }
}

enum At {
    /// It's in the folder, as far as its length says. It's looked over when it's wanted.
    Kept,
    Comes(Arc<Coming>),
    /// It couldn't be had, then.
    No(Instant),
}

/// How far one is that I'm waiting for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seen {
    /// It's here in a moment: it only has to be looked over.
    Soon,
    /// It's being fetched, and this much of it has come (0 to 1).
    Comes(f32),
    /// It couldn't be had. It's asked for again by itself in this many seconds.
    No(u64),
}

/// What comes of one that nobody's waiting for, with no room for it in the folder.
const NO_ROOM: &str = "the folder's full: it waits till it's opened";

pub struct Packs {
    all: &'static [Pack],
    dir: PathBuf,
    url: String,
    at: Mutex<HashMap<&'static str, At>>,
    /// Since when the casino's been open, and when that was last said.
    open: Mutex<Option<(Instant, Instant)>>,
    /// I'm in a call.
    call: AtomicBool,
    /// There was no room for one in the folder: none's fetched any more that nobody's waiting for.
    full: AtomicBool,
}

/// All of this Pyr's.
pub fn the(config_dir: &Path) -> &'static Packs {
    static THE: OnceLock<Packs> = OnceLock::new();
    THE.get_or_init(|| {
        let url = pyr_proto::env_var("SLOTS_URL").unwrap_or_else(|| URL.to_string());
        let packs = Packs::new(&PACKS, install::plugins_dir(config_dir).with_file_name("slots"), url);
        packs.clears();
        packs
    })
}

impl Packs {
    fn new(all: &'static [Pack], dir: PathBuf, url: String) -> Packs {
        Packs { all, dir, url, at: Mutex::default(), open: Mutex::default(), call: AtomicBool::new(false), full: AtomicBool::new(false) }
    }

    /// Those of Pyrs before this one go: nothing asks for them any more. (On a thread of its own; one that another Pyr's still using stays till the next time.)
    fn clears(&self) {
        if self.all.is_empty() {
            return;
        }
        let (dir, mine): (PathBuf, Vec<String>) = (self.dir.clone(), self.all.iter().map(Pack::file).collect());
        std::thread::spawn(move || clear(&dir, &mine));
    }

    /// I'm at this machine, and it can't be shown without its pack: it's seen to that it comes. None: it's here.
    pub fn wants(&'static self, p: &'static Pack, now: Instant) -> Option<Seen> {
        if p.is_here() {
            return None;
        }
        let mut at = self.at.lock().unwrap();
        match at.get(p.machine) {
            Some(At::Comes(c)) if !c.stalled(now) => {
                c.wanted.store(true, Relaxed);
                return Some(if c.fetched.load(Relaxed) { Seen::Comes((c.came.load(Relaxed) as f64 / p.size.max(1) as f64) as f32) } else { Seen::Soon });
            }
            Some(At::No(then)) if now < *then + AGAIN => return Some(Seen::No((*then + AGAIN - now).as_secs() + 1)),
            _ => {}
        }
        // (The second one that nothing comes of either: there's no line, and that's said. Till it's back it's asked for every so often.)
        let again = match at.get(p.machine) {
            Some(At::Comes(c)) if c.again => {
                at.insert(p.machine, At::No(now));
                return Some(Seen::No(AGAIN.as_secs()));
            }
            Some(At::Comes(_)) => true,
            _ => false,
        };
        at.insert(p.machine, self.begins(p, true, again));
        Some(Seen::Soon)
    }

    /// It's to be asked for again at once.
    pub fn again(&self, p: &Pack) {
        let mut at = self.at.lock().unwrap();
        if matches!(at.get(p.machine), Some(At::No(_))) {
            at.remove(p.machine);
        }
    }

    /// The casino's open (that's said in every frame it is), and these are the machines there are, the likeliest first: the next one that isn't here is fetched, if none is by now.
    pub fn ahead(&'static self, machines: impl IntoIterator<Item = u8>, call: bool, now: Instant) {
        self.call.store(call, Relaxed);
        if self.all.is_empty() || self.full.load(Relaxed) {
            return;
        }
        let mut open = self.open.lock().unwrap();
        let since = open.filter(|(_, last)| now.saturating_duration_since(*last) < Duration::from_secs(2)).map_or(now, |o| o.0);
        *open = Some((since, now));
        if now < since + SETTLED {
            return;
        }
        drop(open);
        let mut at = self.at.lock().unwrap();
        // (One that's stalled and that nobody's waiting for is no better than one that couldn't be had.)
        for a in at.values_mut() {
            if matches!(a, At::Comes(c) if c.stalled(now) && !c.wanted.load(Relaxed)) {
                *a = At::No(now);
            }
        }
        // (One after another; and where one couldn't be had, the next couldn't either.)
        if at.values().any(|a| matches!(a, At::Comes(_)) || matches!(a, At::No(then) if now < *then + REST)) {
            return;
        }
        for n in machines {
            let Some(p) = self.of(n) else { continue };
            if p.is_here() || matches!(at.get(p.machine), Some(At::Kept)) {
                continue;
            }
            if std::fs::metadata(self.dir.join(p.file())).is_ok_and(|m| m.len() == p.size) {
                at.insert(p.machine, At::Kept);
                continue;
            }
            at.insert(p.machine, self.begins(p, false, false));
            return;
        }
    }

    fn of(&self, n: u8) -> Option<&'static Pack> {
        let id = pyr_poker::casino::show::machine(n)?.id;
        self.all.iter().find(|p| p.machine == id)
    }

    fn begins(&'static self, p: &'static Pack, wanted: bool, again: bool) -> At {
        let coming = Arc::new(Coming::new(wanted, again));
        let c = coming.clone();
        let comes = move || {
            let got = self.gets(p, &c);
            let mut at = self.at.lock().unwrap();
            // (It stalled, and it's been asked for anew since: that one counts. What this one brought after all is as good.)
            let counts = matches!(at.get(p.machine), Some(At::Comes(o)) if Arc::ptr_eq(o, &c));
            match got {
                Ok(Some(bytes)) => {
                    p.comes(bytes);
                    at.remove(p.machine);
                }
                _ if !counts => {}
                // (There's no room for it, and nobody was waiting for it: that's nothing that went wrong with the line. Whoever opens it now has it fetched at once.)
                Err(e) if e == NO_ROOM => _ = at.remove(p.machine),
                // (It's only taken up once it's wanted. If that's been since it was asked for, it is now.)
                Ok(None) if !c.wanted.load(Relaxed) => _ = at.insert(p.machine, At::Kept),
                Ok(None) => _ = at.remove(p.machine),
                Err(e) => {
                    tracing::warn!("{}: {e}", p.file());
                    at.insert(p.machine, At::No(Instant::now()));
                }
            }
        };
        match std::thread::Builder::new().name("slots".into()).spawn(comes) {
            Ok(_) => At::Comes(coming),
            Err(_) => At::No(Instant::now()),
        }
    }

    /// The pack, from the folder or else from the web. None: it's in the folder now, and nobody's waiting for it.
    fn gets(&self, p: &Pack, c: &Coming) -> Result<Option<&'static [u8]>, String> {
        let path = self.dir.join(p.file());
        if let Some(bytes) = kept(&path, p, true) {
            return Ok(Some(bytes));
        }
        c.fetched.store(true, Relaxed);
        let mut paced = Paced { ahead: 0.0, last: Instant::now() };
        let bytes = install::download(&install::agent(), &format!("{}/{}", self.url.trim_end_matches('/'), p.file()), p.size, p.sha256, |n| {
            c.came.fetch_add(n, Relaxed);
            c.last.store(c.begun.elapsed().as_millis() as u64, Relaxed);
            let wanted = c.wanted.load(Relaxed);
            let others = !wanted && self.at.lock().unwrap().values().any(|a| matches!(a, At::Comes(o) if o.wanted.load(Relaxed)));
            std::thread::sleep(paced.waits(n, pace(wanted, others, self.call.load(Relaxed)), Instant::now()));
        })?;
        match save(&path, &bytes) {
            Ok(()) if !c.wanted.load(Relaxed) => Ok(None),
            Ok(()) => Ok(Some(kept(&path, p, false).unwrap_or_else(|| Box::leak(bytes.into_boxed_slice())))),
            // (No room for it there, say: if I'm waiting for it it's played all the same, and fetched again the next time. Those nobody's waiting for would all be in memory, a quarter of a gigabyte.)
            Err(e) => {
                self.full.store(true, Relaxed);
                tracing::warn!("{} can't be kept: {e}", path.display());
                if c.wanted.load(Relaxed) { Ok(Some(Box::leak(bytes.into_boxed_slice()))) } else { Err(NO_ROOM.into()) }
            }
        }
    }
}

/// The pack in that file, as it lies there: what's read of it is read from the disk as it's needed, and takes none of Pyr's own memory. `check`: it's looked over.
fn kept(path: &Path, p: &Pack, check: bool) -> Option<&'static [u8]> {
    let file = std::fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() != p.size {
        return None;
    }
    // SAFETY: nobody writes to it. It came under another name and was given this one whole (`save`), and another version of it has another name.
    let map = unsafe { memmap2::Mmap::map(&file) }.ok()?;
    if check && sha256_hex(&map) != p.sha256 {
        tracing::warn!("{} isn't what it should be: it's fetched again", path.display());
        return None;
    }
    Some(&**Box::leak(Box::new(map)))
}

/// (It isn't waited for till it's on the disk for certain: with a disk that's busy that's many seconds, and somebody's waiting for their slot. If the power goes in that very moment, what's
/// left of it isn't the pack any more, and that's seen when it's looked over the next time.)
fn save(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(path.parent().unwrap_or(Path::new(".")))?;
    // (A name of its own: one that had stalled may come after all, beside the one that was asked for since.)
    static MANY: AtomicU64 = AtomicU64::new(0);
    let part = path.with_extension(format!("{}.part", MANY.fetch_add(1, Relaxed)));
    let kept = std::fs::write(&part, bytes).and_then(|()| std::fs::rename(&part, path));
    if kept.is_err() {
        // (With no room for all of it, what there was room for only takes up more.)
        let _ = std::fs::remove_file(&part);
    }
    kept
}

/// Takes the packs (and the pieces of them) out of the folder that aren't among `mine`.
fn clear(dir: &Path, mine: &[String]) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if (name.ends_with(".pack") || name.ends_with(".part")) && !mine.contains(&name) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A machine's pack as it'd be on the web, `long` bytes of it.
    fn made(machine: &'static str, long: usize) -> (Pack, Vec<u8>) {
        let bytes: Vec<u8> = (0..long).map(|i| (i * 7 + i / 251 + machine.len()) as u8).collect();
        let sha: &'static str = Box::leak(sha256_hex(&bytes).into_boxed_str());
        (Pack::new(machine, sha, long as u64, Box::leak(vec![("a.webp", 0, long / 2), ("b.webp", long / 2, long - long / 2)].into_boxed_slice())), bytes)
    }

    fn some(name: &str, web: Vec<(String, Vec<u8>)>, all: Vec<Pack>) -> (&'static Packs, std::sync::Arc<Mutex<Vec<String>>>) {
        let (url, asked) = install::tests::serve_counting(web);
        let dir = crate::plugins::library::temp_dir(name);
        let packs = Packs::new(Box::leak(all.into_boxed_slice()), dir, url.replace("/library/index.json", "/slots/"));
        (Box::leak(Box::new(packs)), asked)
    }

    /// Waits till that's so (half a minute at the most: the PC may be busy).
    fn till(what: &str, mut so: impl FnMut() -> bool) {
        let from = Instant::now();
        while !so() {
            assert!(from.elapsed() < Duration::from_secs(30), "{what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    const ZEUS: u8 = pyr_poker::casino::show::FIRST;

    /// (0.18) The first time a machine's opened its pack is fetched, and it's there from then on: the next Pyr finds it in the folder and fetches nothing, and one that was damaged in there
    /// is fetched again.
    #[test]
    fn a_machine_comes_the_first_time_its_opened() {
        let (zeus, bytes) = made("zeus", 300_000);
        let web = |z: &Pack, b: &[u8]| vec![(format!("/slots/{}", z.file()), b.to_vec())];
        let (packs, asked) = some("packs-first", web(&zeus, &bytes), vec![zeus]);
        let p = packs.of(ZEUS).unwrap();
        assert_eq!(packs.wants(p, Instant::now()), Some(Seen::Soon));
        till("it never came", || packs.wants(p, Instant::now()).is_none());
        assert!(p.is_here() && packs.at.lock().unwrap().is_empty());
        assert_eq!(std::fs::read(packs.dir.join(p.file())).unwrap(), bytes);
        assert_eq!(*asked.lock().unwrap(), [format!("/slots/{}", p.file())]);
        // The next Pyr.
        let (zeus, _) = made("zeus", 300_000);
        let again: &'static Packs = Box::leak(Box::new(Packs::new(Box::leak(vec![zeus].into_boxed_slice()), packs.dir.clone(), packs.url.clone())));
        let p = again.of(ZEUS).unwrap();
        till("it's in the folder", || again.wants(p, Instant::now()).is_none());
        assert_eq!(asked.lock().unwrap().len(), 1, "it was here already");
        // One more, after something went wrong with the disk. (In a folder of its own: the first two still have the file.)
        let (zeus, _) = made("zeus", 300_000);
        let dir = crate::plugins::library::temp_dir("packs-damaged");
        std::fs::create_dir_all(&dir).unwrap();
        let mut bad = bytes.clone();
        bad[123_456] ^= 1;
        std::fs::write(dir.join(zeus.file()), bad).unwrap();
        let third: &'static Packs = Box::leak(Box::new(Packs::new(Box::leak(vec![zeus].into_boxed_slice()), dir, packs.url.clone())));
        let p = third.of(ZEUS).unwrap();
        till("it's fetched again", || third.wants(p, Instant::now()).is_none());
        assert_eq!(asked.lock().unwrap().len(), 2);
        assert_eq!(std::fs::read(third.dir.join(p.file())).unwrap(), bytes);
    }

    /// (0.18) One that can't be had: it's said, it's asked for again by itself a while later, and at once if I say so. And what comes isn't taken if it isn't the one.
    #[test]
    fn one_that_cant_be_had_is_asked_for_again() {
        let ((zeus, _), (candy, bytes)) = (made("zeus", 5_000), made("candy", 5_000));
        let mut wrong = bytes.clone();
        wrong[17] ^= 4;
        let (packs, asked) = some("packs-none", vec![(format!("/slots/{}", candy.file()), wrong)], vec![zeus, candy]);
        let (zeus, candy) = (packs.of(ZEUS).unwrap(), packs.of(ZEUS + 1).unwrap());
        let now = Instant::now();
        for p in [zeus, candy] {
            packs.wants(p, now);
            till("it's said", || matches!(packs.wants(p, Instant::now()), Some(Seen::No(_))));
            assert!(!p.is_here() && !packs.dir.join(p.file()).exists());
        }
        let times = asked.lock().unwrap().len();
        assert!(matches!(packs.wants(zeus, Instant::now()), Some(Seen::No(14..=15))));
        // (Nothing's fetched ahead for a while either.)
        packs.ahead([ZEUS], false, now);
        packs.ahead([ZEUS], false, now + Duration::from_millis(1_900));
        packs.ahead([ZEUS], false, now + Duration::from_millis(3_000));
        assert_eq!(asked.lock().unwrap().len(), times);
        packs.again(zeus);
        assert_eq!(packs.wants(zeus, Instant::now()), Some(Seen::Soon));
        till("it's asked for at once", || asked.lock().unwrap().len() > times);
        till("and said again", || matches!(packs.wants(zeus, Instant::now()), Some(Seen::No(_))));
        assert!(packs.wants(zeus, Instant::now() + AGAIN).is_some_and(|s| !matches!(s, Seen::No(_))), "it's asked for again by itself");
    }

    /// (0.18) Half of it has come, and then nothing more does, and the line isn't closed either: it's asked for anew after a while, and not first when the downloader gives up on it, minutes later.
    /// And one that was coming by itself doesn't keep the others from it.
    #[test]
    fn one_that_stalls_is_asked_for_anew() {
        use std::io::{Read as _, Write as _};
        let (zeus, bytes) = made("zeus", 400_000);
        let web = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/slots", web.local_addr().unwrap());
        let all = bytes.clone();
        std::thread::spawn(move || {
            let mut open = Vec::new();
            for (n, s) in web.incoming().flatten().enumerate() {
                let (mut s, mut asked, mut some) = (s, Vec::new(), [0; 1024]);
                while !asked.windows(4).any(|w| w == b"\r\n\r\n") {
                    let n = s.read(&mut some).unwrap();
                    asked.extend_from_slice(&some[..n]);
                }
                write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", all.len()).unwrap();
                s.write_all(if n % 2 == 0 { &all[..all.len() / 2] } else { &all }).unwrap();
                open.push(s);
            }
        });
        let packs = |zeus: Pack, name: &str| -> &'static Packs { Box::leak(Box::new(Packs::new(Box::leak(vec![zeus].into_boxed_slice()), crate::plugins::library::temp_dir(name), url.clone()))) };
        let (packs, others) = (packs(zeus, "packs-stalled"), packs(made("zeus", 400_000).0, "packs-stalled-ahead"));
        let p = packs.of(ZEUS).unwrap();
        till("half of it comes", || packs.wants(p, Instant::now()) == Some(Seen::Comes(0.5)));
        assert_eq!(packs.wants(p, Instant::now() + STALLED / 2), Some(Seen::Comes(0.5)), "that's no time yet");
        assert_eq!(packs.wants(p, Instant::now() + STALLED), Some(Seen::Soon));
        till("it comes", || packs.wants(p, Instant::now()).is_none());
        assert_eq!(std::fs::read(packs.dir.join(p.file())).unwrap(), bytes);

        // Nobody's waiting for this one. (`t`: so many milliseconds after the casino was opened.)
        let from = Instant::now();
        let ahead = |t: u64| others.ahead([ZEUS], false, from + Duration::from_millis(t));
        (0..=2_500).step_by(500).for_each(ahead);
        let half = |a: &At| matches!(a, At::Comes(c) if c.came.load(Relaxed) == 200_000);
        till("half of it comes", || others.at.lock().unwrap().values().any(half));
        let stalled = STALLED.as_millis() as u64 + 11_000;
        ahead(stalled);
        ahead(stalled + 1_000);
        assert!(others.at.lock().unwrap().values().all(half), "the casino was shut in between: it's waited a moment");
        ahead(stalled + 2_000);
        assert!(matches!(others.at.lock().unwrap()["zeus"], At::No(_)));
        let again = stalled + 2_000 + REST.as_millis() as u64;
        (0..=2_000).step_by(1_000).for_each(|t| ahead(again + t));
        till("it's kept", || matches!(others.at.lock().unwrap()["zeus"], At::Kept));
        assert_eq!(std::fs::read(others.dir.join(p.file())).unwrap(), bytes);
    }

    /// (Dec 29) The line's dead, and stays so: it's asked for anew once, and when nothing comes of that either it's said, with a button to ask again. ("Getting it ready", it said, for as long as
    /// anybody looked at it.)
    #[test]
    fn a_dead_line_is_said() {
        let (zeus, _) = made("zeus", 400_000);
        // (It's answered by nobody: whoever calls is let in, and that's all.)
        let web = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/slots", web.local_addr().unwrap());
        std::thread::spawn(move || web.incoming().flatten().collect::<Vec<_>>());
        let packs: &'static Packs = Box::leak(Box::new(Packs::new(Box::leak(vec![zeus].into_boxed_slice()), crate::plugins::library::temp_dir("packs-dead"), url)));
        let p = packs.of(ZEUS).unwrap();
        let t = Instant::now();
        assert_eq!(packs.wants(p, t), Some(Seen::Soon));
        let mut at = Instant::now() + STALLED;
        assert_eq!(packs.wants(p, at), Some(Seen::Soon), "once more");
        at = Instant::now() + STALLED;
        assert_eq!(packs.wants(p, at), Some(Seen::No(AGAIN.as_secs())));
        assert!(matches!(packs.wants(p, at + Duration::from_secs(5)), Some(Seen::No(s)) if s == AGAIN.as_secs() - 5 + 1));
        // (And by itself after that, from the start: a line that's back brings it.)
        assert_eq!(packs.wants(p, at + AGAIN), Some(Seen::Soon));
        assert!(matches!(&packs.at.lock().unwrap()["zeus"], At::Comes(c) if !c.again));
    }

    /// (Dec 29) There's no room for them in the folder. The one I'm waiting for is played all the same; and those nobody's waiting for aren't fetched any more, the first of them neither kept nor
    /// in memory. (All seventeen would have been, a quarter of a gigabyte of it, every time the casino was opened.)
    #[test]
    fn with_no_room_only_whats_wanted_is_fetched() {
        let all: Vec<(Pack, Vec<u8>)> = ["zeus", "candy", "mole"].iter().map(|m| made(m, 40_000)).collect();
        let web = all.iter().map(|(p, b)| (format!("/slots/{}", p.file()), b.clone())).collect();
        let names: Vec<String> = all.iter().map(|(p, _)| format!("/slots/{}", p.file())).collect();
        let (packs, asked) = some("packs-full", web, all.into_iter().map(|a| a.0).collect());
        // (A file lies where the folder would be: nothing can be put in there.)
        std::fs::create_dir_all(packs.dir.parent().unwrap()).unwrap();
        let _ = std::fs::remove_dir_all(&packs.dir);
        std::fs::write(&packs.dir, b"x").unwrap();
        let (from, mut at) = (Instant::now(), 0);
        let mut goes_on = |ms: u64| {
            at += ms;
            packs.ahead([ZEUS, ZEUS + 1, ZEUS + 2], false, from + Duration::from_millis(at));
        };
        // (No faster than frames go till it's come: what takes its time on a busy PC would be taken for a line that's dead, and asked for twice.)
        till("the first of them comes to nothing", || {
            goes_on(16);
            packs.full.load(Relaxed) && packs.at.lock().unwrap().is_empty()
        });
        (0..1_000).for_each(|_| goes_on(500));
        assert_eq!(*asked.lock().unwrap(), [names[0].clone()]);
        assert!(["zeus", "candy", "mole"].iter().enumerate().all(|(i, _)| !packs.of(ZEUS + i as u8).unwrap().is_here()));
        // (And that's no line that's dead: whoever opens one has it fetched at once, the first of them too, and never hears that it has stopped.)
        for (i, all) in [(1, vec![0, 1]), (0, vec![0, 1, 0])] {
            let p = packs.of(ZEUS + i).unwrap();
            assert_eq!(packs.wants(p, Instant::now()), Some(Seen::Soon));
            till("it's played", || match packs.wants(p, Instant::now()) {
                Some(Seen::No(_)) => panic!("it's said that it can't be had"),
                seen => seen.is_none(),
            });
            assert_eq!(*asked.lock().unwrap(), all.into_iter().map(|n: usize| names[n].clone()).collect::<Vec<_>>());
        }
    }

    /// (0.18) With the casino open for a moment the machines come by themselves, one after another, the likeliest first; not those a server hasn't got. They aren't taken up till they're
    /// wanted, and then they're there at once.
    #[test]
    fn the_others_come_by_themselves() {
        let all: Vec<(Pack, Vec<u8>)> = ["zeus", "candy", "mole"].iter().map(|m| made(m, 40_000)).collect();
        let web = all.iter().map(|(p, b)| (format!("/slots/{}", p.file()), b.clone())).collect();
        let names: Vec<String> = all.iter().map(|(p, _)| format!("/slots/{}", p.file())).collect();
        let (packs, asked) = some("packs-ahead", web, all.into_iter().map(|a| a.0).collect());
        let from = Instant::now();
        let mut frame = 0;
        let mut goes_on = |machines: &[u8]| {
            frame += 1;
            packs.ahead(machines.iter().copied(), false, from + Duration::from_millis(16 * frame));
        };
        // (Two seconds of it: nothing yet.)
        (0..120).for_each(|_| goes_on(&[ZEUS + 1, ZEUS]));
        assert!(asked.lock().unwrap().is_empty() && packs.at.lock().unwrap().is_empty());
        till("they come", || {
            goes_on(&[ZEUS + 1, ZEUS]);
            packs.at.lock().unwrap().values().filter(|a| matches!(a, At::Kept)).count() == 2
        });
        (0..50).for_each(|_| goes_on(&[ZEUS + 1, ZEUS]));
        assert_eq!(*asked.lock().unwrap(), [names[1].clone(), names[0].clone()], "one after another, and no more than there are");
        let p = packs.of(ZEUS).unwrap();
        assert!(!p.is_here());
        till("it's there", || packs.wants(p, Instant::now()).is_none());
        assert_eq!(asked.lock().unwrap().len(), 2);
        // Left and come back to: it's waited again.
        let later = from + Duration::from_secs(60);
        packs.ahead([ZEUS + 2], false, later);
        assert!(packs.at.lock().unwrap().get("mole").is_none());
        packs.ahead([ZEUS + 2], false, later + Duration::from_millis(1_500));
        packs.ahead([ZEUS + 2], false, later + Duration::from_millis(2_100));
        assert!(packs.at.lock().unwrap().contains_key("mole"));
    }

    /// (0.18) What nobody's waiting for comes no faster than it may, and hardly at all while I'm waiting for another; what I'm waiting for comes as fast as it can, but in a call it leaves
    /// room for the voices.
    #[test]
    fn what_nobody_waits_for_comes_gently() {
        assert_eq!(pace(true, false, false), None);
        assert!(pace(false, false, true) < pace(false, false, false) && pace(false, true, false) < pace(false, false, true) && pace(false, false, true) < pace(true, false, true));
        // Ten megabytes on a quick line at one a second: that's ten seconds, whatever was slow in between.
        let (from, mut now) = (Instant::now(), Instant::now());
        let mut paced = Paced { ahead: 0.0, last: from };
        for i in 0..80 {
            now += Duration::from_millis(if i == 40 { 700 } else { 1 });
            now += paced.waits(125_000, Some(1_000_000), now);
        }
        let took = now.duration_since(from).as_secs_f64();
        assert!((10.0..10.7).contains(&took), "{took}");
        // (And from the moment it's wanted it isn't held up any more.)
        assert_eq!(paced.waits(125_000, None, now), Duration::ZERO);
    }

    /// (0.18) What a Pyr before this one kept goes; what this one has stays, and so does anything that isn't a pack.
    #[test]
    fn the_old_ones_go() {
        let dir = crate::plugins::library::temp_dir("packs-old");
        std::fs::create_dir_all(&dir).unwrap();
        for f in ["zeus-1.pack", "zeus-2.pack", "candy-1.pack", "mole-9.part", "notes.txt"] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        clear(&dir, &["zeus-2.pack".into(), "candy-1.pack".into()]);
        let mut left: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        assert_eq!(left, ["candy-1.pack", "notes.txt", "zeus-2.pack"]);
    }
}
