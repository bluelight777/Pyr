//! Installing plugins from the library: every file downloaded, checked against the SHA-256 the
//! signed list gives, and put into the plugin's own folder (all of it, or none); programs
//! started from there, after checking their files again.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use pyr_proto::library::{Entry, Kind, Permission};
use pyr_proto::release::sha256_hex;
use serde::{Deserialize, Serialize};

const INSTALLED_FILE: &str = "installed.json";

/// This system's name as the library knows it.
pub fn os() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "other"
    }
}

/// Where plugins live. Programs can be big, so on Windows they go in the local (not roaming)
/// app data, beside Pyr's settings rather than in them; `PYR_HOME` and test profiles keep
/// them with their own settings.
pub fn plugins_dir(config_dir: &Path) -> PathBuf {
    if pyr_proto::env_set("HOME") || config_dir != pyr_engine::config::config_dir(None) {
        return config_dir.join("plugins");
    }
    directories::ProjectDirs::from("", "", pyr_proto::APP_NAME)
        .map(|d| d.data_local_dir().join("plugins"))
        .unwrap_or_else(|| config_dir.join("plugins"))
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct InstalledFile {
    pub path: String,
    pub sha256: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct InstalledPlugin {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub version: String,
    /// A program's file to start; an add-on's module.
    pub run: String,
    pub files: Vec<InstalledFile>,
    #[serde(default)]
    pub permissions: Vec<Permission>,
    pub installed_at: i64,
    /// An add-on that's switched on (its commands work).
    #[serde(default = "yes")]
    pub enabled: bool,
    /// (Linux) A Windows program, opened through Wine (see `wine`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub wine: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn yes() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Installed {
    pub plugins: Vec<InstalledPlugin>,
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

    pub fn get(&self, id: &str) -> Option<&InstalledPlugin> {
        self.plugins.iter().find(|p| p.id == id)
    }

    pub fn put(&mut self, p: InstalledPlugin) {
        self.plugins.retain(|q| q.id != p.id);
        self.plugins.push(p);
        self.plugins.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    }
}

/// An add-on's own data (what it keeps between calls).
pub fn data_path(dir: &Path, id: &str) -> PathBuf {
    dir.join("data").join(format!("{id}.json"))
}

pub(crate) fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// How many of a program's files are fetched at once.
const AT_ONCE: usize = 4;

/// What fetches a plugin's files: one for all of them, so its connections are kept and used
/// again. (Dec 1, Gonz: "Something is causing the update for HearthBound to be slower than most
/// other updates." A new one for every file meant a new connection and TLS handshake for each:
/// Hearthbound's 734 files spent minutes on handshakes alone.)
pub(crate) fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(None).timeout_connect(Some(Duration::from_secs(15))).build().into()
}

/// What's said of a file that isn't what the list says it is. Anything else that keeps a file from coming is the connection's
/// doing, and no bug of Pyr's to be told of.
pub(crate) const MISMATCH: &str = "a file doesn't match the library's list (damaged or tampered with), so nothing was installed";

/// How long after a download broke off it's asked for again, and how many times (0.16.29: it gave up the first time, and an
/// app of a hundred files was as good as its one worst moment). The first time at once: mostly it's a line kept from the file
/// before that the other end had closed by then, and from a server that closes each after its file, every file took a second.
#[cfg(not(test))]
const AGAIN: [Duration; 4] = [Duration::from_millis(30), Duration::from_secs(1), Duration::from_secs(3), Duration::from_secs(8)];
#[cfg(test)]
const AGAIN: [Duration; 4] = [Duration::from_millis(1), Duration::from_millis(5), Duration::from_millis(10), Duration::from_millis(20)];

/// Downloads one file, checking its size and SHA-256: again by itself if the connection broke off (`AGAIN`), and once more if
/// what came wasn't it. `progress`: the bytes as they come, each counted once however often it's asked for (it's told of the
/// others too, as none: something's still coming).
pub(crate) fn download(agent: &ureq::Agent, url: &str, size: u64, sha256: &str, mut progress: impl FnMut(u64)) -> Result<Vec<u8>, String> {
    let (mut told, mut n) = (0, 0);
    loop {
        let tried = download_once(agent, url, size, sha256, |came| {
            progress(came.saturating_sub(told));
            told = told.max(came);
        });
        let (why, tries) = match tried {
            Ok(bytes) => return Ok(bytes),
            Err(e) => e,
        };
        if n >= tries {
            return Err(why);
        }
        tracing::info!("{url}: {why}; asking for it again");
        std::thread::sleep(AGAIN[n]);
        n += 1;
    }
}

/// One go at a file (allowing 50 kB/s, and a minute; and a minute till there's an answer at all: a line that takes the question and says nothing
/// more was waited on for ever); `progress`: how much of it has come. What went wrong, and how many more goes that's worth.
fn download_once(agent: &ureq::Agent, url: &str, size: u64, sha256: &str, mut progress: impl FnMut(u64)) -> Result<Vec<u8>, (String, usize)> {
    let mut resp = agent
        .get(url)
        .config()
        .timeout_recv_response(Some(Duration::from_secs(60)))
        .timeout_recv_body(Some(Duration::from_secs(60 + size / 50_000)))
        .build()
        .call()
        .map_err(|e| {
            // (Not there, or not for us: it won't be in a moment either.)
            let no = matches!(e, ureq::Error::StatusCode(c) if (400..500).contains(&c) && c != 408 && c != 429);
            (format!("couldn't download it: {e}"), if no { 0 } else { AGAIN.len() })
        })?;
    let mismatch = || (MISMATCH.to_string(), 1);
    // (ureq's own limit, a little over, so a bigger file is seen as the wrong file rather than
    // as a download that broke off.)
    let mut reader = resp.body_mut().with_config().limit(size + 65_536).reader();
    let mut bytes = Vec::with_capacity(size as usize);
    let mut buf = vec![0u8; 128 * 1024];
    loop {
        let n = reader.read(&mut buf).map_err(|e| (format!("the download broke off: {e}"), AGAIN.len()))?;
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&buf[..n]);
        if bytes.len() as u64 > size {
            return Err(mismatch());
        }
        progress(bytes.len() as u64);
    }
    // (Cut short with no word of it, as some proxies do: broken off, not another file.)
    if (bytes.len() as u64) < size {
        return Err((format!("the download broke off: {} of {size} bytes came", bytes.len()), AGAIN.len()));
    }
    if sha256_hex(&bytes) != sha256 {
        return Err(mismatch());
    }
    Ok(bytes)
}

