//! What people made in the Studio, on this PC (0.17.0): apps and plugins from the Pyr Library, each a folder with its files as
//! the signed list has them. They're looked over by Pyr's own rules as well (`pyr_proto::made`), and one that says in its folder
//! that it uses anything else than the list said isn't installed: what was read before "Get" is what's got.
//!
//! They're kept apart from the programs and add-ons (`installed.json` there): a Pyr from before that wouldn't know what to make
//! of them, and would lose the rest of its list over it.

use std::path::{Path, PathBuf};

use pyr_proto::library::MadeEntry;
use pyr_proto::made::{self, Manifest, What};
use pyr_proto::release::sha256_hex;
use serde::{Deserialize, Serialize};

use super::install::{InstalledFile, agent, download, now, put_in_place};

const INSTALLED_FILE: &str = "installed.json";

/// Where they live: in the plugins folder, in one of their own. (An id has no dot in it: what's beside their folders is Pyr's.)
pub fn dir(plugins: &Path) -> PathBuf {
    plugins.join("made")
}

/// What one keeps on this PC.
pub fn saves(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.saves.json"))
}

/// What a plugin's to be woken for later.
pub fn timers(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.timers.json"))
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Made {
    pub id: String,
    pub what: What,
    pub manifest: Manifest,
    pub files: Vec<InstalledFile>,
    pub installed_at: i64,
    /// A plugin that's on.
    #[serde(default = "yes")]
    pub enabled: bool,
}

fn yes() -> bool {
    true
}

impl Made {
    pub fn name(&self) -> &str {
        self.manifest.name.trim()
    }

    pub fn version(&self) -> &str {
        self.manifest.version.trim()
    }

    /// What it goes by between those who play it together: the same version of the same one.
    pub fn plays(&self) -> String {
        format!("{}@{}", self.id, self.version())
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Installed {
    pub made: Vec<Made>,
}

impl Installed {
    pub fn load(dir: &Path) -> Installed {
        std::fs::read(dir.join(INSTALLED_FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> Result<(), String> {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let tmp = dir.join(format!("{INSTALLED_FILE}.tmp"));
        std::fs::write(&tmp, serde_json::to_vec_pretty(self).unwrap_or_default()).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, dir.join(INSTALLED_FILE)).map_err(|e| e.to_string())
    }

    pub fn get(&self, id: &str) -> Option<&Made> {
        self.made.iter().find(|m| m.id == id)
    }

    pub fn put(&mut self, m: Made) {
        self.made.retain(|q| q.id != m.id);
        self.made.push(m);
        self.made.sort_by_key(|m| m.name().to_lowercase());
    }
}

/// Installs (or updates) `entry` into `dir/<id>`: every file downloaded and checked against the list, all of it looked over,
/// and the folder put in place whole. `progress(done, total)` in bytes. (One that was off stays off: the caller's to see to.)
pub fn install(dir: &Path, index_url: &str, entry: &MadeEntry, mut progress: impl FnMut(u64, u64)) -> Result<Made, String> {
    entry.check()?;
    let (total, mut done) = (entry.size(), 0u64);
    let agent = agent();
    let mut files = Vec::with_capacity(entry.files.len());
    for f in &entry.files {
        let bytes = download(&agent, &super::library::file_url(index_url, &f.url), f.size, &f.sha256, |n| {
            done += n;
            progress(done, total);
        })?;
        files.push((f.path.clone(), bytes));
    }
    looked_over(entry, &files)?;
    put_in_place(dir, &entry.id, &files)?;
    Ok(Made {
        id: entry.id.clone(),
        what: entry.what,
        manifest: entry.manifest.clone(),
        files: entry.files.iter().map(|f| InstalledFile { path: f.path.clone(), sha256: f.sha256.clone() }).collect(),
        installed_at: now(),
        enabled: true,
    })
}

/// It's what the list said it is, and right.
fn looked_over(entry: &MadeEntry, files: &[(String, Vec<u8>)]) -> Result<(), String> {
    let r = made::check(files);
    if !r.ok() {
        return Err(format!("it doesn't pass Pyr's checks ({}), so it wasn't installed", r.problems.join(" ")));
    }
    if r.what != entry.what || r.manifest != entry.manifest {
        return Err("what's in it isn't what the Pyr Library says it is, so it wasn't installed".into());
    }
    Ok(())
}

/// Its files, each still the one that was checked when it was installed.
pub fn files(dir: &Path, m: &Made) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut out = Vec::with_capacity(m.files.len());
    for f in &m.files {
        if !pyr_proto::library::valid_path(&f.path) {
            return Err(format!("{} has a file in an odd place", m.name()));
        }
        let bytes = std::fs::read(dir.join(&m.id).join(&f.path)).map_err(|e| format!("{}'s {} can't be read ({e}): get it again", m.name(), f.path))?;
        if sha256_hex(&bytes) != f.sha256 {
            return Err(format!("{}'s files changed since it was installed: get it again", m.name()));
        }
        out.push((f.path.clone(), bytes));
    }
    Ok(out)
}

/// Takes it off this PC, and what it kept here.
pub fn uninstall(dir: &Path, id: &str) -> Result<(), String> {
    if !pyr_proto::library::valid_id(id) {
        return Err("that isn't one".into());
    }
    let home = dir.join(id);
    if home.exists() {
        std::fs::remove_dir_all(&home).map_err(|e| format!("couldn't take its files away: {e}"))?;
    }
    nothing_saved(dir, id);
    Ok(())
}

/// What it kept on this PC is off it.
pub fn nothing_saved(dir: &Path, id: &str) {
    for f in [saves(dir, id), timers(dir, id)] {
        let _ = std::fs::remove_file(f);
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use pyr_proto::library::File;

    /// What we made ourselves, as it's put in the Library with a release (`scripts/make-made.sh`): it's looked over by the rules anybody's is, there's nothing worth a look in it, each
    /// says what it is, and there's more said of it on its page.
    #[test]
    fn what_we_made_is_as_it_should_be() {
        let from = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/made");
        let said: std::collections::BTreeMap<String, String> = serde_json::from_slice(&std::fs::read(from.join("listing.json")).unwrap()).unwrap();
        let mut names = Vec::new();
        for d in std::fs::read_dir(&from).unwrap().flatten().filter(|d| d.path().is_dir()) {
            let id = d.file_name().to_string_lossy().into_owned();
            let files: Vec<(String, Vec<u8>)> = std::fs::read_dir(d.path()).unwrap().flatten().map(|f| (f.file_name().to_string_lossy().into_owned(), std::fs::read(f.path()).unwrap())).collect();
            let r = made::check(&files);
            assert!(r.ok() && r.notes.is_empty(), "{id}: {:?} {:?}", r.problems, r.notes);
            assert_eq!(entry(&id, &files).check(), Ok(()));
            assert_eq!((r.manifest.author.as_str(), id.as_str()), ("Firelit Games", r.manifest.name.to_lowercase().replace(' ', "-").as_str()));
            assert!(said.get(&id).is_some_and(|s| s.len() > 80), "{id}: nothing's said about it");
            names.push(id);
        }
        names.sort();
        assert_eq!(names, said.keys().cloned().collect::<Vec<_>>());
    }

    /// What the Library would have for these files.
    pub fn entry(id: &str, files: &[(String, Vec<u8>)]) -> MadeEntry {
        let r = made::check(files);
        assert!(r.ok(), "{:?}", r.problems);
        MadeEntry {
            id: id.into(),
            what: r.what,
            manifest: r.manifest,
            description: String::new(),
            files: files.iter().map(|(p, b)| File { path: p.clone(), url: format!("files/{id}/1/{p}"), sha256: sha256_hex(b), size: b.len() as u64 }).collect(),
            review: String::new(),
            updated: 0,
            needs: String::new(),
        }
    }

    fn polls(uses: &str) -> Vec<(String, Vec<u8>)> {
        vec![("plugin.json".into(), format!(r#"{{"name":"Polls","version":"1.2","uses":[{uses}]}}"#).into_bytes()), ("main.js".into(), b"// hello".to_vec())]
    }

    /// Installed from the web as the list has it, read back, and gone again with all it kept.
    #[test]
    fn one_is_installed_and_removed_whole() {
        let base = super::super::library::temp_dir("made");
        let files = polls(r#""button","chat""#);
        let e = entry("polls", &files);
        let url = super::super::install::tests::serve(files.iter().map(|(p, b)| (format!("/library/files/polls/1/{p}"), b.clone())).collect());
        let d = dir(&base);
        let mut told = Vec::new();
        let m = install(&d, &url, &e, |a, b| told.push((a, b))).unwrap();
        assert_eq!((m.id.as_str(), m.name(), m.version(), m.what, m.enabled, m.plays().as_str()), ("polls", "Polls", "1.2", What::Plugin, true, "polls@1.2"));
        assert_eq!(told.last(), Some(&(e.size(), e.size())));
        let mut all = Installed::default();
        all.put(m.clone());
        all.save(&d).unwrap();
        assert_eq!(Installed::load(&d).get("polls"), Some(&m));
        assert_eq!(super::files(&d, &m).unwrap(), files);
        // Changed on the disk since: it doesn't run.
        std::fs::write(d.join("polls").join("main.js"), b"// goodbye").unwrap();
        assert!(super::files(&d, &m).unwrap_err().contains("changed since"));
        std::fs::write(saves(&d, "polls"), b"{}").unwrap();
        std::fs::write(timers(&d, "polls"), b"[]").unwrap();
        uninstall(&d, "polls").unwrap();
        assert!(!d.join("polls").exists() && !saves(&d, "polls").exists() && !timers(&d, "polls").exists() && d.join(INSTALLED_FILE).exists());
        assert!(uninstall(&d, "../up").is_err());
        let _ = std::fs::remove_dir_all(base);
    }

    /// One whose folder says it uses more than the list said is turned away: what's read before it's got is what it is.
    #[test]
    fn one_that_says_something_else_is_turned_away() {
        let said = entry("polls", &polls(r#""button""#));
        let more = polls(r#""button","messages""#);
        assert!(looked_over(&said, &polls(r#""button""#)).is_ok());
        assert!(looked_over(&said, &more).unwrap_err().contains("isn't what the Pyr Library says"));
        assert!(looked_over(&said, &polls(r#""button","files""#)).unwrap_err().contains("doesn't pass"));
    }
}
