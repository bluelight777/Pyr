//! Going through what's waiting, one submission at a time, and publishing what passes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use pyr_proto::crypto::Identity;
use pyr_proto::library::{self, Entry, File, KeeperCert, Kind, Library, Permission, SkinEntry};
use serde::{Deserialize, Serialize};
use tracing::{info, warn};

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
    /// skins as "skin:<id>").
    pub links: BTreeMap<i64, String>,
    /// Submissions left for a person (not looked at again).
    pub held: BTreeMap<i64, String>,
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
                }
            }
            None => into.plugins.push(e),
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

/// Puts a skin's version in a list, in place of the one before it. One that older Pyrs can't wear (it `needs` a newer
/// one: there's something in it they don't know) goes before the one they have, which stays there for them: a Pyr takes
/// the first of a name that fits it (`library::open`, since 0.8.1). With none that did, they took it off whoever wore it,
/// saying it had been taken out of the Library (0.16.28).
fn list_skin(skins: &mut Vec<SkinEntry>, e: SkinEntry) {
    let at = skins.iter().position(|s| s.id == e.id).unwrap_or(skins.len());
    skins.retain(|s| s.id != e.id || pyr_proto::release::newer(&e.needs, &s.needs));
    skins.insert(at, e);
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
}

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
}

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
        let mut k = Keeper { cfg, store, reviewer, builder, key, cert, cert2, state };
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
        let mut done = 0;
        for id in self.store.pending()? {
            if self.state.held.contains_key(&id) {
                continue;
            }
            let Some(sub) = self.store.get(id)? else { continue };
            match self.decide(&sub) {
                Ok(Decision::Approve(note)) => {
                    self.store.set_status(id, "listed", &note)?;
                    self.log(&sub, "listed", &note);
                    info!(id, name = %sub.name, version = %sub.version, "listed");
                }
                Ok(Decision::Reject(why)) => {
                    self.store.set_status(id, "rejected", &why)?;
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
                        crate::alert::raise(&self.store, &self.cfg.state_dir, t);
                    }
                    continue;
                }
            }
            crate::alert::clear(&self.cfg.state_dir);
            done += 1;
            self.save()?;
        }
        // Signed again well before it runs out.
        if self.state.library.expires > 0 && self.state.library.expires - now() < 7 * 86_400 && !self.state.library.plugins.is_empty() {
            self.publish()?;
        }
        Ok(done)
    }

    /// The Library entry a listed submission is, by link or (the first time) by name and kind.
    fn entry_for(&mut self, listed: &Sub) -> Option<String> {
        if let Some(id) = self.state.links.get(&listed.id) {
            return Some(id.clone());
        }
        let name = listed.name.trim().to_lowercase();
        let mut found: Vec<String> = if listed.kind == pyr_proto::control::SKIN_KIND {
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
        if let Some(skin_id) = link.strip_prefix("skin:") {
            self.skin(sub, &listed, skin_id.to_string(), &files, &old_files, changes)
        } else {
            self.addon(sub, link, &files, changes)
        }
    }

    fn verdict(&self, req: &review::Request) -> Result<Verdict> {
        self.reviewer.review(req)
    }

    fn skin(&mut self, sub: &Sub, listed: &Sub, id: String, files: &[(String, Vec<u8>)], old: &[(String, Vec<u8>)], changes: String) -> Result<Decision> {
        let report = pyr_proto::skin::check(files);
        if !report.ok() {
            return Ok(Decision::Reject(format!("the skin isn't right: {}", report.problems.join(" "))));
        }
        let Some(current) = self.state.library.find_skin(&id).cloned() else { return Ok(Decision::Hold("its listing is gone".into())) };
        let m = &report.manifest;
        if m.name.trim() != current.name.trim() || m.author.trim() != current.author.trim() {
            return Ok(Decision::Hold("its name or author changed".into()));
        }
        if !pyr_proto::release::newer(m.version.trim(), &current.version) {
            return Ok(Decision::Reject(format!("its version ({}) isn't newer than the listed one ({})", m.version.trim(), current.version)));
        }
        // The pictures that are new or changed, for Claude to look at.
        let before: BTreeMap<&str, &Vec<u8>> = old.iter().map(|(p, b)| (p.as_str(), b)).collect();
        let mut images = Vec::new();
        for (path, bytes) in files {
            let lower = path.to_lowercase();
            let media = if lower.ends_with(".png") {
                "image/png"
            } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
                "image/jpeg"
            } else if lower.ends_with(".webp") {
                "image/webp"
            } else if lower.ends_with(".gif") {
                "image/gif"
            } else {
                continue;
            };
            if before.get(path.as_str()) == Some(&bytes) {
                continue;
            }
            if bytes.len() > 4_500_000 {
                return Ok(Decision::Hold(format!("{path} is too big for an automatic look")));
            }
            images.push((path.clone(), media.to_string(), bytes.clone()));
        }
        if images.len() > 12 {
            return Ok(Decision::Hold("too many new pictures for an automatic look".into()));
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
        let v = self.verdict(&req)?;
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
            entry.check().map_err(anyhow::Error::msg)?;
            if let Some(l2) = self.state.library2.as_mut().filter(|l2| l2.find_skin(&id).is_some()) {
                list_skin(&mut l2.skins, entry.clone());
            }
            list_skin(&mut self.state.library.skins, entry);
            self.publish()?;
            self.state.links.insert(sub.id, format!("skin:{id}"));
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
        let wasm = match self.builder.build_addon(files) {
            Ok(w) => w,
            Err(e) => return Ok(Decision::Reject(format!("it didn't build in the Library's sandbox: {e:#}"))),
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
        let v = self.verdict(&req)?;
        let decision = self.decision(&v);
        if let Decision::Approve(_) = decision {
            let file = self.put_file(&format!("{id}/{version}"), &format!("{}.wasm", m.package.replace('-', "_")), &wasm)?;
            let entry = Entry { version: version.clone(), wasm: Some(file), permissions: perms, review: whats_new(&v), updated: now(), ..current };
            entry.check().map_err(anyhow::Error::msg)?;
            if let Some(l2) = &mut self.state.library2
                && let Some(e) = l2.plugins.iter_mut().find(|e| e.id == id)
            {
                *e = entry.clone();
            }
            if let Some(e) = self.state.library.plugins.iter_mut().find(|e| e.id == id) {
                *e = entry;
            }
            self.publish()?;
            self.state.links.insert(sub.id, id);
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
    let check = library::open(&text, release_key).map_err(anyhow::Error::msg)?;
    anyhow::ensure!(check.plugins.len() == lib.plugins.len(), "a plugin in the list wouldn't be believed (a program without an endorsement?)");
    let tmp = path.with_extension("keeper-tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(tmp, path)?;
    Ok(())
}

fn whats_new(v: &Verdict) -> String {
    let w: String = v.whats_new.chars().filter(|c| !c.is_control()).take(300).collect();
    format!("New in this version: {w} (Checked, built and reviewed by the Pyr Library Keeper.)")
}