/// The installed copy of a file the list names, if it's that file to the byte (its size and its
/// SHA-256 the list's): an update keeps it instead of downloading it again.
fn kept(home: &Path, f: &pyr_proto::library::File) -> Option<Vec<u8>> {
    let path = home.join(&f.path);
    if std::fs::metadata(&path).ok()?.len() != f.size {
        return None;
    }
    let bytes = std::fs::read(&path).ok()?;
    (sha256_hex(&bytes) == f.sha256).then_some(bytes)
}

/// Moves what's in the folder `old` and never came from the Library (`came`: what did, the last time) to where it was in `home`, the new version's. What's
/// there already stays as it is.
fn bring_over(old: &Path, home: &Path, at: &str, came: &std::collections::HashSet<String>) {
    for e in std::fs::read_dir(old.join(at)).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let path = if at.is_empty() { name } else { format!("{at}/{name}") };
        let folder = e.file_type().is_ok_and(|t| t.is_dir());
        if folder && (home.join(&path).is_dir() || came.iter().any(|c| c.starts_with(&format!("{path}/")))) {
            // (Some of what's in it came with it.)
            bring_over(old, home, &path, came);
        } else if !came.contains(&path) && !home.join(&path).exists() {
            let to = home.join(&path);
            let moved = to.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::rename(e.path(), &to));
            if let Err(e) = moved {
                tracing::warn!("couldn't keep {}: {e}", to.display());
            }
        }
    }
}

/// Saves a file into the folder being made (a program's own file able to run).
fn save(staging: &Path, entry: &Entry, path: &str, bytes: &[u8]) -> Result<(), String> {
    let at = staging.join(path);
    if let Some(parent) = at.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(&at, bytes).map_err(|e| format!("couldn't save {path}: {e}"))?;
    #[cfg(unix)]
    if entry.kind == Kind::Program && path == entry.run {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755));
    }
    #[cfg(not(unix))]
    let _ = entry;
    Ok(())
}

