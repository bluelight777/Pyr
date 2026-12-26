//! Going through what's waiting, one submission at a time, and publishing what passes.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use pyr_proto::crypto::Identity;
use pyr_proto::library::{self, Entry, File, KeeperCert, Kind, Library, MadeEntry, Permission, SkinEntry};
use pyr_proto::made::{self, What};
use serde::{Deserialize, Serialize};
use tracing::{info, warn};

use crate::alert::Trouble;

use crate::build::{self, Builder};
use crate::diff;
use crate::review::{self, Reviewer, Verdict};
use crate::store::{Store, Sub};

/// How the Keeper is set up (a JSON file).
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Config {
    /// The server's database (where submissions are).
    pub guild_db: PathBuf,
    /// The website's library folder: `index3.json` and `files/` go here.
    pub web_library: PathBuf,
    /// The Keeper's own folder: its state and log.
    pub state_dir: PathBuf,
    /// Its key (the seed, base64url) and the release key's certificate for it.
    pub key_file: PathBuf,
    pub cert_file: PathBuf,
    /// The release key's public half (as a user id).
    pub release_key: String,
    /// The Claude API key, and the model (empty: the newest Opus).
    pub api_key_file: PathBuf,
    #[serde(default)]
    pub model: String,
    /// The sandbox's toolchain, the plugin kit, its vendored crates, and where to build.
    pub rustup_home: PathBuf,
    pub cargo_home: PathBuf,
    pub kit: PathBuf,
    pub vendor: PathBuf,
    pub work: PathBuf,
    #[serde(default = "default_bwrap")]
    pub bwrap: PathBuf,
    #[serde(default = "default_poll")]
    pub poll_secs: u64,
    /// How long a list it signs counts for (it signs again well before).
    #[serde(default = "default_valid")]
    pub valid_days: i64,
    /// The new release key's public half and its certificate for the Keeper's key (the
    /// rebuild's: the release key before it was lost). With them the Keeper also puts up
    /// `index4.json`, the list rebuilt Pyrs read (see `State::library2`), and takes in lists the
    /// new key signs.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub release_key2: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cert2_file: Option<PathBuf>,
}

fn default_bwrap() -> PathBuf {
    PathBuf::from("/usr/bin/bwrap")
}
fn default_poll() -> u64 {
    60
}
fn default_valid() -> i64 {
    30
}

/// What it keeps between runs.
#[derive(Serialize, Deserialize, Default, Debug)]
pub struct State {
    /// The list as published.
    pub library: Library,
    /// Which listed submission each Library entry came from (by its id there: plugin ids, and
    /// skins as "skin:<id>", what's made in the Studio as "made:<id>").
    pub links: BTreeMap<i64, String>,
    /// Submissions left for a person (not looked at again).
    pub held: BTreeMap<i64, String>,
    /// How often no verdict could be had on one.
    #[serde(default)]
    pub tries: BTreeMap<i64, u32>,
    /// What's been taken off the list (plugin ids, skins as "skin:<id>"): a list taken in
    /// after doesn't put it back (0.13.25).
    #[serde(default)]
    pub unlisted: Vec<String>,
    /// The list rebuilt Pyrs read (`index4.json`), once the new release key is set up
    /// (`Config::release_key2`): the same add-ons and skins as `library` (which 0.13.28 and
    /// older read, `index3.json`), and programs as the new key endorses them (the old key's
    /// endorsements can't be believed by Pyrs that have only the new key, nor the new key's by
    /// those that have only the old one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library2: Option<Library>,
}

/// Programs Pyr does itself now: never listed, whatever list is taken in (Dominó Cubano is
/// dealt in Pyr Casino: 0.13.25).
pub const PYR_DOES_ITSELF: &[&str] = &["domino-cubano"];

/// How the note starts on one that was approved and can't be put up as it is (`Store::approved_made` leaves those out).
const APPROVED_BUT: &str = "Approved, but it can't be put up: ";

/// Why one that was approved can't be put up, where it's something about the thing itself: trying it again as it is won't help.
/// (What else can stop one is gone by another time.)
#[derive(Debug)]
struct Itself(String);

