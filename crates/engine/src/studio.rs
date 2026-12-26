//! The Studio's projects (0.17.0): the apps, plugins and skins someone's making, each a folder of its own in Pyr's settings
//! folder, `studio/<id>/`, with the project's own files in it and nothing else. What Pyr knows of one besides (when it was
//! made, what was sent in as which number, what was said about it) is beside it, `studio/<id>.json`, and the way back from
//! each change an AI made, `studio/<id>.back/`.
//!
//! Everything that's done to a project's files goes through here: by the Studio itself, and by an AI that's been let in
//! ([`door`]). A name can't lead out of the project's folder: it's letters, digits, dots, dashes and underscores, three
//! folders deep at most, and nothing on the way may be a link to somewhere else.

pub mod door;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use pyr_proto::control::{PluginSubmission, SourceFile};
use pyr_proto::library::valid_path;
use pyr_proto::made::{self, What};
use pyr_proto::skin;
use serde::{Deserialize, Serialize};

/// How apps and plugins are made, for whoever makes one and for an AI that helps (apps/STUDIO.md).
pub const GUIDE: &str = include_str!("../../../apps/STUDIO.md");

/// Ways back kept for a project.
const BACKS: usize = 20;
/// What was said about a project that's kept (lines).
const TALK: usize = 400;

/// How a project's file is called when it's handed to somebody: a zip of its folder.
pub const PACKED: &str = ".pyrapp";

/// A message that's a file and nothing else, in words: something from the Studio is there to be tried, and called by its name.
pub fn sent(file: &str) -> String {
    match file.len().checked_sub(PACKED.len()).and_then(|n| file.split_at_checked(n)) {
        Some((name, end)) if !name.trim().is_empty() && end.eq_ignore_ascii_case(PACKED) => format!("sent you {name} to try"),
        _ => format!("sent a file: {file}"),
    }
}

/// A project in one file.
pub fn pack(files: &[(String, Vec<u8>)]) -> Result<Vec<u8>> {
    use std::io::Write;
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (path, bytes) in files {
        // (Pictures and sounds are packed as they are.)
        let how = if matches!(made::sort_of(path), Some((made::Sort::Text, _))) { zip::CompressionMethod::Deflated } else { zip::CompressionMethod::Stored };
        z.start_file(path.as_str(), zip::write::SimpleFileOptions::default().compression_method(how))?;
        z.write_all(bytes)?;
    }
    Ok(z.finish()?.into_inner())
}

/// And out of it again: a stranger's file, so no more of it than a project may hold, whatever it says, and only names one may
/// have in it. (What's in the files is looked at by whoever wants to run it: `made::check`.)
pub fn unpack(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| anyhow!("It isn't something made in Pyr's Studio."))?;
    let (most, count) = What::App.most();
    if z.len() > count {
        bail!("There are far too many files in it.");
    }
    let (mut out, mut left) = (Vec::new(), most as u64);
    for i in 0..z.len() {
        let f = z.by_index(i).map_err(|e| anyhow!("It can't be read: {e}"))?;
        if f.is_dir() {
            continue;
        }
        let path = f.name().map_err(|e| anyhow!("It can't be read: {e}"))?.into_owned();
        if !valid_path(&path) {
            bail!("There's a file in an odd place in it.");
        }
        let mut b = Vec::new();
        f.take(left.min(made::MAX_FILE as u64) + 1).read_to_end(&mut b).map_err(|e| anyhow!("It can't be read: {e}"))?;
        if b.len() as u64 > left.min(made::MAX_FILE as u64) {
            bail!("It's too big.");
        }
        left -= b.len() as u64;
        out.push((path, b));
    }
    out.sort();
    Ok(out)
}

/// What's being made.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    App,
    Plugin,
    Skin,
}

impl Sort {
    pub const ALL: [Sort; 3] = [Sort::App, Sort::Plugin, Sort::Skin];

    pub fn name(self) -> &'static str {
        match self {
            Sort::App => "App",
            Sort::Plugin => "Plugin",
            Sort::Skin => "Skin",
        }
    }

    /// The file that says what it is, at the top of its folder.
    pub fn manifest(self) -> &'static str {
        match self {
            Sort::App => What::App.manifest(),
            Sort::Plugin => What::Plugin.manifest(),
            Sort::Skin => skin::MANIFEST,
        }
    }

    /// The most a project may have in it (bytes, files), and in one file.
    fn most(self) -> (usize, usize, usize) {
        match self {
            Sort::App => (What::App.most().0, What::App.most().1, made::MAX_FILE),
            Sort::Plugin => (What::Plugin.most().0, What::Plugin.most().1, made::MAX_FILE),
            Sort::Skin => (skin::MAX_TOTAL, skin::MAX_FILES, skin::MAX_FILE),
        }
    }
}

/// What Pyr knows of a project besides what's in it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct About {
    pub made: i64,
    /// What was sent in for the Library, the last one last.
    pub sent: Vec<Sent>,
    /// What was said about it in the Studio, to an AI and by it.
    pub talk: Vec<Line>,
    /// What of that no AI has heard yet: the project may be left, and Pyr closed, before there's one.
    pub unheard: Vec<String>,
    /// What files that were put in are called here, by their names on the PC, where that isn't the same.
    pub names: BTreeMap<String, String>,
    /// The way back from what an AI was still at, if the project was left then.
    pub way: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Sent {
    pub number: i64,
    pub version: String,
    pub at: i64,
}

/// A line of what was said, or what was done, in the Studio's own chat with an AI.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Line {
    pub at: i64,
    pub who: Who,
    pub text: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Who {
    Me,
    Ai,
    /// Something the AI did ("Changed index.html").
    Did,
}

/// What looking a project over found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Looked {
    pub name: String,
    pub version: String,
    pub summary: String,
    pub problems: Vec<String>,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub id: String,
    pub sort: Sort,
    pub dir: PathBuf,
    /// As its manifest has them (its folder's name, if that can't be read just now).
    pub name: String,
    pub version: String,
    pub summary: String,
    /// When a file of it last changed (ms since 1970).
    pub changed: i64,
}

/// Where the projects are.
pub fn dir(config: &Path) -> PathBuf {
    config.join("studio")
}

fn ms(t: std::io::Result<std::time::SystemTime>) -> i64 {
    t.ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64)
}

/// Every project, the one changed last first.
pub fn list(config: &Path) -> Vec<Project> {
    let Ok(rd) = std::fs::read_dir(dir(config)) else { return Vec::new() };
    let mut v: Vec<Project> = rd.flatten().filter_map(|e| open(config, e.file_name().to_str()?).ok()).collect();
    v.sort_by(|a, b| b.changed.cmp(&a.changed).then_with(|| a.id.cmp(&b.id)));
    v
}