/// Downloads `files` into `staging`, a few at once over one agent's connections, each checked as
/// it comes; `progress(bytes)` as they come, on this thread. The first that fails stops the rest.
fn fetch_all(index_url: &str, entry: &Entry, staging: &Path, files: &[&pyr_proto::library::File], mut progress: impl FnMut(u64)) -> Result<(), String> {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
    if files.is_empty() {
        return Ok(());
    }
    let agent = agent();
    let queue = Mutex::new(files.iter().rev().copied().collect::<Vec<_>>());
    let came = AtomicU64::new(0);
    let finished = AtomicUsize::new(0);
    let failed: Mutex<Option<String>> = Mutex::new(None);
    let workers = AT_ONCE.min(files.len());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    if failed.lock().map(|f| f.is_some()).unwrap_or(true) {
                        break;
                    }
                    let Some(f) = queue.lock().ok().and_then(|mut q| q.pop()) else { break };
                    let url = super::library::file_url(index_url, &f.url);
                    let done = download(&agent, &url, f.size, &f.sha256, |n| {
                        came.fetch_add(n, Ordering::Relaxed);
                    })
                    .and_then(|bytes| save(staging, entry, &f.path, &bytes));
                    if let Err(e) = done {
                        if let Ok(mut first) = failed.lock() {
                            first.get_or_insert(e);
                        }
                        break;
                    }
                }
                finished.fetch_add(1, Ordering::Release);
            });
        }
        let mut told = 0;
        loop {
            let all_done = finished.load(Ordering::Acquire) == workers;
            let now = came.load(Ordering::Relaxed);
            if now != told {
                progress(now - told);
                told = now;
            }
            if all_done {
                break;
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    });
    match failed.into_inner().ok().flatten() {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

/// Installs (or updates) `entry` into `dir/<id>`: every file for this system kept from the
/// installed version if it's unchanged, downloaded otherwise (a few at once, over the same
/// connections), each checked, then the whole folder swapped in. `progress(done, total)` in bytes.
pub fn install(dir: &Path, index_url: &str, entry: &Entry, mut progress: impl FnMut(u64, u64)) -> Result<InstalledPlugin, String> {
    entry.check()?;
    let mut files = entry.files_for(os());
    // (Linux) A Windows program with no Linux files: its Windows ones, opened through Wine.
    let wine = files.is_empty() && through_wine(entry);
    if wine {
        if super::wine::find().is_none() {
            return Err(format!("{} is made for Windows: on Linux it plays through Wine, which isn't installed here. Install it ({}), then install {} again.", entry.name, super::wine::how_to_install(), entry.name));
        }
        files = entry.files_for("windows");
    }
    if files.is_empty() {
        return Err(format!("{} isn't available for this system yet.", entry.name));
    }
    let total: u64 = files.iter().map(|f| f.size).sum();
    let mut done = 0u64;
    let staging = dir.join(format!("{}.new", entry.id));
    let _ = std::fs::remove_dir_all(&staging);
    let home = dir.join(&entry.id);
    let mut fill = || -> Result<(), String> {
        std::fs::create_dir_all(&staging).map_err(|e| format!("couldn't make its folder: {e}"))?;
        // What hasn't changed since the installed version is kept (it's the same to the byte);
        // only the rest is downloaded.
        let mut fetch = Vec::new();
        for f in &files {
            match kept(&home, f) {
                Some(bytes) => {
                    save(&staging, entry, &f.path, &bytes)?;
                    done += f.size;
                }
                None => fetch.push(*f),
            }
        }
        progress(done, total);
        fetch_all(index_url, entry, &staging, &fetch, |n| {
            done += n;
            progress(done, total);
        })
    };
    if let Err(e) = fill() {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e);
    }
    // Swap it in: the old version aside, the new one in, the old one gone.
    let old = dir.join(format!("{}.old", entry.id));
    let _ = std::fs::remove_dir_all(&old);
    if home.exists() {
        if let Err(e) = std::fs::rename(&home, &old) {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(format!("couldn't replace the installed version (is {} still open? Close it and try again): {e}", entry.name));
        }
    }
    if let Err(e) = std::fs::rename(&staging, &home) {
        let _ = std::fs::rename(&old, &home);
        let _ = std::fs::remove_dir_all(&staging);
        return Err(format!("couldn't install it: {e}"));
    }
    // (0.16.29: what it's kept there itself, a saved game or its settings, stays with it. An update took it all, and now a damaged program's files are
    // got again without anybody asking.)
    if let Some(was) = Installed::load(dir).get(&entry.id) {
        bring_over(&old, &home, "", &was.files.iter().map(|f| f.path.clone()).collect());
    }
    let _ = std::fs::remove_dir_all(&old);
    // (Wine's own C: drive for Pyr's programs, set up now the first time: it takes a while.)
    if wine && let Some(w) = super::wine::find() {
        super::wine::prepare(&w, dir);
    }
    let run = match entry.kind {
        Kind::Program => entry.run.clone(),
        Kind::Addon => entry.wasm.as_ref().map(|w| w.path.clone()).unwrap_or_default(),
    };
    Ok(InstalledPlugin {
        id: entry.id.clone(),
        name: entry.name.clone(),
        kind: entry.kind,
        version: entry.version.clone(),
        run,
        files: files.iter().map(|f| InstalledFile { path: f.path.clone(), sha256: f.sha256.clone() }).collect(),
        permissions: entry.permissions.clone(),
        installed_at: now(),
        enabled: true,
        wine,
    })
}