impl std::fmt::Display for Itself {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Itself {}

/// Takes the programs Pyr does itself off a list; whether there were any.
fn without_pyrs_own(lib: &mut Library) -> bool {
    let before = lib.plugins.len();
    lib.plugins.retain(|p| !PYR_DOES_ITSELF.contains(&p.id.as_str()));
    lib.plugins.len() != before
}

/// A list Firelit Games signed, taken in with what's up (0.13.7: the Keeper's own listings,
/// and the plugins added since it was set up, stay): what it adds, and newer versions of
/// what's there; never what was taken off, nor a program Pyr does itself (0.13.25).
pub fn merge(st: &mut State, lib: Library) {
    merge_into(&mut st.library, &st.unlisted, lib);
}

/// `merge`, into one list.
fn merge_into(into: &mut Library, unlisted: &[String], lib: Library) {
    for e in lib.plugins {
        if unlisted.contains(&e.id) || PYR_DOES_ITSELF.contains(&e.id.as_str()) {
            continue;
        }
        match into.plugins.iter_mut().find(|p| p.id == e.id) {
            Some(p) => {
                if pyr_proto::release::newer(&e.version, &p.version) {
                    *p = e;
                } else if e.version == p.version && same_files(&e, p) {
                    // (0.17.1) The very same thing, described anew (Blue: "these descriptions stink"): the words are taken, and nothing else of it. It isn't new for that.
                    (p.summary, p.description) = (e.summary, e.description);
                }
            }
            None => into.plugins.push(e),
        }
    }
    let mut done: Vec<&str> = Vec::new();
    for e in &lib.made {
        if unlisted.contains(&format!("made:{}", e.id)) || done.contains(&e.id.as_str()) {
            continue;
        }
        done.push(&e.id);
        // (Its versions the oldest first, as they were put up, as with skins below.)
        for e in lib.made.iter().rev().filter(|m| m.id == e.id) {
            list_made(&mut into.made, e.clone());
        }
    }
    let mut done: Vec<&str> = Vec::new();
    for e in &lib.skins {
        if unlisted.contains(&format!("skin:{}", e.id)) || done.contains(&e.id.as_str()) {
            continue;
        }
        done.push(&e.id);
        // (Its versions the oldest first, as they were put up: one that's there for older Pyrs stays there for them.)
        for e in lib.skins.iter().rev().filter(|s| s.id == e.id) {
            if into.find_skin(&e.id).is_none_or(|s| pyr_proto::release::newer(&e.version, &s.version)) {
                list_skin(&mut into.skins, e.clone());
            }
        }
    }
}

/// Whether two listings are of the same files, each by where it goes and what's in it.
fn same_files(a: &Entry, b: &Entry) -> bool {
    let files = |e: &Entry| -> Vec<(String, String)> {
        let mut v: Vec<_> = [("windows", &e.windows), ("linux", &e.linux)].into_iter().flat_map(|(os, l)| l.iter().map(move |f| (format!("{os}/{}", f.path), f.sha256.clone()))).collect();
        v.extend(e.wasm.iter().map(|f| ("wasm".to_string(), f.sha256.clone())));
        v.sort();
        v
    };
    a.run == b.run && a.kind == b.kind && files(a) == files(b)
}

/// Puts a skin's version in a list, in place of the one before it. One that older Pyrs can't wear (it `needs` a newer
/// one: there's something in it they don't know) goes before the one they have, which stays there for them: a Pyr takes
/// the first of a name that fits it (`library::open`, since 0.8.1). With none that did, they took it off whoever wore it,
/// saying it had been taken out of the Library (0.16.28).
fn list_skin(skins: &mut Vec<SkinEntry>, e: SkinEntry) {
    let at = skins.iter().position(|s| s.id == e.id).unwrap_or(skins.len());
    skins.retain(|s| s.id != e.id || pyr_proto::release::newer(&e.needs, &s.needs));
    skins.insert(at, e);
}

/// Puts a version of something made in the Studio in a list, in place of the one before it (never an older one in place of a
/// newer). One that only newer Pyrs can run goes before the one the others have, as with skins.
fn list_made(made: &mut Vec<MadeEntry>, e: MadeEntry) {
    if made.iter().any(|m| m.id == e.id && !pyr_proto::release::newer(e.version(), m.version())) {
        return;
    }
    let at = made.iter().position(|m| m.id == e.id).unwrap_or(made.len());
    made.retain(|m| m.id != e.id || pyr_proto::release::newer(&e.needs, &m.needs));
    made.insert(at, e);
}

/// A list without the programs `key` didn't endorse (the rest as it is).
fn endorsed_by(lib: &Library, key: &str) -> Library {
    let mut out = lib.clone();
    out.plugins.retain(|p| p.kind != Kind::Program || library::endorsed(p, key));
    out
}

#[derive(Debug, Clone, PartialEq)]
pub enum Decision {
    Approve(String),
    Reject(String),
    Hold(String),
    /// Somebody's decided it by hand meanwhile.
    Decided,
}

/// How often Claude may give no verdict on one before a person's asked for it.
const TRIES: u32 = 3;
/// A side of a picture that it takes no bigger one of (pixels).
const CLAUDES_SIDE: u32 = 8000;
/// How big a picture is that it's shown: it takes 5 MB as it's sent, which is a third more than the file has.
const CLAUDES_BYTES: usize = 3_900_000;
/// How long the list may be as it goes up (signed, and written as text within text, which is half as much again): a Pyr reads 4 MB of it at the most.
const LONGEST_LIST: usize = 4_000_000;
/// After how many passes running in which something couldn't be put up the owner's told.
const FAILING: u32 = 10;
/// How much of a list a Pyr reads (`library::MAX_LIST`), with a little to spare.
const PYR_READS: usize = 4_190_000;
/// How long before the certificate runs out its owner's told.
const CERT_SOON: i64 = 21 * 86_400;

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub struct Keeper<'a> {
    pub cfg: Config,
    pub store: Store,
    pub reviewer: &'a dyn Reviewer,
    pub builder: &'a dyn Builder,
    pub key: Identity,
    pub cert: KeeperCert,
    /// The new release key's certificate for the same key (see `Config::release_key2`).
    pub cert2: Option<KeeperCert>,
    pub state: State,
    /// What Claude said of those that aren't settled yet, with what it had been asked: one that couldn't be put up is tried again every minute, and it's paid for once.
    said: HashMap<i64, (String, Verdict)>,
    /// `State::tries`, also where nothing can be written down.
    tried: HashMap<i64, u32>,
    /// How many passes running something couldn't be put up, or written down; and whether the owner's been told.
    failing: u32,
    /// What the owner's been told of, and isn't over: also where that can't be written down.
    told: Vec<Trouble>,
    /// Those that wait for no fault of their own, and are tried again less and less often.
    later: HashMap<i64, Later>,
    /// What's been built of those that aren't settled yet, by what it was built from. (While Claude couldn't be asked, all of it was built again every minute.)
    built: HashMap<i64, (String, Vec<u8>)>,
}

/// One that couldn't be seen to for something about this machine, or the line to Claude: how often that was, how many passes it waits yet, and since how many.
#[derive(Default)]
struct Later {
    times: u32,
    wait: u32,
    passes: u32,
    /// It couldn't be built.
    building: bool,
    /// It's been tried often enough: it's a person's.
    given_up: bool,
}

/// How often the line to Claude may go down in the middle of one.
const CUT_OFF: u32 = 8;

/// What it said about a submission, for the log.
#[derive(Serialize)]
struct LogLine<'a> {
    at: i64,
    submission: i64,
    name: &'a str,
    version: &'a str,
    decision: &'a str,
    why: &'a str,
}

impl<'a> Keeper<'a> {
    pub fn load_key(path: &Path) -> Result<Identity> {
        let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        Ok(Identity::from_seed(pyr_proto::b64::decode_array::<32>(text.trim()).context("not a key")?))
    }