/// Where it's written which plugins are on in this very Pyr as they're being made. (No project's called that.)
const HERE: &str = "_on.json";

/// The plugins that are on in this very Pyr as they're being made, by their projects.
pub fn on_here(config: &Path) -> Vec<String> {
    let v: Vec<String> = std::fs::read(dir(config).join(HERE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    v.into_iter().filter(|id| valid_id(id)).take(50).collect()
}

pub fn keep_on_here(config: &Path, ids: &[String]) -> Result<()> {
    let at = dir(config).join(HERE);
    let r = if ids.is_empty() {
        if at.exists() { std::fs::remove_file(&at) } else { Ok(()) }
    } else {
        let tmp = at.with_extension("new");
        std::fs::write(&tmp, serde_json::to_vec(ids)?).and_then(|()| std::fs::rename(&tmp, &at))
    };
    r.with_context(|| format!("couldn't write {}", at.display()))
}

/// Whether this is a project's name on the disk (`Project::id`).
fn valid_id(id: &str) -> bool {
    (1..=60).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') && !id.starts_with('-') && !id.ends_with('-')
}

pub fn open(config: &Path, id: &str) -> Result<Project> {
    if !valid_id(id) {
        bail!("There's no project called that.");
    }
    let at = dir(config).join(id);
    if !std::fs::symlink_metadata(&at).is_ok_and(|m| m.is_dir()) {
        bail!("That project isn't there any more.");
    }
    let sort = Sort::ALL.into_iter().find(|s| at.join(s.manifest()).is_file()).ok_or_else(|| anyhow!("There's nothing in {id} that says what it is."))?;
    let mut p = Project { id: id.to_string(), sort, dir: at, name: id.to_string(), version: String::new(), summary: String::new(), changed: 0 };
    p.again();
    Ok(p)
}

/// Starts one: a folder with the least that works in it, in a style to keep or to change. Its id is its name, in small letters.
pub fn start(config: &Path, sort: Sort, name: &str, author: &str) -> Result<Project> {
    let (name, author) = (name.trim(), author.trim());
    if name.is_empty() || name.chars().count() > 40 || name.chars().any(char::is_control) {
        bail!("Give it a name (40 letters at most).");
    }
    let slug: String = crate::skins::slug(name).chars().take(40).collect::<String>().trim_matches('-').to_string();
    // (A name with no letter of ours in it is a name all the same.)
    let slug = if slug.is_empty() { sort.name().to_lowercase() } else { slug };
    let all = dir(config);
    std::fs::create_dir_all(&all).with_context(|| format!("couldn't make {}", all.display()))?;
    let id = (1..1000)
        .map(|n| if n == 1 { slug.clone() } else { format!("{slug}-{n}") })
        .find(|id| !all.join(id).exists() && !all.join(format!("{id}.json")).exists())
        .ok_or_else(|| anyhow!("There are too many called that."))?;
    let at = all.join(&id);
    std::fs::create_dir(&at).with_context(|| format!("couldn't make {}", at.display()))?;
    let p = Project { id, sort, dir: at, name: name.to_string(), version: "1.0".into(), summary: String::new(), changed: pyr_proto::now_ms() };
    let put = || -> Result<()> {
        for (path, text) in starter(sort, name, author) {
            p.write(path, text.as_bytes())?;
        }
        p.keep_about(&About { made: pyr_proto::now_ms(), ..Default::default() })
    };
    if let Err(e) = put() {
        let _ = std::fs::remove_dir_all(&p.dir);
        return Err(e);
    }
    open(config, &p.id)
}

/// The files one starts with.
fn starter(sort: Sort, name: &str, author: &str) -> Vec<(&'static str, String)> {
    let its = |kind: &str, uses: &[&str]| {
        let m = made::Manifest { name: name.into(), version: "1.0".into(), author: author.into(), kind: kind.into(), uses: uses.iter().map(|u| u.to_string()).collect(), ..Default::default() };
        serde_json::to_string_pretty(&m).expect("it's words") + "\n"
    };
    match sort {
        Sort::App => vec![(What::App.manifest(), its("tool", &["saves"])), ("index.html", include_str!("../../../apps/starters/app/index.html").to_string())],
        Sort::Plugin => vec![(What::Plugin.manifest(), its("", &["commands"])), ("main.js", include_str!("../../../apps/starters/plugin/main.js").to_string())],
        Sort::Skin => vec![(skin::MANIFEST, skin::starter(name, author))],
    }
}

impl Project {
    /// Its name, its version and when it changed, read again.
    pub fn again(&mut self) {
        if let Ok(b) = std::fs::read(self.dir.join(self.sort.manifest())) {
            let v: serde_json::Value = serde_json::from_slice(&b).unwrap_or_default();
            let word = |k: &str| v.get(k).and_then(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
            // (While it can't be read, with a comma missing say, it goes by the names it had.)
            if v.is_object() {
                self.name = word("name").unwrap_or_else(|| self.id.clone());
                self.version = word("version").unwrap_or_default();
                self.summary = word("summary").unwrap_or_default();
            }
        }
        self.changed = self.walk().map_or(0, |f| f.iter().map(|f| f.2).max().unwrap_or(0));
    }

    /// Its files: path (with `/`), bytes, when it changed. Hidden ones aren't its own, and links aren't followed.
    fn walk(&self) -> Result<Vec<(String, u64, i64)>> {
        let mut out = Vec::new();
        let mut stack = vec![(self.dir.clone(), String::new(), 0)];
        while let Some((at, under, deep)) = stack.pop() {
            for e in std::fs::read_dir(&at).with_context(|| format!("couldn't read {}", at.display()))?.flatten() {
                let Some(name) = e.file_name().to_str().map(str::to_string) else { continue };
                let Ok(meta) = std::fs::symlink_metadata(e.path()) else { continue };
                if name.starts_with('.') || meta.file_type().is_symlink() {
                    continue;
                }
                let path = format!("{under}{name}");
                if meta.is_dir() {
                    if deep < 2 {
                        stack.push((e.path(), format!("{path}/"), deep + 1));
                    }
                } else {
                    out.push((path, meta.len(), ms(meta.modified())));
                }
            }
            if out.len() > 2_000 {
                bail!("There are far too many files in it.");
            }
        }
        out.sort();
        Ok(out)
    }

    /// Its files by name, and how big each is: what says what it is first, then what it starts with, then the rest.
    pub fn files(&self) -> Result<Vec<(String, u64)>> {
        let first = [self.sort.manifest(), "index.html", "main.js"];
        let mut v: Vec<(String, u64)> = self.walk()?.into_iter().map(|(p, n, _)| (p, n)).collect();
        v.sort_by_key(|(p, _)| (first.iter().position(|f| f == p).unwrap_or(first.len()), p.contains('/'), p.to_lowercase()));
        Ok(v)
    }

    /// Where a file of it is on the disk: never outside its folder, however it's named.
    fn at(&self, path: &str) -> Result<PathBuf> {
        if !valid_path(path) {
            bail!("{path:?} can't be a file of it: names are letters, digits, dots, dashes and underscores, in folders two deep at most.");
        }
        // (On Windows a name in other letters is the same file, and what says what a project is, and may use, isn't to be
        // written by another name: the door looks at what's written to it.)
        if path != self.sort.manifest() && path.eq_ignore_ascii_case(self.sort.manifest()) {
            bail!("It's {}, in small letters.", self.sort.manifest());
        }
        // (And one of another kind's beside it would make it that: a plugin with an app.json in it was an app when it was opened next, with all that said it may
        // use, and nobody asked. An outside reader, Dec 25.)
        if let Some(other) = Sort::ALL.into_iter().find(|s| *s != self.sort && path.eq_ignore_ascii_case(s.manifest())) {
            bail!("{} is what says something's {} {}, and this is {} {}.", other.manifest(), if other == Sort::App { "an" } else { "a" }, other.name().to_lowercase(), if self.sort == Sort::App { "an" } else { "a" }, self.sort.name().to_lowercase());
        }
        if made::windows_takes(path) {
            bail!("{path}: Windows keeps that name for something else, so give it another.");
        }
        self.under(path)
    }

    /// The same, for a file that's in it already or was: whatever it's called. (People put files in by hand.)
    fn under(&self, path: &str) -> Result<PathBuf> {
        let mut at = self.dir.clone();
        for part in path.split('/') {
            at.push(part);
            if std::fs::symlink_metadata(&at).is_ok_and(|m| m.file_type().is_symlink()) {
                bail!("{path} leads somewhere else, so it's left alone.");
            }
        }
        Ok(at)
    }

    /// A file that's in it, by its name just as the folder has it. ("app.json." and "APP.JSON" are app.json too on Windows, and aren't in the list.)
    fn there(&self, path: &str) -> Result<PathBuf> {
        if !self.walk()?.iter().any(|f| f.0 == path) {
            bail!("There's no {path} in it.");
        }
        self.under(path)
    }

    pub fn read(&self, path: &str) -> Result<Vec<u8>> {
        self.read_at(self.there(path)?, path)
    }

    fn read_at(&self, at: PathBuf, path: &str) -> Result<Vec<u8>> {
        match std::fs::symlink_metadata(&at) {
            Ok(m) if m.is_file() && m.len() as usize <= self.sort.most().0 => std::fs::read(&at).with_context(|| format!("couldn't read {path}")),
            Ok(m) if m.is_file() => bail!("{path} is far too big to be read here."),
            _ => bail!("There's no {path} in it."),
        }
    }

    /// Writes a file of it, whole or not at all. (What's too much for it, or isn't a kind of file it may have, isn't written.)
    pub fn write(&self, path: &str, bytes: &[u8]) -> Result<()> {
        let at = self.at(path)?;
        let (total, count, one) = self.sort.most();
        match self.sort {
            Sort::Skin => {}
            _ if made::sort_of(path).is_none() => bail!("{path} isn't a kind of file it can have: text (html, js, css, json, svg, md, txt), pictures (png, jpg, webp, gif), sounds (mp3, ogg, wav) and fonts (woff2, ttf, otf)."),
            _ => {}
        }
        if bytes.len() > one {
            bail!("{path} would be {} KB: {} KB at most.", bytes.len() / 1000, one / 1000);
        }
        let there = self.walk()?;
        if let Some((p, ..)) = there.iter().find(|(p, ..)| p != path && p.eq_ignore_ascii_case(path)) {
            bail!("There's a {p} in it already, and that's the same name on many PCs.");
        }
        let was = there.iter().find(|(p, ..)| p == path).map_or(0, |f| f.1);
        if there.iter().map(|f| f.1).sum::<u64>() - was + bytes.len() as u64 > total as u64 {
            bail!("With that it'd be more than {} MB.", total / 1_000_000);
        }
        if was == 0 && !there.iter().any(|(p, ..)| p == path) && there.len() >= count {
            bail!("It has {count} files, and that's the most.");
        }
        self.put(at, path, bytes)
    }

    /// Puts a file there, whole or not at all.
    fn put(&self, at: PathBuf, path: &str, bytes: &[u8]) -> Result<()> {
        if let Some(under) = at.parent() {
            std::fs::create_dir_all(under).with_context(|| format!("couldn't make {}", under.display()))?;
        }
        let tmp = at.with_file_name(format!(".{:08x}.new", u32::from_le_bytes(pyr_proto::crypto::random_bytes::<4>())));
        let put = std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, &at));
        if put.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        put.with_context(|| format!("couldn't write {path}"))
    }

    /// Takes a file out of it (never what says what it is), and the folder it was in, if that's empty now.
    pub fn remove(&self, path: &str) -> Result<()> {
        if path == self.sort.manifest() {
            bail!("{path} says what it is: it has to stay.");
        }
        let at = self.there(path)?;
        std::fs::remove_file(&at).with_context(|| format!("couldn't take {path} out"))?;
        let mut under = at.parent();
        while let Some(d) = under.filter(|d| *d != self.dir.as_path()) {
            if std::fs::remove_dir(d).is_err() {
                break;
            }
            under = d.parent();
        }
        Ok(())
    }

    /// Gives a file of it another name.
    pub fn rename(&self, from: &str, to: &str) -> Result<()> {
        if from == self.sort.manifest() || to == self.sort.manifest() {
            bail!("{} says what it is: it keeps its name.", self.sort.manifest());
        }
        let bytes = self.read(from)?;
        if std::fs::symlink_metadata(self.at(to)?).is_ok() && !from.eq_ignore_ascii_case(to) {
            bail!("There's a {to} in it already.");
        }
        // (By way of the disk: the same name in other letters is the same file on Windows.)
        self.remove(from)?;
        if let Err(e) = self.write(to, &bytes) {
            let _ = self.under(from).and_then(|at| self.put(at, from, &bytes));
            return Err(e);
        }
        Ok(())
    }

    /// How much there may be in the folder for it to be read at all: more than a project may have, for what somebody's put in by hand and will take out again.
    fn readable(&self) -> u64 {
        self.sort.most().0 as u64 * 4
    }

    /// Everything in it, whatever it's called and whatever it is.
    pub fn all(&self) -> Result<Vec<(String, Vec<u8>)>> {
        let there = self.walk()?;
        let size = there.iter().map(|f| f.1).sum::<u64>();
        if size > self.readable() {
            bail!("There's {} MB in its folder, and that's far too much: {} MB at most.", size / 1_000_000, self.sort.most().0 / 1_000_000);
        }
        there.into_iter().map(|(p, ..)| Ok((p.clone(), self.read_at(self.under(&p)?, &p)?))).collect()
    }

    /// As much of it as can be read: what it's run with. (One film put in its folder, and the page was blank.)
    pub fn most_of_it(&self) -> Vec<(String, Vec<u8>)> {
        let mut size = 0;
        let there = self.files().unwrap_or_default().into_iter();
        let these = there.filter(|(_, n)| {
            let fits = size + n <= self.readable();
            size += if fits { *n } else { 0 };
            fits
        });
        these.filter_map(|(p, _)| Some((p.clone(), self.read_at(self.under(&p).ok()?, &p).ok()?))).collect()
    }

    /// Looks it over by the rules the Library has.
    pub fn look(&self) -> Looked {
        let files = match self.all() {
            Ok(f) => f,
            Err(e) => return Looked { name: self.name.clone(), problems: vec![format!("{e:#}")], ..Default::default() },
        };
        match self.sort {
            Sort::Skin => {
                let r = crate::skins::check(&files);
                Looked { name: r.manifest.name, version: r.manifest.version, summary: r.manifest.summary, problems: r.problems, notes: r.notes }
            }
            _ => {
                let r = made::check(&files);
                Looked { name: r.manifest.name, version: r.manifest.version, summary: r.manifest.summary, problems: r.problems, notes: r.notes }
            }
        }
    }

    fn about_at(&self) -> PathBuf {
        self.dir.with_extension("json")
    }

    pub fn about(&self) -> About {
        std::fs::read(self.about_at()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn keep_about(&self, a: &About) -> Result<()> {
        let mut a = a.clone();
        if a.talk.len() > TALK {
            a.talk.drain(..a.talk.len() - TALK);
        }
        let (at, tmp) = (self.about_at(), self.dir.with_extension("json.new"));
        std::fs::write(&tmp, serde_json::to_vec_pretty(&a)?).and_then(|()| std::fs::rename(&tmp, &at)).with_context(|| format!("couldn't write {}", at.display()))
    }

    fn backs(&self) -> PathBuf {
        self.dir.with_extension("back")
    }

    /// Where it keeps what it saves while it's on in this very Pyr, and what it's to be woken for: not what it saves as it's tried in the Studio.
    pub fn own(&self) -> (PathBuf, PathBuf) {
        (self.dir.with_extension("own.json"), self.dir.with_extension("own.timers.json"))
    }

    /// A folder beside it, for what a program on this PC made that's to go in it: an AI that can make a picture can't write its bytes out a letter at a time. (Nothing else of
    /// the PC's is read for one.)
    pub fn door_step(&self) -> PathBuf {
        self.dir.with_extension("in")
    }

    /// What's been put there by that name.
    pub fn handed_in(&self, name: &str) -> Result<Vec<u8>> {
        let (step, given) = (self.door_step(), Path::new(name.trim()));
        let file = given.file_name().filter(|_| given.parent().is_none_or(|p| p.as_os_str().is_empty() || p == step)).ok_or_else(|| anyhow!("Save it in {} first, and give its name there.", step.display()))?;
        let at = step.join(file);
        let m = std::fs::symlink_metadata(&at).ok().filter(|m| m.is_file()).ok_or_else(|| anyhow!("There's no {} in {}: save it there first.", file.to_string_lossy(), step.display()))?;
        if m.len() > made::MAX_FILE as u64 {
            bail!("{} is {} MB, and {} MB is the most a file may be.", file.to_string_lossy(), m.len() >> 20, made::MAX_FILE >> 20);
        }
        std::fs::read(&at).with_context(|| format!("couldn't read {}", at.display()))
    }

    /// What it's saved as it's tried here.
    pub fn saves(&self) -> PathBuf {
        self.dir.with_extension("saves.json")
    }

    /// The version of it that's on in this very Pyr, put by as it started there: the files may be anybody's half of the next by the time Pyr's opened again.
    pub fn own_version(&self) -> PathBuf {
        self.dir.with_extension("own.version.json")
    }

    /// All it's saved: as it's tried here; and as it's on in this very Pyr, with what it's to be woken for there. (And what each goes by beside a way back.)
    fn all_saved(&self) -> [(PathBuf, &'static str); 3] {
        let (own, timers) = self.own();
        [(self.saves(), "saves"), (own, "own"), (timers, "timers")]
    }

    /// And what it had saved then, with a way back.
    fn saved_at(&self, at: i64, what: &str) -> PathBuf {
        self.backs().join(format!("{at}.{what}"))
    }

    /// And with what's aside (`aside`).
    fn saved_aside(&self, what: &str) -> PathBuf {
        self.dir.with_extension(format!("aside.{what}"))
    }

    /// Keeps it as it is now, to come back to (before an AI starts on something), with what it's saved. Nothing's kept twice over. Which way back that is.
    pub fn keep(&self) -> Result<i64> {
        let files = self.all()?;
        let saved = |at: i64| {
            for (now, what) in self.all_saved() {
                let to = self.saved_at(at, what);
                // (With nothing saved now there's nothing to come back to: what was there the time before isn't that.)
                if !now.exists() || std::fs::copy(&now, &to).is_err() {
                    let _ = std::fs::remove_file(&to);
                }
            }
        };
        if let Some(t) = self.ways_back().last().filter(|t| self.kept(**t).is_ok_and(|k| k == files)) {
            saved(*t);
            return Ok(*t);
        }
        let backs = self.backs();
        let mut at = pyr_proto::now_ms();
        while backs.join(at.to_string()).exists() {
            at += 1;
        }
        let to = Project { dir: backs.join(at.to_string()), ..self.clone() };
        std::fs::create_dir_all(&to.dir).with_context(|| format!("couldn't make {}", to.dir.display()))?;
        if let Err(e) = to.just(&files) {
            let _ = std::fs::remove_dir_all(&to.dir);
            return Err(e);
        }
        saved(at);
        let all = self.ways_back();
        for old in all.iter().take(all.len().saturating_sub(BACKS)) {
            self.used_up(*old);
        }
        Ok(at)
    }

    fn used_up(&self, at: i64) {
        let _ = std::fs::remove_dir_all(self.backs().join(at.to_string()));
        for (_, what) in self.all_saved() {
            let _ = std::fs::remove_file(self.saved_at(at, what));
        }
    }

    /// When it was kept, the oldest first.
    pub fn ways_back(&self) -> Vec<i64> {
        let Ok(rd) = std::fs::read_dir(self.backs()) else { return Vec::new() };
        let mut v: Vec<i64> = rd.flatten().filter_map(|e| e.file_name().to_str()?.parse().ok()).collect();
        v.sort_unstable();
        v
    }

    fn kept(&self, at: i64) -> Result<Vec<(String, Vec<u8>)>> {
        Project { dir: self.backs().join(at.to_string()), ..self.clone() }.all()
    }

    /// Where it's kept as it was before it was last put back.
    fn aside(&self) -> Project {
        Project { dir: self.dir.with_extension("aside"), ..self.clone() }
    }

    /// Whether it's been put back, and can be as it was before that again.
    pub fn can_go_on(&self) -> bool {
        self.aside().dir.is_dir()
    }

    /// These files put in it, just as they are: they've been in it before.
    fn just(&self, files: &[(String, Vec<u8>)]) -> Result<()> {
        files.iter().try_for_each(|(path, bytes)| self.put(self.under(path)?, path, bytes))
    }

    /// Makes it just these files, and keeps what it was aside (`on`). (What was aside before is there till all of this is: with a file in it that couldn't be
    /// kept, half of it was all there was to go on to.)
    fn becomes(&self, now: &[(String, Vec<u8>)], was: &[(String, Vec<u8>)]) -> Result<()> {
        let (aside, next) = (self.aside(), Project { dir: self.dir.with_extension("aside-new"), ..self.clone() });
        let _ = std::fs::remove_dir_all(&next.dir);
        std::fs::create_dir_all(&next.dir).with_context(|| format!("couldn't make {}", next.dir.display()))?;
        if let Err(e) = next.just(now) {
            let _ = std::fs::remove_dir_all(&next.dir);
            return Err(e);
        }
        let _ = std::fs::remove_dir_all(&aside.dir);
        std::fs::rename(&next.dir, &aside.dir).with_context(|| format!("couldn't make {}", aside.dir.display()))?;
        for (path, _) in now.iter().filter(|(p, _)| !was.iter().any(|(w, _)| w == p) && p != self.sort.manifest()) {
            self.remove(path)?;
        }
        let changed: Vec<(String, Vec<u8>)> = was.iter().filter(|f| !now.contains(f)).cloned().collect();
        self.just(&changed)
    }

    /// What it had saved comes back too (`was`: where that is, of each), and what it has saved now is put aside.
    fn saves_become(&self, was: impl Fn(&str) -> PathBuf) -> Result<()> {
        for (now, what) in self.all_saved() {
            let (was, aside, tmp) = (was(what), self.saved_aside(what), self.dir.with_extension("aside.new"));
            let had = now.exists() && std::fs::copy(&now, &tmp).is_ok();
            if was.exists() {
                std::fs::copy(&was, &now).with_context(|| format!("couldn't write {}", now.display()))?;
            } else if now.exists() {
                std::fs::remove_file(&now).with_context(|| format!("couldn't write {}", now.display()))?;
            }
            let _ = std::fs::remove_file(&aside);
            if had {
                std::fs::rename(&tmp, &aside)?;
            }
        }
        Ok(())
    }

    /// Puts it as it was before it was last put back. (What it is now's kept in its place: from one to the other and back, as often as anybody likes.)
    /// `hold`: what it had saved comes back with it, so what's running of it is to save nothing more. (Not asked where it doesn't.)
    pub fn on(&self, hold: impl FnOnce()) -> Result<bool> {
        if !self.can_go_on() {
            return Ok(false);
        }
        let (now, was) = (self.all()?, self.aside().all()?);
        let with = self.dir.with_extension("aside.with").exists();
        if with {
            hold();
        }
        self.becomes(&now, &was)?;
        if with {
            self.saves_become(|what| self.saved_aside(what))?;
        }
        Ok(true)
    }

    /// Puts it back as it was kept last, and that way back is used up: the one before is next. False when there's none. (What was there by then can be had again: `on`.)
    /// `saves`: told which way back it is, says whether what was saved then comes back with it. (A new version may have begun by saving nothing over it all; and what's been
    /// saved since a way back from days ago isn't that one's to undo.)
    pub fn back(&self, saves: impl FnOnce(i64) -> bool) -> Result<bool> {
        let now = self.all()?;
        while let Some(at) = self.ways_back().last().copied() {
            let was = self.kept(at)?;
            if was == now {
                self.used_up(at);
                continue;
            }
            let saves = saves(at);
            self.becomes(&now, &was)?;
            // (Whether what's aside has its saves with it.)
            let with = self.dir.with_extension("aside.with");
            if saves {
                self.saves_become(|what| self.saved_at(at, what))?;
                let _ = std::fs::write(&with, b"");
            } else {
                let _ = std::fs::remove_file(&with);
            }
            self.used_up(at);
            return Ok(true);
        }
        Ok(false)
    }

    /// Takes it off the PC, everything that was kept of it too.
    pub fn delete(self) -> Result<()> {
        std::fs::remove_dir_all(&self.dir).with_context(|| format!("couldn't take {} away", self.dir.display()))?;
        for more in ["back", "aside", "aside-new", "send", "in"] {
            let _ = std::fs::remove_dir_all(self.dir.with_extension(more));
        }
        let (saves, timers) = self.own();
        for more in [self.saves(), self.dir.with_extension("aside.with"), self.saves().with_extension("try"), self.saves().with_extension("unreadable"), saves, timers, self.own_version(), self.about_at()] {
            let _ = std::fs::remove_file(more);
        }
        for what in ["saves", "own", "timers"] {
            let _ = std::fs::remove_file(self.saved_aside(what));
        }
        Ok(())
    }

    /// It as it's sent in for the Library: a new version of what was sent before, if it was. (`me`: my name in Pyr, for one that doesn't say who made it. It was sent
    /// under that always: whoever goes by a name somebody else has sent something in under was refused, and told to use another, which they had.)
    pub fn submission(&self, me: &str, contact: &str) -> Result<PluginSubmission> {
        let looked = self.look();
        if !looked.problems.is_empty() {
            bail!("It isn't ready yet: {}", looked.problems.join(" "));
        }
        let files = self.all()?;
        let update_of = self.about().sent.last().map_or(0, |s| s.number);
        let kind = match self.sort {
            Sort::App => What::App.sent_as(),
            Sort::Plugin => What::Plugin.sent_as(),
            Sort::Skin => return crate::skins::submission(&files, &crate::skins::check(&files), contact, update_of),
        };
        let its = files.iter().find(|(p, _)| p == self.sort.manifest()).and_then(|(_, b)| serde_json::from_slice::<made::Manifest>(b).ok()).map(|m| m.author.trim().to_string());
        let author = its.filter(|a| !a.is_empty()).unwrap_or_else(|| me.trim().to_string());
        Ok(PluginSubmission {
            name: looked.name,
            kind: kind.into(),
            version: looked.version,
            summary: looked.summary,
            author,
            contact: contact.trim().to_string(),
            app_version: env!("CARGO_PKG_VERSION").into(),
            files: files.iter().map(|(p, b)| SourceFile { path: p.clone(), data: pyr_proto::b64::encode(b) }).collect(),
            update_of,
            ..Default::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(what: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pyr-studio-{what}-{}-{}", std::process::id(), pyr_proto::now_ms()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A project packed to be handed over comes out as it was; one that's been tampered with, or isn't one, doesn't come out.
    #[test]
    fn a_project_is_packed_and_unpacked() {
        let c = config("pack");
        let p = start(&c, Sort::App, "Trivia Night", "Blue").unwrap();
        p.write("art/a.png", b"\x89PNG as it is").unwrap();
        let mut all = p.all().unwrap();
        let packed = pack(&all).unwrap();
        all.sort();
        assert_eq!(unpack(&packed).unwrap(), all);
        let says = |b: &[u8], what: &str| assert!(unpack(b).unwrap_err().to_string().contains(what), "{what}");
        says(b"nothing like it", "isn't something made");
        says(&pack(&[("../up.js".into(), Vec::new())]).unwrap(), "odd place");
        says(&pack(&[("a.exe/../b".into(), Vec::new())]).unwrap(), "odd place");
        // (One that unpacks to far more than it is.)
        says(&pack(&[("big.js".into(), vec![b' '; made::MAX_FILE + 1])]).unwrap(), "too big");
        let lots: Vec<(String, Vec<u8>)> = (0..6).map(|i| (format!("{i}.js"), vec![b' '; 4_000_000])).collect();
        says(&pack(&lots).unwrap(), "too big");
        let many: Vec<(String, Vec<u8>)> = (0..201).map(|i| (format!("{i}.js"), Vec::new())).collect();
        says(&pack(&many).unwrap(), "too many");
        let _ = std::fs::remove_dir_all(c);
    }

    /// What somebody's put in its folder by hand is there: it's seen, said to be wrong, kept, put back and taken out like the rest, whatever it's called and whatever
    /// it is. (A picture with a space in its name stopped the project, and only the folder was any help.)
    #[test]
    fn whats_put_in_by_hand_can_be_taken_out_again() {
        let c = config("by-hand");
        let p = start(&c, Sort::App, "Trivia Night", "Blue").unwrap();
        let mut odd = vec!["My cover (2).png", "index.html~", "cover.psd", "desktop.ini", "art/Größe.jpg", "Read me.txt"];
        std::fs::create_dir_all(p.dir.join("art")).unwrap();
        for name in &odd {
            std::fs::write(p.dir.join(name), name.as_bytes()).unwrap();
        }
        let whole = p.all().unwrap();
        assert_eq!(whole.len(), odd.len() + 2);
        assert_eq!(p.most_of_it().len(), whole.len());
        assert!(!p.look().problems.is_empty() && p.write("My cover (3).png", b"x").is_err() && p.write("b.psd", b"x").is_err(), "it's wrong all the same");
        p.keep().unwrap();
        let first = odd.pop().unwrap();
        p.remove(first).unwrap();
        p.rename("My cover (2).png", "cover.png").unwrap();
        assert!(p.read("cover.png").is_ok() && p.read("My cover (2).png").is_err());
        // Undo has it all back as it was, and "Put it back" as it was then, again and again.
        let now = p.all().unwrap();
        for _ in 0..2 {
            p.keep().unwrap();
            p.write("index.html", b"<p>else</p>").unwrap();
            assert!(p.back(|_| false).unwrap() && p.all().unwrap() == now);
            assert!(p.on(|| ()).unwrap() && p.read("index.html").unwrap() == b"<p>else</p>");
            assert!(p.on(|| ()).unwrap() && p.all().unwrap() == now);
        }
        // A film that was put in: the rest of it runs, and it can be taken out though there's no keeping it.
        std::fs::File::create(p.dir.join("a film.mkv")).unwrap().set_len(3_000_000_000).unwrap();
        assert!(p.all().unwrap_err().to_string().contains("far too much") && p.keep().is_err());
        assert_eq!(p.most_of_it().len(), now.len());
        p.remove("a film.mkv").unwrap();
        for name in ["index.html~", "cover.psd", "desktop.ini", "art/Größe.jpg", "cover.png"] {
            p.remove(name).unwrap();
        }
        assert!(p.look().problems.is_empty(), "{:?}", p.look().problems);
        for no in ["app.json", "APP.JSON", "app.json.", "../trivia-night.json", ".hidden", "art", ""] {
            assert!(p.remove(no).is_err() && (no == "app.json" || p.read(no).is_err()), "{no:?}");
        }
        let _ = std::fs::remove_dir_all(c);
    }

    /// It's sent in under the name it says it's by, and under mine in Pyr when it says none.
    #[test]
    fn its_sent_under_the_name_its_by() {
        let c = config("by");
        let p = start(&c, Sort::App, "Trivia Night", "Theo of the Hill").unwrap();
        assert_eq!(p.submission("Theo", "").unwrap().author, "Theo of the Hill");
        let m = String::from_utf8(p.read("app.json").unwrap()).unwrap().replace("Theo of the Hill", " ");
        p.write("app.json", m.as_bytes()).unwrap();
        assert_eq!(p.submission(" Theo ", "").unwrap().author, "Theo");
        let _ = std::fs::remove_dir_all(c);
    }

    /// Each of the three starts as something that's whole: it passes every check the Library has.
    #[test]
    fn each_starts_whole() {
        let c = config("start");
        for sort in Sort::ALL {
            let p = start(&c, sort, "Trivia Night", "Blue").unwrap();
            let l = p.look();
            assert!(l.problems.is_empty(), "{sort:?}: {:?}", l.problems);
            assert_eq!((l.name.as_str(), p.name.as_str(), p.version.as_str(), p.sort), ("Trivia Night", "Trivia Night", "1.0", sort));
            assert!(p.files().unwrap()[0].0 == sort.manifest() && p.about().made > 0);
        }
        let ids: std::collections::BTreeSet<String> = list(&c).into_iter().map(|p| p.id).collect();
        assert_eq!(ids.into_iter().collect::<Vec<_>>(), ["trivia-night", "trivia-night-2", "trivia-night-3"]);
        assert_eq!(start(&c, Sort::App, "北京", "").unwrap().id, "app");
        assert!(start(&c, Sort::App, "  ", "").is_err());
        let _ = std::fs::remove_dir_all(c);
    }

    /// What a thing is, is said when it's begun: no file written into it makes a plugin or a skin an app, with what an app may use, whatever it's called (Windows has
    /// "App.JSON" for the same file). An AI talked into it by something it read could have, and it'd have run the next time it was opened.
    #[test]
    fn nothing_written_into_one_makes_it_another() {
        let c = config("another");
        let bad = br#"{"name":"Mine","version":"1","uses":["chat","internet"],"sites":["*"]}"#;
        for (sort, others) in [(Sort::Plugin, ["app.json", "skin.json"]), (Sort::Skin, ["app.json", "plugin.json"]), (Sort::App, ["plugin.json", "skin.json"])] {
            let p = start(&c, sort, "Mine", "").unwrap();
            for other in others {
                for name in [other.to_string(), other.to_uppercase(), other.replace("json", "Json")] {
                    assert!(p.write(&name, bad).is_err(), "{sort:?}: {name} was written");
                    p.write("notes.json", b"{}").unwrap();
                    assert!(p.rename("notes.json", &name).is_err(), "{sort:?}: {name} by another name");
                }
            }
            assert_eq!(open(&c, &p.id).unwrap().sort, sort);
            // (In a folder of its own it's only a file.)
            assert!(sort == Sort::Skin || p.write("data/app.json", b"{}").is_ok());
        }
        let _ = std::fs::remove_dir_all(c);
    }

    /// Whatever a file's called, it's in the project's folder, and nothing else can be read or written.
    #[test]
    fn no_name_leads_out_of_it() {
        let c = config("names");
        let p = start(&c, Sort::App, "Mine", "").unwrap();
        std::fs::write(c.join("secret.txt"), "mine alone").unwrap();
        for bad in ["../secret.txt", "..\\secret.txt", "/etc/passwd", "C:\\secret.txt", "C:secret.txt", "a/../../../secret.txt", ".hidden", "a/.b/c.js", "", "a//b.js", "./index.html", "index.html/", "con:aux", "a/b/c/d.js", "nul\0.txt", "nul.js", "art/COM1.png", "app.json.", "App.json", "APP.JSON", "index.html.", "art./a.png"] {
            assert!(p.read(bad).is_err(), "{bad:?} was read");
            assert!(p.write(bad, b"x").is_err(), "{bad:?} was written");
            assert!(p.remove(bad).is_err() && p.rename("index.html", bad).is_err(), "{bad:?}");
        }
        for id in ["..", ".", "", "a/b", "A", "-a"] {
            assert!(open(&c, id).is_err(), "{id:?}");
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&c, p.dir.join("out")).unwrap();
            std::os::unix::fs::symlink(c.join("secret.txt"), p.dir.join("link.txt")).unwrap();
            assert!(p.read("out/secret.txt").is_err() && p.read("link.txt").is_err() && p.write("out/new.txt", b"x").is_err() && p.write("link.txt", b"x").is_err());
            assert!(!p.files().unwrap().iter().any(|(f, _)| f.contains("link") || f.contains("out")));
            assert!(!c.join("new.txt").exists());
        }
        assert_eq!(std::fs::read(c.join("secret.txt")).unwrap(), b"mine alone");
        let _ = std::fs::remove_dir_all(c);
    }

    #[test]
    fn files_come_and_go() {
        let c = config("files");
        let mut p = start(&c, Sort::App, "Mine", "").unwrap();
        p.write("art/logo.svg", b"<svg/>").unwrap();
        p.write("game.js", b"let a = 1").unwrap();
        assert!(p.write("run.exe", b"MZ").unwrap_err().to_string().contains("isn't a kind of file"));
        assert!(p.write("big.js", &vec![b' '; made::MAX_FILE + 1]).is_err());
        assert_eq!(p.files().unwrap().iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["app.json", "index.html", "game.js", "art/logo.svg"]);
        p.rename("game.js", "Game.js").unwrap();
        assert_eq!(p.read("Game.js").unwrap(), b"let a = 1");
        assert!(p.rename("Game.js", "index.html").is_err() && p.rename("app.json", "b.json").is_err() && p.remove("app.json").is_err());
        assert!(p.write("INDEX.html", b"x").unwrap_err().to_string().contains("index.html in it already"));
        p.remove("art/logo.svg").unwrap();
        assert!(!p.dir.join("art").exists(), "an empty folder stayed");
        // Its name while its manifest can't be read is the one it had; and it's found again by what's in it.
        p.write("app.json", b"{ \"name\": \"Other\", ").unwrap();
        p.again();
        assert_eq!(p.name, "Mine");
        assert!(p.look().problems.iter().any(|x| x.contains("app.json can't be read")));
        p.write("app.json", br#"{ "name": "Other", "version": "2" }"#).unwrap();
        assert_eq!(open(&c, "mine").map(|p| (p.name, p.version)).unwrap(), ("Other".to_string(), "2".to_string()));
        // Deleted, it's all gone: what it had saved as it was tried, what's been packed of it for friends, and its ways back.
        p.keep().unwrap();
        std::fs::write(p.dir.with_extension("saves.json"), b"{\"best\":4}").unwrap();
        std::fs::write(p.own().0, b"{}").unwrap();
        std::fs::write(p.own().1, b"[]").unwrap();
        std::fs::create_dir_all(p.dir.with_extension("send")).unwrap();
        std::fs::write(p.dir.with_extension("send").join("Mine 2.pyrapp"), b"x").unwrap();
        p.delete().unwrap();
        let left: Vec<String> = std::fs::read_dir(dir(&c)).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert!(list(&c).is_empty() && left.is_empty(), "{left:?}");
        let _ = std::fs::remove_dir_all(c);
    }

    /// Which of them are on in this very Pyr is kept, and what isn't a project's name isn't taken for one. With none on, there's nothing there.
    #[test]
    fn whats_on_here_is_kept() {
        let c = config("on-here");
        std::fs::create_dir_all(dir(&c)).unwrap();
        assert!(on_here(&c).is_empty());
        keep_on_here(&c, &["countdown".into(), "../../x".into()]).unwrap();
        assert_eq!(on_here(&c), ["countdown"]);
        assert!(list(&c).is_empty(), "it's no project");
        keep_on_here(&c, &[]).unwrap();
        keep_on_here(&c, &[]).unwrap();
        assert_eq!(std::fs::read_dir(dir(&c)).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(c);
    }

    #[test]
    fn what_comes_to_be_tried_is_called_by_its_name() {
        assert_eq!(sent("Dart Counter.pyrapp"), "sent you Dart Counter to try");
        assert_eq!(sent("Dart Counter.PyrApp"), "sent you Dart Counter to try");
        for other in ["notes.txt", ".pyrapp", "pyrapp", "", "a.pyrapp.exe", "фото.png", "é.pyrap"] {
            assert_eq!(sent(other), format!("sent a file: {other}"));
        }
    }

    /// What it had saved goes back with it, if that's asked for: a new version that begins with nothing had written over it. And on again, as it was after all.
    #[test]
    fn what_it_had_saved_goes_back_with_it() {
        let c = config("back-saves");
        let p = start(&c, Sort::Plugin, "Mine", "").unwrap();
        // (As it's tried, and as it's on in this very Pyr, with what it's to be woken for there.)
        let all = [p.saves(), p.own().0, p.own().1];
        let saves = |t: &str| all.iter().for_each(|f| std::fs::write(f, t).unwrap());
        let has = || {
            let v: Vec<Option<String>> = all.iter().map(|f| std::fs::read_to_string(f).ok()).collect();
            assert!(v.iter().all(|t| *t == v[0]), "{v:?}");
            v[0].clone()
        };
        saves("{\"best\":4}");
        let first = p.keep().unwrap();
        saves("{\"best\":9}");
        assert_eq!(p.keep().unwrap(), first, "the same files");
        p.write("main.js", b"// two").unwrap();
        saves("{\"best\":0}");
        let mut asked = None;
        assert!(p.back(|at| asked.replace(at).is_none()).unwrap());
        assert_eq!((has().as_deref(), asked), (Some("{\"best\":9}"), Some(first)), "as it was when the last was kept, though its files were what they'd been");
        let held = std::cell::Cell::new(0);
        let on = |p: &Project| p.on(|| held.set(held.get() + 1)).unwrap();
        assert!(on(&p));
        assert_eq!((has().as_deref(), p.read("main.js").unwrap()), (Some("{\"best\":0}"), b"// two".to_vec()));
        assert!(on(&p));
        assert_eq!((has().as_deref(), held.get()), (Some("{\"best\":9}"), 2));
        // Its files alone: what's been saved since stays, both ways.
        p.keep().unwrap();
        p.write("main.js", b"// three").unwrap();
        saves("{\"best\":12}");
        assert!(p.back(|_| false).unwrap() && on(&p));
        assert_eq!((has().as_deref(), held.get()), (Some("{\"best\":12}"), 2), "nobody's to hold on to anything");
        // Nothing had been saved by then.
        let nothing = || all.iter().for_each(|f| std::fs::remove_file(f).unwrap());
        nothing();
        p.write("main.js", b"// four").unwrap();
        p.keep().unwrap();
        p.write("main.js", b"// five").unwrap();
        saves("{}");
        assert!(p.back(|_| true).unwrap() && has().is_none());
        // Nor by now, where there had been when the same was kept before.
        saves("{\"best\":1}");
        let again = p.keep().unwrap();
        nothing();
        assert_eq!(p.keep().unwrap(), again);
        p.write("main.js", b"// six").unwrap();
        saves("{}");
        assert!(p.back(|_| true).unwrap() && has().is_none());
        // One that equals what's there is passed over, and it's the one before that's asked about.
        p.write("main.js", b"// seven").unwrap();
        let seven = p.keep().unwrap();
        p.write("main.js", b"// eight").unwrap();
        p.keep().unwrap();
        assert!(p.back(|at| at != seven).unwrap());
        assert_eq!(p.read("main.js").unwrap(), b"// seven");
        // And all of it's gone with it.
        saves("{}");
        std::fs::write(p.own_version(), b"{}").unwrap();
        p.keep().unwrap();
        p.delete().unwrap();
        assert_eq!(std::fs::read_dir(dir(&c)).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(c);
    }

    /// Before an AI starts on something it's kept as it is, and it goes back to that, one step at a time.
    #[test]
    fn theres_a_way_back() {
        let c = config("back");
        let p = start(&c, Sort::App, "Mine", "").unwrap();
        assert!(!p.back(|_| false).unwrap(), "nothing's changed yet");
        let first = p.all().unwrap();
        p.keep().unwrap();
        p.keep().unwrap();
        assert_eq!(p.ways_back().len(), 1, "the same thing was kept twice");
        p.write("index.html", b"<p>two").unwrap();
        p.write("more.js", b"2").unwrap();
        p.keep().unwrap();
        p.write("index.html", b"<p>three").unwrap();
        p.remove("more.js").unwrap();
        assert!(p.back(|_| false).unwrap());
        assert_eq!((p.read("index.html").unwrap(), p.read("more.js").unwrap()), (b"<p>two".to_vec(), b"2".to_vec()));
        assert!(p.back(|_| false).unwrap());
        assert_eq!(p.all().unwrap(), first);
        assert!(!p.back(|_| false).unwrap());
        for n in 0..BACKS + 5 {
            p.write("index.html", format!("{n}").as_bytes()).unwrap();
            p.keep().unwrap();
        }
        assert_eq!(p.ways_back().len(), BACKS);
        let _ = std::fs::remove_dir_all(c);
    }

    #[test]
    fn its_sent_as_a_new_version_of_itself() {
        let c = config("send");
        let p = start(&c, Sort::Plugin, "Polls", "").unwrap();
        let s = p.submission(" Blue ", "").unwrap();
        assert_eq!((s.kind.as_str(), s.name.as_str(), s.author.as_str(), s.update_of, s.files.len()), ("plugin", "Polls", "Blue", 0, 2));
        let mut a = p.about();
        a.sent.push(Sent { number: 41, version: "1.0".into(), at: 1 });
        p.keep_about(&a).unwrap();
        assert_eq!(p.submission("Blue", "").unwrap().update_of, 41);
        p.write("main.js", &[0xff, 0xfe]).unwrap();
        assert!(p.submission("Blue", "").unwrap_err().to_string().contains("isn't ready"));
        let _ = std::fs::remove_dir_all(c);
    }
}