/// Puts `files` in `dir/<id>`, all of them or none: written beside it, then the whole folder swapped in for the one there.
pub(crate) fn put_in_place(dir: &Path, id: &str, files: &[(String, Vec<u8>)]) -> Result<(), String> {
    let (home, staging, old) = (dir.join(id), dir.join(format!("{id}.new")), dir.join(format!("{id}.old")));
    let _ = std::fs::remove_dir_all(&staging);
    let fill = || -> Result<(), String> {
        for (path, bytes) in files {
            let to = staging.join(path);
            if let Some(parent) = to.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(&to, bytes).map_err(|e| format!("couldn't save {path}: {e}"))?;
        }
        Ok(())
    };
    if let Err(e) = fill() {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e);
    }
    let _ = std::fs::remove_dir_all(&old);
    if home.exists() {
        if let Err(e) = std::fs::rename(&home, &old) {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(format!("couldn't replace the installed version: {e}"));
        }
    }
    if let Err(e) = std::fs::rename(&staging, &home) {
        let _ = std::fs::rename(&old, &home);
        let _ = std::fs::remove_dir_all(&staging);
        return Err(format!("couldn't install it: {e}"));
    }
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}

/// Whether `entry` installs here as a Windows program opened through Wine: on Linux, a program
/// with Windows files and none for Linux.
pub fn through_wine(entry: &Entry) -> bool {
    cfg!(target_os = "linux") && entry.kind == Kind::Program && entry.linux.is_empty() && !entry.windows.is_empty()
}

/// What's wrong with an installed app's files, the first that is.
#[derive(Debug)]
pub enum Wrong {
    /// A file's gone, or can't be read.
    Unreadable(String, std::io::Error),
    /// A file isn't the one that was installed.
    Changed,
    /// A file's said to be outside the app's folder.
    Odd,
}

impl Wrong {
    pub fn words(&self, p: &InstalledPlugin) -> String {
        match self {
            Wrong::Unreadable(file, e) => unreadable(p, file, e),
            Wrong::Changed => format!("{}'s files changed since it was installed, so it wasn't opened: reinstall it", p.name),
            Wrong::Odd => format!("{} has a file in an odd place", p.name),
        }
    }
}

/// What's wrong with an installed app's files, if anything is: they're to be the ones that were checked as it was installed.
pub fn wrong(dir: &Path, p: &InstalledPlugin) -> Option<Wrong> {
    let one = |f: &InstalledFile| {
        if !pyr_proto::library::valid_path(&f.path) {
            return Some(Wrong::Odd);
        }
        match std::fs::read(dir.join(&p.id).join(&f.path)) {
            Err(e) => Some(Wrong::Unreadable(f.path.clone(), e)),
            Ok(bytes) => (sha256_hex(&bytes) != f.sha256).then_some(Wrong::Changed),
        }
    };
    // (Four at a time, where there are many: Hearthbound's half a gigabyte is looked at every time it's opened, and that took most of a second, 0.17.1. The first there is in the list
    // is what's said, whichever was found first.)
    let next = std::sync::atomic::AtomicUsize::new(0);
    let found = std::sync::Mutex::new(None::<(usize, Wrong)>);
    std::thread::scope(|s| {
        for _ in 0..p.files.len().min(4) {
            s.spawn(|| {
                loop {
                    let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(f) = p.files.get(n) else { return };
                    if found.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|(at, _)| *at < n) {
                        return;
                    }
                    if let Some(w) = one(f) {
                        let mut found = found.lock().unwrap_or_else(|e| e.into_inner());
                        if found.as_ref().is_none_or(|(at, _)| n < *at) {
                            *found = Some((n, w));
                        }
                    }
                }
            });
        }
    });
    found.into_inner().unwrap_or_else(|e| e.into_inner()).map(|f| f.1)
}

/// The plugin's files are still the ones that were checked when it was installed.
pub fn verify(dir: &Path, p: &InstalledPlugin) -> Result<(), String> {
    wrong(dir, p).map_or(Ok(()), |w| Err(w.words(p)))
}

/// Why a plugin's file can't be read, said so it can be put right. On Windows that's nearly
/// always antivirus: Windows Security (or another) took the file away, or is blocking it.
fn unreadable(p: &InstalledPlugin, file: &str, e: &std::io::Error) -> String {
    let gone = e.kind() == std::io::ErrorKind::NotFound;
    if cfg!(windows) {
        let what = if gone { "is gone" } else { "can't be opened" };
        format!(
            "{name}'s {file} {what}. Antivirus may have removed or blocked it: in Windows Security, open Virus & threat protection → Protection history, find {file}, and choose Allow or Restore. Then reinstall {name} if it's still missing.",
            name = p.name
        )
    } else if gone {
        format!("{} is missing a file ({file}): reinstall it", p.name)
    } else {
        format!("{}'s {file} can't be read ({e}): reinstall it", p.name)
    }
}

/// What a program is told as it starts (0.13.15): my Pyr name (`PYR_NAME`), and a room to
/// join at once (`PYR_JOIN`, from an invite's Join).
#[derive(Clone, Debug, Default)]
pub struct Launch {
    pub name: String,
    pub join: Option<String>,
}