    pub fn new(cfg: Config, reviewer: &'a dyn Reviewer, builder: &'a dyn Builder) -> Result<Keeper<'a>> {
        let key = Self::load_key(&cfg.key_file)?;
        let cert: KeeperCert = serde_json::from_str(&std::fs::read_to_string(&cfg.cert_file)?)?;
        anyhow::ensure!(cert.key == key.user_id(), "the certificate is for another key");
        let cert2 = match &cfg.cert2_file {
            Some(path) if !cfg.release_key2.is_empty() => {
                let c: KeeperCert = serde_json::from_str(&std::fs::read_to_string(path)?)?;
                anyhow::ensure!(c.key == key.user_id(), "the new release key's certificate is for another key");
                Some(c)
            }
            _ => None,
        };
        let store = Store::open(&cfg.guild_db)?;
        std::fs::create_dir_all(&cfg.state_dir)?;
        let path = cfg.state_dir.join("state.json");
        let state = if path.exists() {
            serde_json::from_str(&std::fs::read_to_string(&path)?)?
        } else {
            // First run: the list that's live (as the release key signed it).
            let mut st = State::default();
            for name in ["index3.json", "index2.json"] {
                let p = cfg.web_library.join(name);
                if let Ok(text) = std::fs::read_to_string(&p)
                    && let Ok(lib) = library::open_whole(&text, &cfg.release_key)
                {
                    info!("starting from {} ({} plugins, {} skins)", p.display(), lib.plugins.len(), lib.skins.len());
                    st.library = lib;
                    break;
                }
            }
            st
        };
        let mut k = Keeper { cfg, store, reviewer, builder, key, cert, cert2, state, said: HashMap::new(), tried: HashMap::new(), failing: 0, told: Vec::new(), later: HashMap::new(), built: HashMap::new() };
        k.start_list2();
        Ok(k)
    }

    /// The first run with the new release key (`Config::release_key2`): its list starts as
    /// what's up, less the programs it hasn't endorsed, with what it signed (its own list for
    /// the release, `index2.json`, if one's up).
    fn start_list2(&mut self) {
        if self.cert2.is_none() || self.state.library2.is_some() {
            return;
        }
        let mut lib2 = endorsed_by(&self.state.library, &self.cfg.release_key2);
        for name in ["index4.json", "index2.json"] {
            let p = self.cfg.web_library.join(name);
            if let Ok(text) = std::fs::read_to_string(&p)
                && let Ok(lib) = library::open_whole(&text, &self.cfg.release_key2)
            {
                info!("the list for the new release key starts from {} ({} plugins, {} skins) and what's up", p.display(), lib.plugins.len(), lib.skins.len());
                // (Its programs only as the new key endorsed them: a release's own list isn't.)
                merge_into(&mut lib2, &self.state.unlisted, endorsed_by(&lib, &self.cfg.release_key2));
                break;
            }
        }
        self.state.library2 = Some(lib2);
    }

    fn save(&self) -> Result<()> {
        let path = self.cfg.state_dir.join("state.json");
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&self.state)?)?;
        std::fs::rename(tmp, path)?;
        Ok(())
    }

    fn log(&self, sub: &Sub, decision: &str, why: &str) {
        let line = serde_json::to_string(&LogLine { at: now(), submission: sub.id, name: &sub.name, version: &sub.version, decision, why }).unwrap_or_default();
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(self.cfg.state_dir.join("log.jsonl")) {
            let _ = writeln!(f, "{line}");
        }
    }

    /// What's been done from outside since (something taken off the list, a list taken in, a
    /// held one released: the commands do it while the Keeper runs).
    fn reload(&mut self) {
        if let Ok(text) = std::fs::read_to_string(self.cfg.state_dir.join("state.json"))
            && let Ok(st) = serde_json::from_str(&text)
        {
            self.state = st;
            self.start_list2();
        }
    }

    /// One pass: everything waiting. How many it decided.
    pub fn pass(&mut self) -> Result<usize> {
        self.reload();
        let mut failed = false;
        let mut r = self.go_through(&mut failed);
        // Signed again well before it runs out.
        if self.to_renew()
            && let Err(e) = self.publish()
        {
            self.reload();
            r = r.and(Err(e.context("the list couldn't be signed again")));
        }
        // (A full disk, a certificate that's run out: that's not gone by itself, and nobody knew of it. It's told once, also if the disk hasn't room to write down that it was; and
        // again and again tried to be, if it can't be told.)
        if failed || r.is_err() {
            self.failing = self.failing.saturating_add(1);
        } else {
            self.failing = 0;
            self.over(&[Trouble::PutUp]);
        }
        if self.failing >= FAILING {
            self.tells(Trouble::PutUp);
        }
        // (By itself, and not as the disk that's full: everything else goes up.)
        let mut building = self.later.values().filter(|l| l.building).peekable();
        if building.peek().is_none() {
            self.over(&[Trouble::Build]);
        } else if building.any(|l| l.passes >= FAILING) {
            self.tells(Trouble::Build);
        }
        let last = self.cert2.as_ref().map_or(self.cert.not_after, |c| c.not_after.max(self.cert.not_after));
        if last - now() < CERT_SOON {
            self.tells(Trouble::Certificate);
        } else {
            self.over(&[Trouble::Certificate]);
        }
        r
    }

    /// Tells the owner of it, once. (If it can't be told now, it is the next time.)
    fn tells(&mut self, t: Trouble) {
        if !self.told.contains(&t) && crate::alert::raise(&self.store, &self.cfg.state_dir, t) {
            self.told.push(t);
        }
    }

    /// These are over: the next time there's one of them it's told again.
    fn over(&mut self, these: &[Trouble]) {
        self.told.retain(|t| !these.contains(t));
        crate::alert::clear(&self.cfg.state_dir, these);
    }

    /// Whether a list is to be signed again: it runs out within a week, and signed again it'd last longer. (With the certificate near its own end it doesn't, and it was written every
    /// minute for good.)
    fn to_renew(&self) -> bool {
        let t = now();
        let soon = |l: &Library, c: &KeeperCert| {
            let any = !(l.plugins.is_empty() && l.skins.is_empty() && l.made.is_empty());
            any && l.expires > 0 && l.expires - t < 7 * 86_400 && (t + self.cfg.valid_days * 86_400).min(c.not_after) > l.expires + 3_600
        };
        soon(&self.state.library, &self.cert) || self.state.library2.as_ref().zip(self.cert2.as_ref()).is_some_and(|(l, c)| soon(l, c))
    }

    /// Everything that's waiting, one after another. (`failed`: something couldn't be put up, or written down. That one's for the next pass; what's behind it is looked at.)
    fn go_through(&mut self, failed: &mut bool) -> Result<usize> {
        let (mut done, not) = self.put_up_approved()?;
        *failed |= not;
        let pending = self.store.pending()?;
        // (What isn't there any more, or has been decided by hand, waits for nothing.)
        self.later.retain(|id, _| pending.contains(id));
        self.built.retain(|id, _| pending.contains(id));
        for l in self.later.values_mut() {
            (l.wait, l.passes) = (l.wait.saturating_sub(1), l.passes + 1);
        }
        for id in pending {
            if self.state.held.contains_key(&id) || self.later.get(&id).is_some_and(|l| l.wait > 0) {
                continue;
            }
            match self.see_to(id, failed) {
                Ok(n) => done += n,
                Err(e) => {
                    warn!(id, "what became of it couldn't be written down: {e:#}");
                    *failed = true;
                    self.reload();
                }
            }
        }
        Ok(done)
    }

    /// One that's waiting. How many that decided.
    fn see_to(&mut self, id: i64, failed: &mut bool) -> Result<usize> {
        {
            let Some(sub) = self.store.get(id)? else { return Ok(0) };
            // (What's wrong with the thing itself is as wrong the next time: it's said to who sent it. And with no verdict to be had on it a few times over, it's a person's.
            // It isn't asked for again then, also if that can't be written down.)
            let nothing = |why: &str| -> Result<Decision> { Ok(Decision::Hold(format!("no verdict on it could be had{why}"))) };
            let decided = if self.tried.get(&id).is_some_and(|n| *n >= TRIES) {
                nothing("")
            } else if self.later.get(&id).is_some_and(|l| l.given_up) {
                nothing(" (the line to Claude went down each time)")
            } else {
                self.decide(&sub)
            };
            let decided = match decided {
                // (From what's really up: it may be in the list already, that it can't be put up in.)
                Err(e) if e.is::<Itself>() => {
                    self.reload();
                    Ok(Decision::Reject(format!("{e:#}")))
                }
                Err(e) if e.is::<review::NoVerdict>() || e.is::<build::TooMuch>() => {
                    self.reload();
                    let n = self.state.tries.get(&id).max(self.tried.get(&id)).copied().unwrap_or(0) + 1;
                    self.state.tries.insert(id, n);
                    self.tried.insert(id, n);
                    if n >= TRIES {
                        nothing(&format!(" ({e:#})"))
                    } else {
                        if let Err(e) = self.save() {
                            warn!(id, "couldn't write down that it's been asked about: {e:#}");
                        }
                        Err(e)
                    }
                }
                d => d,
            };
            match decided {
                Ok(Decision::Decided) => {
                    info!(id, name = %sub.name, "decided by hand meanwhile: left as that is");
                    self.said.remove(&id);
                    return Ok(0);
                }
                Ok(Decision::Approve(note)) => {
                    self.store.set_status(id, "listed", &note)?;
                    self.log(&sub, "listed", &note);
                    info!(id, name = %sub.name, version = %sub.version, "listed");
                }
                Ok(Decision::Reject(why)) => {
                    // (Unless it's been said yes to by hand meanwhile.)
                    if !self.store.turn_down(id, &why)? {
                        return Ok(0);
                    }
                    self.log(&sub, "rejected", &why);
                    info!(id, name = %sub.name, "rejected: {why}");
                }
                Ok(Decision::Hold(why)) => {
                    self.store.set_note(id, &format!("Waiting for Firelit Games: {why}"))?;
                    self.state.held.insert(id, why.clone());
                    self.log(&sub, "held", &why);
                    info!(id, name = %sub.name, "held: {why}");
                }
                Err(e) => {
                    // (The API down, a disk problem: tried again next time. Out of credits, or
                    // a key turned down: the owner hears of it, once.)
                    warn!(id, "couldn't decide yet: {e:#}");
                    if let Some(t) = crate::alert::trouble(&e) {
                        self.tells(t);
                    }
                    // (It couldn't be built, for no fault of its own; or whether Claude heard isn't known, and may be paid for each time. The next pass, then two after that, then four...)
                    let building = e.is::<build::Machines>();
                    if building || e.is::<review::Dropped>() {
                        let l = self.later.entry(id).or_default();
                        // (A trouble of another kind starts from the beginning.)
                        if l.building != building {
                            *l = Later { building, ..Default::default() };
                        }
                        l.times += 1;
                        // (Three hours of it: something between here and Claude cuts it off each time. It was asked about every hour for good, and maybe paid for.)
                        l.given_up = !building && l.times >= CUT_OFF;
                        l.wait = if l.given_up { 1 } else { (1 << (l.times - 1).min(6)).min(60) };
                    } else {
                        self.later.remove(&id);
                        // (Claude had said yes to it, and it couldn't be put up.)
                        *failed |= self.said.contains_key(&id) || no_room(&e);
                    }
                    // (From what's really up: with one that didn't go up in the list all the same, it went up with the next, and was turned down as no newer than itself.)
                    self.reload();
                    return Ok(0);
                }
            }
            self.state.tries.remove(&id);
            // (Only once it's written down is it forgotten what Claude said, and how often it was asked: with a hold that couldn't be, it was asked again every minute, and paid for.)
            self.save()?;
            self.tried.remove(&id);
            self.said.remove(&id);
            self.later.remove(&id);
            self.built.remove(&id);
        }
        Ok(1)
    }

    /// Puts up what Firelit Games said yes to of what's made in the Studio. How many it was, and whether there was one that couldn't be.
    fn put_up_approved(&mut self) -> Result<(usize, bool)> {
        let (mut done, mut failed) = (0, false);
        for id in self.store.approved_made(APPROVED_BUT)? {
            let Some(sub) = self.store.get(id)? else { continue };
            match self.approved(&sub) {
                Ok(()) => {
                    // (One that waited for a person has had one now.)
                    self.state.held.remove(&id);
                    self.store.set_status(id, "listed", "It's in the Pyr Library.")?;
                    self.log(&sub, "listed", "approved in Pyr");
                    info!(id, name = %sub.name, version = %sub.version, "listed, as approved");
                }
                Err(e) if e.downcast_ref::<Itself>().is_none() => {
                    // (A full disk, the list not going up: it's tried again at the next pass, from what's really up.)
                    warn!(id, name = %sub.name, "approved, and it couldn't be put up yet: {e:#}");
                    self.reload();
                    failed = true;
                    continue;
                }
                Err(why) => {
                    let why = format!("{why:#}");
                    self.reload();
                    warn!(id, name = %sub.name, "approved, but it can't be listed: {why}");
                    self.store.set_note(id, &format!("{APPROVED_BUT}{why}"))?;
                    self.log(&sub, "held", &why);
                }
            }
            done += 1;
            self.save()?;
        }
        Ok((done, failed))
    }

    /// (By the very text that goes up: `put_up`.)
    fn list_is_full(&self) -> bool {
        let (l, cert) = self.state.library2.as_ref().zip(self.cert2.as_ref()).unwrap_or((&self.state.library, &self.cert));
        serde_json::to_string_pretty(&library::sign_as_keeper(&self.key, cert, l)).map_or(true, |t| t.len() > LONGEST_LIST)
    }

    /// The list what's made in the Studio goes in: the one Pyrs read that know of it.
    fn made_list(&mut self) -> &mut Library {
        match &mut self.state.library2 {
            Some(l) => l,
            None => &mut self.state.library,
        }
    }

    /// One that was approved: a new version of what's listed, or a first one under a name nobody has.
    fn approved(&mut self, sub: &Sub) -> Result<()> {
        let files = sub.decoded().ok_or_else(|| Itself("its files don't decode".into()))?;
        let r = made::check(&files);
        if !r.ok() {
            return Err(Itself(format!("it isn't right: {}", r.problems.join(" "))).into());
        }
        // (It went up, and the Keeper stopped before it could say so.)
        let version = r.manifest.version.trim();
        if let Some(id) = self.state.links.get(&sub.id).and_then(|l| l.strip_prefix("made:")).map(str::to_string)
            && self.made_list().made.iter().any(|m| m.id == id && m.version() == version)
        {
            return Ok(());
        }
        let before = match self.store.listed_ancestor(sub.id)? {
            Some(l) => self.entry_for(&l).and_then(|l| l.strip_prefix("made:").map(str::to_string)),
            None => None,
        };
        let name = r.manifest.name.trim().to_lowercase();
        let named = |l: &Library, but: Option<&str>| {
            l.made.iter().any(|m| m.name().to_lowercase() == name && Some(m.id.as_str()) != but) || l.plugins.iter().any(|p| p.name.trim().to_lowercase() == name)
        };
        if named(&self.state.library, before.as_deref()) || self.state.library2.as_ref().is_some_and(|l| named(l, before.as_deref())) {
            return Err(Itself(format!("there's one called {} already", r.manifest.name.trim())).into());
        }
        let id = match before {
            Some(id) => id,
            None => self.free_id(&name, r.what)?,
        };
        self.put_up_made(sub, id, &r, &files, "Looked over by Firelit Games.".into())
    }

    /// An id for a new one, by its name.
    fn free_id(&self, name: &str, what: What) -> Result<String> {
        let slug: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect::<String>().split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-").chars().take(34).collect();
        let slug = slug.trim_matches('-').to_string();
        let slug = if slug.len() < 2 { format!("{}-{slug}", what.sent_as()).trim_end_matches('-').to_string() } else { slug };
        let taken = |id: &str| {
            let has = |l: &Library| l.find(id).is_some() || l.made.iter().any(|m| m.id == id);
            has(&self.state.library) || self.state.library2.as_ref().is_some_and(has) || self.state.unlisted.iter().any(|u| u == id || u.strip_prefix("made:") == Some(id)) || PYR_DOES_ITSELF.contains(&id)
        };
        (1..100).map(|n| if n == 1 { slug.clone() } else { format!("{slug}-{n}") }).find(|id| library::valid_id(id) && !taken(id)).ok_or_else(|| Itself("there's no id for it".into()).into())
    }

    fn put_up_made(&mut self, sub: &Sub, id: String, r: &made::Report, files: &[(String, Vec<u8>)], review: String) -> Result<()> {
        if self.list_is_full() {
            return Err(Itself("the Library's list is as long as it can be: something has to be taken off it first".into()).into());
        }
        let version = r.manifest.version.trim().to_string();
        if let Some(m) = self.made_list().made.iter().find(|m| m.id == id)
            && !pyr_proto::release::newer(&version, m.version())
        {
            return Err(Itself(format!("its version ({version}) isn't newer than the listed one ({})", m.version())).into());
        }
        let dir = format!("{id}/{version}");
        let list = files.iter().map(|(rel, b)| self.put_file(&dir, rel, b)).collect::<Result<Vec<File>>>()?;
        // (The first Pyr that runs them is the first that knows of them at all.)
        let e = MadeEntry { id: id.clone(), what: r.what, manifest: r.manifest.clone(), description: String::new(), files: list, review, updated: now(), needs: String::new() };
        e.check().map_err(Itself)?;
        list_made(&mut self.made_list().made, e);
        // (Written down as it's put up: see `approved`.)
        self.state.links.insert(sub.id, format!("made:{id}"));
        self.publish()
    }

    /// The Library entry a listed submission is, by link or (the first time) by name and kind.
    fn entry_for(&mut self, listed: &Sub) -> Option<String> {
        if let Some(id) = self.state.links.get(&listed.id) {
            return Some(id.clone());
        }
        let name = listed.name.trim().to_lowercase();
        let mut found: Vec<String> = if What::of_sent(&listed.kind).is_some() {
            self.made_list().made.iter().filter(|m| m.name().to_lowercase() == name).map(|m| format!("made:{}", m.id)).collect()
        } else if listed.kind == pyr_proto::control::SKIN_KIND {
            self.state.library.skins.iter().filter(|s| s.name.trim().to_lowercase() == name).map(|s| format!("skin:{}", s.id)).collect()
        } else {
            let kind = if listed.kind == "program" { Kind::Program } else { Kind::Addon };
            self.state.library.plugins.iter().filter(|p| p.kind == kind && p.name.trim().to_lowercase() == name).map(|p| p.id.clone()).collect()
        };
        // (One skin's there twice while older Pyrs have a version of their own.)
        found.dedup();
        (found.len() == 1).then(|| {
            self.state.links.insert(listed.id, found[0].clone());
            found[0].clone()
        })
    }

    /// What to do with one submission (and, for an approval, it's published by the time this
    /// returns).
    pub fn decide(&mut self, sub: &Sub) -> Result<Decision> {
        let Some(listed) = self.store.listed_ancestor(sub.id)? else {
            return Ok(Decision::Hold("it isn't a new version of something already in the Library (a first version is always looked at by a person)".into()));
        };
        let Some(link) = self.entry_for(&listed) else {
            return Ok(Decision::Hold(format!("#{} isn't matched to one Library listing", listed.id)));
        };
        if sub.kind != listed.kind {
            return Ok(Decision::Reject(format!("it's a {}, but #{} is a {}", sub.kind, listed.id, listed.kind)));
        }
        let Some(files) = sub.decoded() else { return Ok(Decision::Reject("its files don't decode".into())) };
        let Some(old_files) = listed.decoded() else { return Ok(Decision::Hold("the listed version's files don't decode".into())) };
        if sub.kind == "program" {
            return Ok(Decision::Hold("programs run outside Pyr's sandbox, so a person looks at every version".into()));
        }
        let changes = diff::between(&old_files, &files);
        if changes.trim().is_empty() {
            return Ok(Decision::Reject("it's the same as the version that's listed".into()));
        }
        if changes.len() > 200_000 {
            return Ok(Decision::Hold("the change is too big for an automatic review".into()));
        }
        // (Before anything's paid for. Longer than Pyrs read, there'd be no Library for anybody.)
        if self.list_is_full() {
            return Ok(Decision::Hold("the Library's list is as long as it can be: something has to be taken off it first".into()));
        }
        if let Some(id) = link.strip_prefix("made:") {
            self.made(sub, id.to_string(), &files, &old_files, changes)
        } else if let Some(skin_id) = link.strip_prefix("skin:") {
            self.skin(sub, &listed, skin_id.to_string(), &files, &old_files, changes)
        } else {
            self.addon(sub, link, &files, changes)
        }
    }

    /// What Claude says of it (none: a person's decided it by hand while it was read, which can be minutes, and theirs is the one that counts).
    /// What it said is kept till the thing's settled, for as long as the Keeper runs.
    fn verdict(&mut self, sub: &Sub, req: &review::Request) -> Result<Option<Verdict>> {
        let asked = pyr_proto::release::sha256_hex(format!("{}\n{}\n{}", req.old_version, req.new_version, req.diff).as_bytes());
        let v = match self.said.get(&sub.id) {
            Some((of, v)) if *of == asked => v.clone(),
            _ => {
                let v = self.reviewer.review(req)?;
                // (Once Claude's answered again, and not with whatever's decided without it: it was told anew for each of those.)
                self.over(&[Trouble::Credits, Trouble::Key, Trouble::Model]);
                self.said.insert(sub.id, (asked, v.clone()));
                // (That may have been minutes, and what's been taken off the list meanwhile, from outside, stays off it.)
                self.reload();
                v
            }
        };
        Ok(self.store.get(sub.id)?.is_some_and(|s| s.status == "new").then_some(v))
    }

    /// The pictures that are new or changed, for Claude to look at (or why it can't).
    fn new_pictures(files: &[(String, Vec<u8>)], old: &[(String, Vec<u8>)]) -> std::result::Result<Vec<(String, String, Vec<u8>)>, String> {
        let before: BTreeMap<&str, &Vec<u8>> = old.iter().map(|(p, b)| (p.as_str(), b)).collect();
        let mut images = Vec::new();
        for (path, bytes) in files {
            // (By what's in it, whatever it's called, as Pyr takes them: a WebP that's called .jpg was refused for that three times over; and a skin's picture that was called bg.dat was
            // "binary" to Claude, and went up unseen.)
            let Some(media) = pyr_proto::control::sniff_image(bytes) else { continue };
            if before.get(path.as_str()) == Some(&bytes) {
                continue;
            }
            let side = pyr_proto::control::image_size(bytes).map_or(0, |(w, h)| w.max(h));
            if bytes.len() > CLAUDES_BYTES || side > CLAUDES_SIDE {
                return Err(format!("{path} is too big for an automatic look"));
            }
            images.push((path.clone(), media.to_string(), bytes.clone()));
        }
        if images.len() > 12 { Err("too many new pictures for an automatic look".into()) } else { Ok(images) }
    }

    /// A new version of an app or a plugin made in the Studio.
    fn made(&mut self, sub: &Sub, id: String, files: &[(String, Vec<u8>)], old: &[(String, Vec<u8>)], changes: String) -> Result<Decision> {
        let r = made::check(files);
        if !r.ok() {
            return Ok(Decision::Reject(format!("it isn't right: {}", r.problems.join(" "))));
        }
        let m = &r.manifest;
        // (It went up, and the Keeper stopped before it could say so.)
        let its = format!("made:{id}");
        if self.state.links.get(&sub.id) == Some(&its) && self.made_list().made.iter().any(|e| e.id == id && e.version() == m.version.trim()) {
            return Ok(Decision::Approve("It's in the Pyr Library.".into()));
        }
        let Some(current) = self.made_list().find_made(&id).cloned() else { return Ok(Decision::Hold("its listing is gone".into())) };
        if m.name.trim() != current.name() || m.author.trim() != current.manifest.author.trim() || r.what != current.what {
            return Ok(Decision::Hold("its name or author changed".into()));
        }
        if !pyr_proto::release::newer(m.version.trim(), current.version()) {
            return Ok(Decision::Reject(format!("its version ({}) isn't newer than the listed one ({})", m.version.trim(), current.version())));
        }
        // Nothing it didn't already use.
        let more: Vec<String> = m.uses.iter().filter(|u| !current.manifest.uses(u)).map(|u| made::can_of(u).map_or(u.clone(), |c| c.can.to_string())).chain(m.sites.iter().filter(|s| !current.manifest.sites.contains(s)).cloned()).collect();
        if !more.is_empty() {
            return Ok(Decision::Hold(format!("it wants to use more than before ({}): a person decides that", more.join(", "))));
        }
        let images = match Self::new_pictures(files, old) {
            Ok(i) => i,
            Err(why) => return Ok(Decision::Hold(why)),
        };
        let changed = files.iter().filter(|(p, b)| changes.contains(&format!("+++ b/{p}\n")) && b.len() < 60_000).filter_map(|(p, b)| String::from_utf8(b.clone()).ok().map(|s| (p.clone(), s))).collect();
        let req = review::Request {
            kind: r.what.sent_as().into(),
            name: current.name().to_string(),
            old_version: current.version().to_string(),
            new_version: m.version.trim().to_string(),
            author: m.author.clone(),
            permissions: m.says(r.what).0,
            diff: changes,
            changed_files: changed,
            images,
        };
        let Some(v) = self.verdict(sub, &req)? else { return Ok(Decision::Decided) };
        if self.made_list().find_made(&id).is_none() {
            return Ok(Decision::Hold("its listing is gone".into()));
        }
        let decision = self.decision(&v);
        if let Decision::Approve(_) = decision {
            self.put_up_made(sub, id, &r, files, whats_new(&v))?;
        }
        Ok(decision)
    }

    fn skin(&mut self, sub: &Sub, listed: &Sub, id: String, files: &[(String, Vec<u8>)], old: &[(String, Vec<u8>)], changes: String) -> Result<Decision> {
        let report = pyr_proto::skin::check(files);
        if !report.ok() {
            return Ok(Decision::Reject(format!("the skin isn't right: {}", report.problems.join(" "))));
        }
        let Some(current) = self.state.library.find_skin(&id).cloned() else { return Ok(Decision::Hold("its listing is gone".into())) };
        let m = &report.manifest;
        // (It went up, and the Keeper stopped before it could say so.)
        if self.state.links.get(&sub.id) == Some(&format!("skin:{id}")) && self.state.library.skins.iter().any(|s| s.id == id && s.version == m.version.trim()) {
            return Ok(Decision::Approve("It's in the Pyr Library.".into()));
        }
        if m.name.trim() != current.name.trim() || m.author.trim() != current.author.trim() {
            return Ok(Decision::Hold("its name or author changed".into()));
        }
        if !pyr_proto::release::newer(m.version.trim(), &current.version) {
            return Ok(Decision::Reject(format!("its version ({}) isn't newer than the listed one ({})", m.version.trim(), current.version)));
        }
        let images = match Self::new_pictures(files, old) {
            Ok(i) => i,
            Err(why) => return Ok(Decision::Hold(why)),
        };
        // (Nobody can tell from its bytes what a font does: a Pyr of the older ones is gone at once with some.)
        let new = |path: &str| files.iter().find(|(p, _)| p == path).is_some_and(|f| !old.contains(f));
        if let Some((font, _)) = report.manifest.uses().into_iter().find(|(p, what)| *what == pyr_proto::skin::Use::Font && new(p)) {
            return Ok(Decision::Hold(format!("it brings another font ({font}): a person tries that on first")));
        }
        let req = review::Request {
            kind: "skin".into(),
            name: current.name.clone(),
            old_version: current.version.clone(),
            new_version: m.version.trim().to_string(),
            author: current.author.clone(),
            permissions: vec![],
            diff: changes,
            changed_files: vec![],
            images,
        };
        let Some(v) = self.verdict(sub, &req)? else { return Ok(Decision::Decided) };
        if self.state.library.find_skin(&id).is_none() {
            return Ok(Decision::Hold("its listing is gone".into()));
        }
        let decision = self.decision(&v);
        if let Decision::Approve(_) = decision {
            let dir = format!("{id}/{}", m.version.trim());
            let mut list = Vec::new();
            for (rel, bytes) in files {
                list.push(self.put_file(&dir, rel, bytes)?);
            }
            let preview = list.iter().find(|f| pyr_proto::skin::is_preview(&f.path)).cloned();
            let entry = SkinEntry {
                version: m.version.trim().to_string(),
                files: list,
                preview,
                review: whats_new(&v),
                updated: now(),
                needs: m.needs().to_string(),
                ..current
            };
            entry.check().map_err(Itself)?;
            if let Some(l2) = self.state.library2.as_mut().filter(|l2| l2.find_skin(&id).is_some()) {
                list_skin(&mut l2.skins, entry.clone());
            }
            list_skin(&mut self.state.library.skins, entry);
            // (Written down as it's put up.)
            self.state.links.insert(sub.id, format!("skin:{id}"));
            self.publish()?;
            let _ = listed;
        }
        Ok(decision)
    }

    fn addon(&mut self, sub: &Sub, id: String, files: &[(String, Vec<u8>)], changes: String) -> Result<Decision> {
        let Some(current) = self.state.library.find(&id).cloned() else { return Ok(Decision::Hold("its listing is gone".into())) };
        if current.kind != Kind::Addon {
            return Ok(Decision::Hold("programs are looked at by a person".into()));
        }
        let m = match build::manifest(files) {
            Ok(m) => m,
            Err(why) => return Ok(Decision::Hold(why)),
        };
        let version = if m.version.is_empty() { sub.version.clone() } else { m.version.clone() };
        // (It went up, and the Keeper stopped before it could say so.)
        if self.state.links.get(&sub.id) == Some(&id) && current.version == version {
            return Ok(Decision::Approve("It's in the Pyr Library.".into()));
        }
        if !pyr_proto::release::newer(&version, &current.version) {
            return Ok(Decision::Reject(format!("its version ({version}) isn't newer than the listed one ({})", current.version)));
        }
        // No permission it didn't already have.
        let mut perms: Vec<Permission> = Vec::new();
        for p in &m.permissions {
            match serde_json::from_value::<Permission>(serde_json::Value::String(p.clone())) {
                Ok(p) => perms.push(p),
                Err(_) => return Ok(Decision::Hold(format!("it asks for {p:?}, which isn't a permission Pyr knows"))),
            }
        }
        if let Some(extra) = perms.iter().find(|p| !current.permissions.contains(p)) {
            return Ok(Decision::Hold(format!("it asks for a new permission ({}): a person decides that", extra.describe())));
        }
        let of = pyr_proto::release::sha256_hex(files.iter().map(|(p, b)| format!("{p} {}\n", pyr_proto::release::sha256_hex(b))).collect::<String>().as_bytes());
        let wasm = match self.built.get(&sub.id).filter(|(its, _)| *its == of) {
            Some((_, w)) => w.clone(),
            None => {
                let built = self.builder.build_addon(files);
                // (That may have been ten minutes. What's been taken off the list meanwhile, from outside, stays off it: where it didn't build, what was written down next was from before.)
                self.reload();
                match built {
                    Ok(w) => {
                        self.built.insert(sub.id, (of, w.clone()));
                        w
                    }
                    // (With no room on the disk to build it in, or no time, it's no fault of its own.)
                    Err(e) if e.is::<build::Machines>() || e.is::<build::TooMuch>() || no_room(&e) => return Err(e),
                    Err(e) => return Ok(Decision::Reject(format!("it didn't build in the Library's sandbox: {e:#}"))),
                }
            }
        };
        let changed: Vec<(String, String)> = files
            .iter()
            .filter(|(p, b)| p.ends_with(".rs") && changes.contains(&format!("+++ b/{p}\n")) && b.len() < 60_000)
            .filter_map(|(p, b)| String::from_utf8(b.clone()).ok().map(|s| (p.clone(), s)))
            .collect();
        let req = review::Request {
            kind: "addon".into(),
            name: current.name.clone(),
            old_version: current.version.clone(),
            new_version: version.clone(),
            author: current.author.clone(),
            permissions: perms.iter().map(|p| p.describe().to_string()).collect(),
            diff: changes,
            changed_files: changed,
            images: vec![],
        };
        let Some(v) = self.verdict(sub, &req)? else { return Ok(Decision::Decided) };
        // (As it's listed now: building it and having it read took minutes, and somebody may have changed what's said of it since, or put another version up.)
        let Some(current) = self.state.library.find(&id).cloned() else { return Ok(Decision::Hold("its listing is gone".into())) };
        if !pyr_proto::release::newer(&version, &current.version) {
            return Ok(Decision::Hold(format!("{} was listed while it was looked at", current.version)));
        }
        let decision = self.decision(&v);
        if let Decision::Approve(_) = decision {
            let file = self.put_file(&format!("{id}/{version}"), &format!("{}.wasm", m.package.replace('-', "_")), &wasm)?;
            let entry = Entry { version: version.clone(), wasm: Some(file), permissions: perms, review: whats_new(&v), updated: now(), ..current };
            entry.check().map_err(Itself)?;
            if let Some(l2) = &mut self.state.library2
                && let Some(e) = l2.plugins.iter_mut().find(|e| e.id == id)
            {
                *e = entry.clone();
            }
            if let Some(e) = self.state.library.plugins.iter_mut().find(|e| e.id == id) {
                *e = entry;
            }
            // (Written down as it's put up.)
            self.state.links.insert(sub.id, id);
            self.publish()?;
        }
        Ok(decision)
    }

    fn decision(&self, v: &Verdict) -> Decision {
        let why = if v.note_to_author.trim().is_empty() { v.reasons.join(" ") } else { v.note_to_author.trim().to_string() };
        let why: String = why.chars().filter(|c| !c.is_control()).take(600).collect();
        match v.decision.as_str() {
            "approve" => Decision::Approve(format!("Listed by the Pyr Library Keeper. {why}")),
            "reject" => Decision::Reject(why),
            _ => Decision::Hold(why),
        }
    }

    /// A file into the website's library (`files/<dir>/<rel>`), and how the list names it.
    fn put_file(&self, dir: &str, rel: &str, bytes: &[u8]) -> Result<File> {
        let rel_path = build::safe_rel(rel).context("not a plain path")?;
        build::safe_rel(dir).context("not a plain folder")?;
        let to = self.cfg.web_library.join("files").join(dir).join(rel_path);
        std::fs::create_dir_all(to.parent().context("parent")?)?;
        let tmp = to.with_extension("keeper-tmp");
        std::fs::write(&tmp, bytes)?;
        std::fs::rename(&tmp, &to)?;
        Ok(File { path: rel.to_string(), url: format!("files/{dir}/{rel}"), sha256: pyr_proto::release::sha256_hex(bytes), size: bytes.len() as u64 })
    }

    /// Takes in a list Firelit Games signed (with the release key itself: a new listing, a
    /// program's new version endorsed: see `merge`), and puts it up signed by the Keeper.
    pub fn import(&mut self, signed_text: &str) -> Result<()> {
        let signed: library::Signed = serde_json::from_str(signed_text)?;
        anyhow::ensure!(signed.cert.is_none(), "only a list signed with the release key itself can be taken in");
        // Signed with the new release key (once it's set up), or the one before it.
        let new_key = (!self.cfg.release_key2.is_empty()).then(|| library::open_whole(signed_text, &self.cfg.release_key2).ok()).flatten();
        let lib = match new_key {
            Some(lib) => lib,
            None => library::open_whole(signed_text, &self.cfg.release_key).map_err(anyhow::Error::msg)?,
        };
        self.reload();
        match &mut self.state.library2 {
            Some(l2) => {
                // Each list with the programs its Pyrs can believe (the add-ons and skins in
                // both).
                merge_into(l2, &self.state.unlisted, endorsed_by(&lib, &self.cfg.release_key2));
                merge_into(&mut self.state.library, &self.state.unlisted, endorsed_by(&lib, &self.cfg.release_key));
            }
            None => merge(&mut self.state, lib),
        }
        self.publish()
    }

    /// Takes a plugin or a skin off the list (by its id, or by its name when only one has it),
    /// and puts the list up again; returns its name. A new version sent in for it after is left
    /// for a person (its listing's gone).
    pub fn unlist(&mut self, which: &str) -> Result<String> {
        self.reload();
        let which = which.trim();
        let name = which.to_lowercase();
        let skin_id = which.strip_prefix("skin:").unwrap_or(which);
        // (In either list: a program the new release key endorsed is only in the second.)
        let lists: Vec<&Library> = std::iter::once(&self.state.library).chain(self.state.library2.as_ref()).collect();
        let mut by_id: Vec<String> = Vec::new();
        let mut by_name: Vec<String> = Vec::new();
        for lib in &lists {
            by_id.extend(lib.plugins.iter().filter(|p| p.id == which).map(|p| p.id.clone()).chain(lib.skins.iter().filter(|s| s.id == skin_id).map(|s| format!("skin:{}", s.id))));
            by_name.extend(lib.plugins.iter().filter(|p| p.name.trim().to_lowercase() == name).map(|p| p.id.clone()).chain(lib.skins.iter().filter(|s| s.name.trim().to_lowercase() == name).map(|s| format!("skin:{}", s.id))));
            let made = |m: &&MadeEntry| format!("made:{}", m.id);
            by_id.extend(lib.made.iter().filter(|m| m.id == which.strip_prefix("made:").unwrap_or(which)).map(|m| made(&m)));
            by_name.extend(lib.made.iter().filter(|m| m.name().to_lowercase() == name).map(|m| made(&m)));
        }
        let mut found = if by_id.is_empty() { by_name } else { by_id };
        found.dedup();
        found.sort();
        found.dedup();
        anyhow::ensure!(!found.is_empty(), "nothing in the list is called {which}");
        anyhow::ensure!(found.len() == 1, "more than one is called {which}: say which by its id ({})", found.join(", "));
        let link = found[0].clone();
        let mut gone = None;
        for lib in std::iter::once(&mut self.state.library).chain(self.state.library2.as_mut()) {
            if let Some(id) = link.strip_prefix("made:") {
                if let Some(m) = lib.find_made(id) {
                    gone = Some(m.name().to_string());
                    lib.made.retain(|m| m.id != id);
                }
                continue;
            }
            match link.strip_prefix("skin:") {
                Some(id) => {
                    if let Some(s) = lib.find_skin(id) {
                        gone = Some(s.name.clone());
                        lib.skins.retain(|s| s.id != id);
                    }
                }
                None => {
                    if let Some(i) = lib.plugins.iter().position(|p| p.id == link) {
                        gone = Some(lib.plugins.remove(i).name);
                    }
                }
            }
        }
        let gone = gone.context("it's gone already")?;
        self.state.links.retain(|_, l| *l != link);
        if !self.state.unlisted.contains(&link) {
            self.state.unlisted.push(link.clone());
        }
        self.publish()?;
        info!(id = %link, "taken off the list: {gone}");
        Ok(gone)
    }

    /// Signs the list and puts it up (`index3.json`, replaced in one step), and the list for
    /// the new release key (`index4.json`) once it's set up; never with a program Pyr does
    /// itself in it (one kept from before goes now).
    pub fn publish(&mut self) -> Result<()> {
        if without_pyrs_own(&mut self.state.library) {
            info!("programs Pyr does itself now taken off the list");
        }
        let issued = now();
        let lib = &mut self.state.library;
        lib.issued = issued;
        lib.expires = (issued + self.cfg.valid_days * 86_400).min(self.cert.not_after);
        // (Once the release key before the new one can't certify it again, its list stays as it
        // last went up, till its date: the new key's goes on.)
        if self.cert2.is_some() && self.cert.not_after < issued + 86_400 {
            warn!("the certificate from the release key before has run out: index3.json is no longer put up");
        } else {
            put_up(&self.cfg.web_library.join("index3.json"), &self.key, &self.cert, lib, &self.cfg.release_key)?;
        }
        if let (Some(l2), Some(cert2)) = (&mut self.state.library2, &self.cert2) {
            without_pyrs_own(l2);
            l2.issued = issued;
            l2.expires = (issued + self.cfg.valid_days * 86_400).min(cert2.not_after);
            put_up(&self.cfg.web_library.join("index4.json"), &self.key, cert2, l2, &self.cfg.release_key2)?;
        }
        self.save()
    }
}