/// Starts a program (after checking its files). On Windows it's told it opens inside Pyr
/// (`PYR_EMBED`), so it can start hidden for Pyr to show once it's in place. It's told my Pyr
/// name and that Pyr listens (`PYR_BRIDGE`): Pyr writes to its input and reads what it asks on
/// its output (see `programs`).
pub fn spawn(dir: &Path, p: &InstalledPlugin, launch: &Launch) -> Result<std::process::Child, String> {
    if p.kind != Kind::Program {
        return Err("only programs are opened this way".into());
    }
    verify(dir, p)?;
    let home = dir.join(&p.id);
    let mut cmd = if p.wine {
        let Some(w) = super::wine::find() else {
            return Err(format!("{} plays through Wine, which isn't installed here any more. Install it ({}) and open {} again.", p.name, super::wine::how_to_install(), p.name));
        };
        super::wine::command(&w, dir, &home.join(&p.run))
    } else {
        std::process::Command::new(home.join(&p.run))
    };
    cmd.current_dir(&home);
    if cfg!(windows) {
        cmd.env("PYR_EMBED", "1");
    }
    cmd.env("PYR_NAME", &launch.name);
    if let Some(room) = &launch.join {
        cmd.env("PYR_JOIN", room);
    }
    cmd.env("PYR_BRIDGE", "1");
    cmd.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    cmd.spawn().map_err(|e| match e.raw_os_error() {
        // ERROR_VIRUS_INFECTED, ERROR_VIRUS_DELETED: antivirus said no.
        Some(225) | Some(226) => unreadable(p, &p.run, &e),
        _ => format!("couldn't open {}: {e}", p.name),
    })
}

/// Starts a program on its own (its files checked first).
#[cfg(test)]
pub fn launch(dir: &Path, p: &InstalledPlugin) -> Result<(), String> {
    spawn(dir, p, &Launch::default()).map(|_| ())
}

/// Removes a plugin's files and data.
pub fn uninstall(dir: &Path, id: &str) -> Result<(), String> {
    if !pyr_proto::library::valid_id(id) {
        return Err("not an app".into());
    }
    let home = dir.join(id);
    if home.exists() {
        std::fs::remove_dir_all(&home).map_err(|e| format!("couldn't remove it (is it still open? Close it and try again): {e}"))?;
    }
    let _ = std::fs::remove_file(data_path(dir, id));
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use pyr_proto::library::File;

    /// Serves `files` (path → bytes) over HTTP on localhost, for as many requests as come.
    pub(crate) fn serve(files: Vec<(String, Vec<u8>)>) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut s) = stream else { continue };
                let mut req = [0u8; 2048];
                let n = std::io::Read::read(&mut s, &mut req).unwrap_or(0);
                let line = String::from_utf8_lossy(&req[..n]).lines().next().unwrap_or("").to_string();
                let path = line.split(' ').nth(1).unwrap_or("/").to_string();
                let body = files.iter().find(|(p, _)| *p == path).map(|(_, b)| b.clone());
                let reply = match body {
                    Some(b) => [format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", b.len()).into_bytes(), b].concat(),
                    None => b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
                };
                let _ = std::io::Write::write_all(&mut s, &reply);
            }
        });
        format!("http://127.0.0.1:{port}/library/index.json")
    }

    /// As `serve`, and every path asked for, in a list.
    pub(crate) fn serve_counting(files: Vec<(String, Vec<u8>)>) -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen = asked.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut s) = stream else { continue };
                let mut req = [0u8; 2048];
                let n = std::io::Read::read(&mut s, &mut req).unwrap_or(0);
                let line = String::from_utf8_lossy(&req[..n]).lines().next().unwrap_or("").to_string();
                let path = line.split(' ').nth(1).unwrap_or("/").to_string();
                seen.lock().unwrap().push(path.clone());
                let body = files.iter().find(|(p, _)| *p == path).map(|(_, b)| b.clone());
                let reply = match body {
                    Some(b) => [format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", b.len()).into_bytes(), b].concat(),
                    None => b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
                };
                let _ = std::io::Write::write_all(&mut s, &reply);
            }
        });
        (format!("http://127.0.0.1:{port}/library/index.json"), asked)
    }

    /// (Dec 1) An update downloads only what changed: the files the installed version has, the
    /// same to the byte, are kept; many files come a few at once, every one checked.
    #[test]
    fn updates_fetch_only_what_changed() {
        let dir = super::super::library::temp_dir("update");
        let exe1 = b"the program, first".to_vec();
        let exe2 = b"the program, second".to_vec();
        let art: Vec<(String, Vec<u8>)> = (0..12).map(|k| (format!("assets/pack{k}.pak"), format!("pictures {k} ").repeat(50 + k).into_bytes())).collect();
        let mut served = vec![("/library/files/tool/v1/tool.exe".to_string(), exe1.clone()), ("/library/files/tool/v2/tool.exe".to_string(), exe2.clone())];
        for (p, b) in &art {
            served.push((format!("/library/files/tool/v1/{p}"), b.clone()));
            served.push((format!("/library/files/tool/v2/{p}"), b.clone()));
        }
        let (url, asked) = serve_counting(served);
        let version = |v: &str, exe: &[u8]| {
            let mut fs = vec![File { path: "tool.exe".into(), url: format!("files/tool/{v}/tool.exe"), sha256: sha256_hex(exe), size: exe.len() as u64 }];
            for (p, b) in &art {
                fs.push(File { path: p.clone(), url: format!("files/tool/{v}/{p}"), sha256: sha256_hex(b), size: b.len() as u64 });
            }
            program(fs)
        };
        let total: u64 = exe1.len() as u64 + art.iter().map(|(_, b)| b.len() as u64).sum::<u64>();
        let mut last = (0, 0);
        let p = install(&dir, &url, &version("v1", &exe1), |d, t| last = (d, t)).unwrap();
        assert_eq!(last, (total, total));
        assert_eq!(asked.lock().unwrap().len(), 13, "every file of the first install");
        assert!(verify(&dir, &p).is_ok());
        asked.lock().unwrap().clear();
        let p = install(&dir, &url, &version("v2", &exe2), |_, _| {}).unwrap();
        assert_eq!(*asked.lock().unwrap(), vec!["/library/files/tool/v2/tool.exe".to_string()], "only the program changed");
        assert_eq!(std::fs::read(dir.join("tool/tool.exe")).unwrap(), exe2);
        assert_eq!(std::fs::read(dir.join("tool/assets/pack7.pak")).unwrap(), art[7].1);
        assert!(verify(&dir, &p).is_ok());
        // A kept file that was damaged since is downloaded again.
        std::fs::write(dir.join("tool/assets/pack3.pak"), b"damaged").unwrap();
        asked.lock().unwrap().clear();
        install(&dir, &url, &version("v2", &exe2), |_, _| {}).unwrap();
        assert_eq!(*asked.lock().unwrap(), vec!["/library/files/tool/v2/assets/pack3.pak".to_string()]);
        assert_eq!(std::fs::read(dir.join("tool/assets/pack3.pak")).unwrap(), art[3].1);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// (0.16.29) A download that breaks off is asked for again by itself, only the file it was, and the app's put in all the same:
    /// what's come is counted once. One that never comes whole says so, after a few goes; and one that isn't there isn't asked
    /// for over and over.
    #[test]
    fn a_download_that_breaks_off_is_asked_for_again() {
        let dir = super::super::library::temp_dir("breaks-off");
        let (exe, art) = (b"the program".repeat(900), b"pictures ".repeat(5_000));
        // (The first three times the pictures are asked for, half of them come and the connection's gone; `gone.dll` never comes whole.)
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}/library/index.json", listener.local_addr().unwrap().port());
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let (seen, e2, a2) = (asked.clone(), exe.clone(), art.clone());
        std::thread::spawn(move || {
            for s in listener.incoming() {
                let Ok(mut s) = s else { continue };
                let mut req = [0u8; 2048];
                let n = std::io::Read::read(&mut s, &mut req).unwrap_or(0);
                let path = String::from_utf8_lossy(&req[..n]).split(' ').nth(1).unwrap_or("/").rsplit('/').next().unwrap().to_string();
                let times = { let mut v = seen.lock().unwrap(); v.push(path.clone()); v.iter().filter(|p| **p == path).count() };
                let (body, whole) = match path.as_str() {
                    "tool.exe" => (&e2[..], true),
                    "art.pak" => (&a2[..], times > 3),
                    "gone.dll" => (&a2[..], false),
                    _ => {
                        let _ = std::io::Write::write_all(&mut s, b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                        continue;
                    }
                };
                let _ = std::io::Write::write_all(&mut s, format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes());
                let _ = std::io::Write::write_all(&mut s, if whole { body } else { &body[..body.len() / 2] });
            }
        });
        let total = (exe.len() + art.len()) as u64;
        let mut told = Vec::new();
        let p = install(&dir, &url, &program(vec![file("tool.exe", &exe), file("art.pak", &art)]), |d, t| told.push((d, t))).unwrap();
        assert!(verify(&dir, &p).is_ok());
        assert_eq!(told.last(), Some(&(total, total)));
        assert!(told.windows(2).all(|w| w[0].0 <= w[1].0) && told.iter().all(|t| t.0 <= total), "counted twice: {told:?}");
        let times = |f: &str| asked.lock().unwrap().iter().filter(|p| *p == f).count();
        assert_eq!((times("tool.exe"), times("art.pak")), (1, 4));
        // (It never comes whole: said so, and what was installed is as it was.)
        let e = install(&dir, &url, &program(vec![file("tool.exe", &exe), file("gone.dll", &art)]), |_, _| {}).unwrap_err();
        assert!(e.contains("broke off") && !e.contains(MISMATCH), "{e}");
        assert_eq!(times("gone.dll"), 5);
        assert!(verify(&dir, &p).is_ok());
        let e = install(&dir, &url, &program(vec![file("tool.exe", &exe), file("nowhere.dll", &art)]), |_, _| {}).unwrap_err();
        assert!(e.contains("404"), "{e}");
        assert_eq!(times("nowhere.dll"), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    fn file(path: &str, bytes: &[u8]) -> File {
        File { path: path.into(), url: format!("files/tool/{path}"), sha256: sha256_hex(bytes), size: bytes.len() as u64 }
    }

    fn program(files: Vec<File>) -> Entry {
        Entry {
            id: "tool".into(),
            name: "Tool".into(),
            kind: Kind::Program,
            version: "1.0".into(),
            summary: "A tool".into(),
            description: String::new(),
            author: String::new(),
            license: String::new(),
            source: String::new(),
            icon: None,
            permissions: vec![],
            windows: files.clone(),
            linux: files,
            wasm: None,
            run: "tool.exe".into(),
            review: String::new(),
            updated: 0,
            endorsement: String::new(),
        }
    }

    /// (Linux, 0.16.4) A program made for Windows only installs its Windows files and opens
    /// through Wine, with Pyr's own prefix (set up as it installs) and nothing asking to install
    /// Wine's .NET or browser, told what any program is told and not that it opens inside Pyr;
    /// with no Wine, it says how to get it. Against a stand-in for Wine that says what it was
    /// asked.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_windows_program_installs_and_opens_through_wine() {
        use std::os::unix::fs::PermissionsExt;
        let dir = super::super::library::temp_dir("wine");
        let exe = b"MZ a program for Windows".to_vec();
        let url = serve(vec![("/library/files/tool/tool.exe".into(), exe.clone())]);
        let mut entry = program(vec![file("tool.exe", &exe)]);
        entry.linux.clear();
        assert!(through_wine(&entry) && !through_wine(&program(vec![file("tool.exe", &exe)])));
        let fake = dir.join("fake-wine");
        std::fs::write(
            &fake,
            "#!/bin/sh\necho \"$*|$WINEPREFIX|$WINEDLLOVERRIDES|$WINEDEBUG|$PYR_NAME|$PYR_BRIDGE|${PYR_EMBED:-not embedded}\" >> \"$(dirname \"$0\")/wine-said.txt\"\n[ \"$1\" = wineboot ] && mkdir -p \"$WINEPREFIX\" && touch \"$WINEPREFIX/system.reg\"\nexit 0\n",
        )
        .unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        // (No other test asks for Wine.)
        unsafe { std::env::set_var("PYR_WINE", dir.join("no-wine-here")) };
        let no = install(&dir, &url, &entry, |_, _| {}).unwrap_err();
        assert!(no.contains("plays through Wine, which isn't installed here") && no.contains("then install Tool again"), "{no}");
        unsafe { std::env::set_var("PYR_WINE", &fake) };
        let p = install(&dir, &url, &entry, |_, _| {}).unwrap();
        assert!(p.wine && p.run == "tool.exe");
        assert_eq!(std::fs::read(dir.join("tool/tool.exe")).unwrap(), exe);
        assert!(dir.join("wine/system.reg").exists());
        let mut child = spawn(&dir, &p, &Launch { name: "Blue".into(), join: None }).unwrap();
        child.wait().unwrap();
        let said = std::fs::read_to_string(dir.join("wine-said.txt")).unwrap();
        let pfx = dir.join("wine");
        let lines: Vec<&str> = said.lines().collect();
        assert_eq!(lines, [format!("wineboot --init|{}|mscoree=;mshtml=|-all|||not embedded", pfx.display()), format!("{}|{}|mscoree=;mshtml=|-all|Blue|1|not embedded", dir.join("tool/tool.exe").display(), pfx.display())]);
        // Wine gone since: it says so as it's opened.
        unsafe { std::env::set_var("PYR_WINE", dir.join("no-wine-here")) };
        assert!(spawn(&dir, &p, &Launch::default()).unwrap_err().contains("isn't installed here any more"));
        unsafe { std::env::remove_var("PYR_WINE") };
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn installs_checked_files_and_refuses_changed_ones() {
        let dir = super::super::library::temp_dir("install");
        let (exe, dll) = (b"the program".to_vec(), b"a library".to_vec());
        let url = serve(vec![
            ("/library/files/tool/tool.exe".into(), exe.clone()),
            ("/library/files/tool/lib/helper.dll".into(), dll.clone()),
            ("/library/files/tool/evil.exe".into(), b"something else".to_vec()),
        ]);
        let entry = program(vec![file("tool.exe", &exe), file("lib/helper.dll", &dll)]);
        let mut last = (0, 0);
        let p = install(&dir, &url, &entry, |d, t| last = (d, t)).unwrap();
        assert_eq!(last, (20, 20));
        assert_eq!(std::fs::read(dir.join("tool/lib/helper.dll")).unwrap(), dll);
        assert!(verify(&dir, &p).is_ok());
        // A file swapped afterwards is noticed before anything runs.
        std::fs::write(dir.join("tool/tool.exe"), b"tampered").unwrap();
        assert!(launch(&dir, &p).unwrap_err().contains("changed since it was installed"));
        // A download that isn't what the list says installs nothing (and leaves the old one).
        let mut bad = program(vec![file("tool.exe", &exe)]);
        bad.windows[0].url = "files/tool/evil.exe".into();
        bad.linux = bad.windows.clone();
        assert!(install(&dir, &url, &bad, |_, _| {}).unwrap_err().contains("doesn't match"));
        assert!(!dir.join("tool.new").exists());
        assert!(dir.join("tool/lib/helper.dll").exists(), "the installed version stays");
        // An update replaces the whole folder (the old version's extra file goes).
        let p = install(&dir, &url, &program(vec![file("tool.exe", &exe)]), |_, _| {}).unwrap();
        assert!(!dir.join("tool/lib").exists());
        assert!(verify(&dir, &p).is_ok());
        uninstall(&dir, "tool").unwrap();
        assert!(!dir.join("tool").exists());
        assert!(uninstall(&dir, "../x").is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// (0.16.29) What an app keeps in its own folder stays when it's updated or got again; what came with the version before and not with this one goes.
    #[test]
    fn what_an_app_keeps_stays_with_it() {
        let dir = super::super::library::temp_dir("install-keeps");
        let (exe, dll) = (b"the program".to_vec(), b"a library".to_vec());
        let url = serve(vec![("/library/files/tool/tool.exe".into(), exe.clone()), ("/library/files/tool/lib/helper.dll".into(), dll.clone())]);
        let both = program(vec![file("tool.exe", &exe), file("lib/helper.dll", &dll)]);
        let put = |e: &Entry| {
            let p = install(&dir, &url, e, |_, _| {}).unwrap();
            let mut l = Installed::load(&dir);
            l.put(p);
            l.save(&dir).unwrap();
        };
        put(&both);
        let own = [("save.dat", "level 9"), ("lib/cache/a.bin", "made here"), ("data/deep/b.txt", "and this"), ("lib/mine.txt", "beside theirs")];
        let write = |path: &str, what: &str| {
            let at = dir.join("tool").join(path);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, what).unwrap();
        };
        own.iter().for_each(|(p, w)| write(p, w));
        let all_there = |when: &str| {
            for (p, w) in own {
                assert_eq!(std::fs::read_to_string(dir.join("tool").join(p)).ok().as_deref(), Some(w), "{p}, {when}");
            }
        };
        // Its program's gone and its library's been changed: got again.
        std::fs::remove_file(dir.join("tool/tool.exe")).unwrap();
        write("lib/helper.dll", "tampered");
        put(&both);
        all_there("got again");
        assert_eq!(std::fs::read(dir.join("tool/lib/helper.dll")).unwrap(), dll);
        assert_eq!(std::fs::read(dir.join("tool/tool.exe")).unwrap(), exe);
        // A version without the library: that goes, though it had been changed.
        write("lib/helper.dll", "tampered");
        put(&program(vec![file("tool.exe", &exe)]));
        all_there("updated");
        assert!(!dir.join("tool/lib/helper.dll").exists() && !dir.join("tool.old").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn installed_list_round_trips() {
        let dir = super::super::library::temp_dir("list");
        let mut l = Installed::default();
        l.put(InstalledPlugin {
            id: "dice".into(),
            name: "Dice".into(),
            kind: Kind::Addon,
            version: "1.0.0".into(),
            run: "dice.wasm".into(),
            files: vec![],
            permissions: vec![Permission::Commands],
            installed_at: 1,
            enabled: true,
            wine: false,
        });
        l.save(&dir).unwrap();
        assert_eq!(Installed::load(&dir).get("dice").unwrap().permissions, vec![Permission::Commands]);
        // (A program opened through Wine says so; one that isn't, as before, says nothing.)
        assert!(!std::fs::read_to_string(dir.join(INSTALLED_FILE)).unwrap().contains("wine"));
        let mut l = Installed::load(&dir);
        l.put(InstalledPlugin { id: "tc".into(), name: "TC".into(), kind: Kind::Program, version: "1".into(), run: "tc.exe".into(), files: vec![], permissions: vec![], installed_at: 1, enabled: true, wine: true });
        l.save(&dir).unwrap();
        assert!(Installed::load(&dir).get("tc").unwrap().wine && !Installed::load(&dir).get("dice").unwrap().wine);
        let _ = std::fs::remove_dir_all(dir);
    }
}