/// Signs a list as the Keeper (with the release key's certificate `cert`) and puts it up at
/// `path`, replaced in one step, once it opens as Pyr opens it.
fn put_up(path: &Path, key: &Identity, cert: &KeeperCert, lib: &Library, release_key: &str) -> Result<()> {
    let signed = library::sign_as_keeper(key, cert, lib);
    let text = serde_json::to_string_pretty(&signed)?;
    // (Whatever it was that made it that long: with a longer one up, there'd be no Library for anybody.)
    if text.len() > PYR_READS {
        return Err(Itself("with it the Library's list would be longer than Pyr reads".into()).into());
    }
    let check = library::open(&text, release_key).map_err(anyhow::Error::msg)?;
    anyhow::ensure!(check.plugins.len() == lib.plugins.len(), "a plugin in the list wouldn't be believed (a program without an endorsement?)");
    let tmp = path.with_extension("keeper-tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(tmp, path)?;
    Ok(())
}

/// There's no room on this machine's disk. (By what kind of error it is: its words may be what somebody wrote in what they sent.)
fn no_room(e: &anyhow::Error) -> bool {
    use std::io::ErrorKind::{QuotaExceeded, ReadOnlyFilesystem, StorageFull};
    e.chain().filter_map(|c| c.downcast_ref::<std::io::Error>()).any(|e| matches!(e.kind(), QuotaExceeded | ReadOnlyFilesystem | StorageFull))
}

fn whats_new(v: &Verdict) -> String {
    let w: String = v.whats_new.chars().filter(|c| !c.is_control()).take(300).collect();
    format!("New in this version: {w} (Checked, built and reviewed by the Pyr Library Keeper.)")
}
