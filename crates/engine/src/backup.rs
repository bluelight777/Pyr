//! Backups of servers you own, kept on this PC: everything the server stores (messages,
//! channels, members, roles, emoji, pictures and files, and the server's own identity), so a
//! server can be put back exactly as it was on another VPS, or after one lapses.
//!
//! Each server gets a folder (by default in Documents, which Windows often also copies to
//! OneDrive):
//!
//!   <name> (<key>)/
//!     server.json           which server, where it was, when it was last backed up
//!     identity/             server-cert.der, and server-key.der.sealed: the server's private
//!                           key, sealed to the owner who makes the backup (only their Pyr
//!                           can put it back: see `pyr_proto::crypto::backup_key`)
//!     files/<id>            every stored file, fetched once (ids are never reused)
//!     database/latest.db    the newest copy of the database
//!     database/<time>.db    older copies: every hour for two days, then daily for three
//!                           months, then monthly, kept for good
//!
//! To restore, set up a server with "Restore from a backup" (or by hand, as a server with a new
//! identity: copy latest.db to `pyr.db` and files/ into the server's data folder before it
//! first starts).
//!
//! Everything in it is written readable only by you (on Linux; on Windows it's as private as
//! the folder it's in).
//!
//! (0.16.28) It's made beside whatever else is going on, a call above all: every hour, and it can be a hundred megabytes.
//! Nothing here waits for the disk on the threads everything from the network comes in on (`on_disk`), what comes goes
//! straight there without being held in memory, and in a call it comes no faster than leaves room for voices (`IN_CALL`).
//!
//! (0.18.1) A drive with no room left (Blue, Dec 30: "Couldn't back up ... There is not enough space on the disk. (os error 112)",
//! in a red box that stayed after the next backup had worked): what's due to go goes first, whether there's room is looked at
//! before anything's asked for (`has_room`), what's wrong is said in words, and that goes by itself once a backup has worked
//! (`say`, `run`). The newest copy is made first, and the one that's kept by its time from it (`by_its_time`): no backup fails
//! for want of room for a second one. Where there's no room even for the newest, copies that are due to go by this PC's own clock
//! make way for it (`make_room`). The last whole one is never touched before the next is on the disk, as ever: and that it's
//! there is what the disk itself says (`flush`), not only that it took it. What there is of a server's backups is read from their
//! folder (`look`) as it's shown and before one's made, and never on the window's thread; while the last one is less than an hour
//! old the drive is left asleep, and a folder that's away for a moment says nothing of it.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use pyr_proto::control::{
    BACKUP_CERT, BACKUP_DATABASE, BACKUP_FEATURE, BACKUP_FILE_PREFIX, BACKUP_KEY, BACKUP_MANIFEST, BackupManifest, FILE_PREAMBLE,
    FileReply, FileRequest, Role,
};
use pyr_proto::framing;
use serde::{Deserialize, Serialize};

use crate::Shared;

/// How often a server you own is backed up while you're connected to it.
pub const EVERY: Duration = Duration::from_secs(60 * 60);
/// What's written to the disk at a time, and how much a second comes from the server while you're in a call: less than a
/// screen share does.
const PART: usize = 256 * 1024;
const IN_CALL: f64 = 1_500_000.0;
/// What's still to be free on the drive once a backup's on it: the PC needs some itself.
const SPARE: u64 = 200 << 20;
/// How often it's said that backups go wrong, while they do (ms).
const SAY_AGAIN: i64 = 24 * 60 * 60 * 1000;

/// A backup's `server.json`.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct BackupInfo {
    pub key: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    /// When the newest complete backup finished (ms since 1970).
    pub last_backup: i64,
    pub files: usize,
    pub bytes: u64,
    pub server_version: String,
    /// (0.18.1) How much of the drive the whole folder takes, older copies and all.
    pub takes: u64,
    /// (0.18.1) There was no way to keep this one by its time as well (no room, on a drive where one file can't have two names), nor
    /// is any other: there are no copies of earlier hours.
    pub alone: bool,
}

/// What there is of a server's backups, as their folder says (`look`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
    pub folder: PathBuf,
    /// When the last whole one was made (ms since 1970), if it's there.
    pub last: Option<i64>,
    /// When the first one was begun, as far as the folder knows.
    pub begun: Option<i64>,
    pub takes: u64,
    pub alone: bool,
    /// The folder they're kept in isn't there now, and it has been ([`is_away`]): the drive it's on is away, say. That says nothing of what's in it.
    pub away: bool,
}

/// One's being made already: that one says how it goes.
#[derive(Clone, Copy, Debug)]
pub struct Already;

impl std::fmt::Display for Already {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("A backup of this server is already running.")
    }
}

impl std::error::Error for Already {}

/// Another program has the newest copy open, and the next can't take its place meanwhile (Windows).
#[derive(Clone, Debug)]
pub struct InUse(pub PathBuf);

impl std::fmt::Display for InUse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "another program has the last copy open ({})", self.0.display())
    }
}

impl std::error::Error for InUse {}

/// The folder backups go to isn't there and can't be made: the drive it's on is away, say.
#[derive(Clone, Debug)]
pub struct Away(pub PathBuf);

impl std::fmt::Display for Away {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the folder backups go to isn't there right now ({})", self.0.display())
    }
}

impl std::error::Error for Away {}

/// There's no room for a backup on the drive they're on.
#[derive(Clone, Debug, PartialEq)]
pub struct NoRoom {
    /// What has to be free for one, and what is.
    pub needs: u64,
    pub left: u64,
    pub at: PathBuf,
}

impl std::fmt::Display for NoRoom {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // (Rounded up to tens of megabytes: how much more a database will be by then isn't known to the last one.)
        let needs = self.needs.div_ceil(10 << 20) * (10 << 20);
        write!(f, "a backup needs about {} free on {}, and there's {}", size(needs), drive(&self.at), size(self.left))
    }
}

impl std::error::Error for NoRoom {}

/// A size as the PC's own windows give it.
pub fn size(bytes: u64) -> String {
    let mb = bytes >> 20;
    match mb {
        0 => "less than 1 MB".into(),
        1..1000 => format!("{mb} MB"),
        _ => format!("{:.1} GB", bytes as f64 / (1u64 << 30) as f64),
    }
}

/// What the drive a folder's on is called: by its letter on Windows, where people know it by that.
fn drive(at: &Path) -> String {
    match at.components().next() {
        Some(std::path::Component::Prefix(p)) => match p.kind() {
            std::path::Prefix::Disk(c) | std::path::Prefix::VerbatimDisk(c) => format!("drive {}", c as char),
            _ => "the drive they're on".into(),
        },
        _ => "the drive they're on".into(),
    }
}

/// For tests: as if this much were left on the drive (`u64::MAX`: what really is).
#[doc(hidden)]
pub static ROOM_LEFT: AtomicU64 = AtomicU64::new(u64::MAX);

/// How much room there is for me on the drive `dir` is on (or will be, once it's made); `None` where that can't be told.
pub fn room(dir: &Path) -> Option<u64> {
    match ROOM_LEFT.load(Ordering::Relaxed) {
        u64::MAX => {}
        n => return Some(n),
    }
    let dir = dir.ancestors().find(|d| d.is_dir())?;
    room_at(dir)
}

#[cfg(windows)]
fn room_at(dir: &Path) -> Option<u64> {
    let mut free = 0u64;
    // SAFETY: the path ends in a nought and lives through the call, as `free` does.
    unsafe { windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(&windows::core::HSTRING::from(dir.as_os_str()), Some(&mut free), None, None) }.ok()?;
    Some(free)
}

#[cfg(target_os = "linux")]
fn room_at(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let dir = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    // SAFETY: `s` is plain numbers, which the call fills in; the path ends in a nought and lives through it.
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    (unsafe { libc::statvfs(dir.as_ptr(), &mut s) } == 0).then(|| s.f_bavail as u64 * s.f_frsize as u64)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn room_at(_: &Path) -> Option<u64> {
    None
}

/// Whether `bytes` more fit on the drive `dir` is on, with some to spare. (Where it can't be told, they may.)
fn has_room(dir: &Path, bytes: u64) -> std::result::Result<(), NoRoom> {
    let needs = bytes + SPARE;
    match room(dir) {
        Some(left) if left < needs => Err(NoRoom { needs, left, at: dir.to_path_buf() }),
        _ => Ok(()),
    }
}

/// What went wrong, if that's the drive being full: it can fill up while a backup's being written, too.
fn no_room(e: &anyhow::Error, dir: &Path) -> Option<NoRoom> {
    use std::io::ErrorKind::{QuotaExceeded, StorageFull};
    if let Some(n) = e.downcast_ref::<NoRoom>() {
        return Some(n.clone());
    }
    let full = e.chain().filter_map(|c| c.downcast_ref::<std::io::Error>()).any(|e| matches!(e.kind(), StorageFull | QuotaExceeded));
    full.then(|| {
        let needs = newest(dir) + SPARE;
        // (A drive with room, of which I may have no more: there's none for me.)
        NoRoom { needs, left: room(dir).filter(|left| *left < needs).unwrap_or(0), at: dir.to_path_buf() }
    })
}

/// How big the newest copy of the database is here (0: there's none).
fn newest(dir: &Path) -> u64 {
    std::fs::metadata(dir.join("database").join("latest.db")).map_or(0, |m| m.len())
}

/// Whether the next copy can take the newest one's place: on Windows not while another program has it open and won't let it go (one
/// that looks into databases, say). Better known before a whole database has come than after.
#[cfg(windows)]
fn can_be_replaced(latest: &Path) -> std::result::Result<(), InUse> {
    use std::os::windows::fs::OpenOptionsExt;
    const DELETE: u32 = 0x0001_0000;
    const SHARING_VIOLATION: i32 = 32;
    // (Shared with everybody for everything: it's only whether they share it with me.)
    match std::fs::OpenOptions::new().access_mode(DELETE).share_mode(7).open(latest) {
        Err(e) if e.raw_os_error() == Some(SHARING_VIOLATION) => Err(InUse(latest.to_path_buf())),
        _ => Ok(()),
    }
}

#[cfg(not(windows))]
fn can_be_replaced(_: &Path) -> std::result::Result<(), InUse> {
    Ok(())
}

/// What there is of a server's backups in `folder`. (It reads the drive, which may be asleep, or gone: never on the window's thread.)
fn look(folder: PathBuf) -> Kept {
    // (`server.json` alone is no backup: the database may have been deleted to make room.)
    let i = info(&folder).filter(|i| i.last_backup > 0 && newest(&folder) > 0);
    // (Where the drive doesn't keep when something was made: since when there's been nothing new in the folder itself. In `database`
    // there is at every try.)
    let made = std::fs::metadata(folder.join("database")).ok().and_then(|m| m.created().ok().or_else(|| std::fs::metadata(&folder).ok()?.modified().ok()));
    let begun = made.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64);
    Kept { last: i.as_ref().map(|i| i.last_backup), begun, takes: i.as_ref().map_or(0, |i| i.takes), alone: i.is_some_and(|i| i.alone), away: false, folder }
}

/// Whether a server's folder that isn't there is away, and not only new: the last one was made right in it, or the folder that was picked for all of them (`root`) isn't there itself. (Another folder's been
/// picked since, or the server has another name: none's been made there yet, and the next one is, at once.)
fn is_away(folder: &Path, made_in: Option<&Path>, picked: Option<&Path>) -> bool {
    !folder.is_dir() && (made_in == Some(folder) || picked.is_some_and(|d| !d.is_dir()))
}

/// Looks so far, of all servers' (`BackupStatus::found`).
static LOOKS: AtomicU64 = AtomicU64::new(0);

/// The same for a server of mine, kept in `BackupStatus::kept` for whoever shows it.
pub async fn look_again(shared: &Arc<Shared>, key: &str) -> Kept {
    let look_no = LOOKS.fetch_add(1, Ordering::Relaxed) + 1;
    let (s, k) = (shared.clone(), key.to_string());
    let made_in = shared.state.read_recursive().backups.get(key).and_then(|b| b.made_in.clone());
    let kept = on_disk(move || {
        let picked = s.config.lock().backup_dir.clone();
        let mut kept = look(folder(&s, &k, &name(&s, &k)));
        kept.away = is_away(&kept.folder, made_in.as_deref(), picked.as_deref());
        Ok(kept)
    })
    .await
    .unwrap_or_default();
    let mut st = shared.state.write();
    if st.server(key).is_some() {
        st.backups.entry(key.to_string()).or_default().found(look_no, kept.clone());
    }
    drop(st);
    (shared.repaint)();
    kept
}

/// Where backups go: the setting, or "Pyr Server Backups" in Documents.
pub fn root(shared: &Shared) -> PathBuf {
    if let Some(d) = shared.config.lock().backup_dir.clone() {
        return d;
    }
    let docs = directories::UserDirs::new().and_then(|u| u.document_dir().map(Path::to_path_buf)).unwrap_or_else(|| shared.config_dir.clone());
    let dir = docs.join("Pyr Server Backups");
    // Made before the rename, they're in the old folder (`legacy::BACKUP_FOLDER`): that folder
    // becomes Pyr's (renamed), so the backups carry on where they were (kept there if it can't be).
    let old = docs.join(pyr_proto::legacy::BACKUP_FOLDER);
    if !dir.exists() && old.is_dir() && std::fs::rename(&old, &dir).is_err() {
        return old;
    }
    dir
}

/// This server's backup folder.
pub fn folder(shared: &Shared, key: &str, name: &str) -> PathBuf {
    let clean: String = name.chars().filter(|c| c.is_alphanumeric() || " -_'".contains(*c)).take(40).collect();
    let clean = clean.trim();
    let short: String = key.chars().filter(|c| c.is_ascii_alphanumeric()).take(8).collect();
    root(shared).join(if clean.is_empty() { format!("Server ({short})") } else { format!("{clean} ({short})") })
}

/// Reads a backup folder's `server.json`.
pub fn info(dir: &Path) -> Option<BackupInfo> {
    serde_json::from_slice(&std::fs::read(dir.join("server.json")).ok()?).ok()
}

/// Whether it's known that `key` isn't mine (any more).
fn somebody_elses(shared: &Shared, key: &str) -> bool {
    let st = shared.state.read_recursive();
    st.server(key).and_then(|s| s.me.as_ref()).is_some_and(|m| m.role != Role::Owner)
}

/// Whether I own `key` and it can be backed up.
pub fn can_back_up(shared: &Shared, key: &str) -> bool {
    let st = shared.state.read_recursive();
    st.server(key)
        .map(|s| s.features.iter().any(|f| f == BACKUP_FEATURE) && s.me.as_ref().map(|m| m.role == Role::Owner).unwrap_or(false))
        .unwrap_or(false)
}

/// What a notice about a server's backups is about (`AppState::trouble`).
pub fn about(key: &str) -> String {
    format!("backup:{key}")
}

/// What's said when one didn't work: what's wrong, that the last one's safe, and that it's tried again. (What's wrong comes
/// first and in the same words each time: that's what a report goes by.)
fn words(name: &str, why: &str, no_room: bool, last: Option<i64>, now: chrono::DateTime<chrono::Local>) -> String {
    let begins = if no_room { format!("{name} wasn't backed up") } else { format!("Couldn't back up {name}") };
    let kept = match last.and_then(chrono::DateTime::from_timestamp_millis).map(|t| t.with_timezone(&chrono::Local)) {
        Some(t) if t.date_naive() == now.date_naive() => format!(" The last backup, from {} today, is safe.", t.format("%-I:%M %p")),
        Some(t) => format!(" The last backup, from {}, is safe.", t.format("%b %-d at %-I:%M %p")),
        None => String::new(),
    };
    format!("{begins}: {}.{kept} Pyr tries again every few minutes.", why.trim_end_matches('.'))
}

/// Says that a backup didn't work: it stays up till it's closed, or one has worked.
pub async fn say(shared: &Arc<Shared>, key: &str, e: anyhow::Error) {
    let (full, bug) = (e.is::<NoRoom>(), !e.is::<NoRoom>() && !e.is::<InUse>() && !e.is::<Away>());
    let last = look_again(shared, key).await.last;
    let said = words(&name(shared, key), &format!("{e:#}"), full, last, chrono::Local::now());
    say_as(shared, key, full.then_some("No room for a backup"), said, bug);
}

fn say_as(shared: &Shared, key: &str, title: Option<&'static str>, said: String, bug: bool) {
    let mut st = shared.state.write();
    // (I've left it meanwhile, or handed it over.)
    if st.server(key).is_none_or(|s| s.me.as_ref().is_some_and(|m| m.role != Role::Owner)) {
        return;
    }
    st.backups.entry(key.to_string()).or_default().said = Some(pyr_proto::now_ms());
    st.trouble(&about(key), title, said, bug);
    drop(st);
    (shared.repaint)();
}

fn name(shared: &Shared, key: &str) -> String {
    shared.state.read_recursive().server(key).map(|s| s.info.name.clone()).unwrap_or_default()
}

/// Back up `key` now (if I own it); the result also shows in `AppState::backups`.
pub async fn run(shared: Arc<Shared>, key: String) -> Result<BackupInfo> {
    if !can_back_up(&shared, &key) {
        bail!("Only the server's owner can back it up (and the server needs updating to 0.6.1 or newer).");
    }
    {
        let mut st = shared.state.write();
        let b = st.backups.entry(key.clone()).or_default();
        if b.running {
            return Err(Already.into());
        }
        b.running = true;
    }
    let conn = shared.servers.lock().get(&key).and_then(|h| h.connection());
    let mut r = run_inner(&shared, &key).await;
    if let Err(e) = r {
        let (s, k) = (shared.clone(), key.clone());
        r = on_disk(move || Err(no_room(&e, &folder(&s, &k, &name(&s, &k))).map_or(e, anyhow::Error::new))).await;
    }
    // (One the connection cut short is made again once there's a connection: it says nothing of how backups go, and what was
    // wrong before it still is.)
    let cut = conn.is_some_and(|c| c.close_reason().is_some());
    {
        let mut st = shared.state.write();
        let b = st.backups.entry(key.clone()).or_default();
        b.running = false;
        match &r {
            Ok(i) => {
                b.last_ok = Some(i.last_backup);
                b.error = None;
                // (What was said of one that didn't work is over.)
                b.said = None;
                st.over(&about(&key));
            }
            Err(_) if cut => {}
            Err(e) => b.error = Some(format!("{e:#}")),
        }
    }
    look_again(&shared, &key).await;
    r
}

async fn run_inner(shared: &Arc<Shared>, key: &str) -> Result<BackupInfo> {
    let (name, entry) = {
        let st = shared.state.read_recursive();
        let name = st.server(key).map(|s| s.info.name.clone()).unwrap_or_default();
        let entry = shared.config.lock().servers.iter().find(|s| s.key == key).cloned();
        (name, entry)
    };
    let conn = shared
        .servers
        .lock()
        .get(key)
        .and_then(|h| h.connection())
        .ok_or_else(|| anyhow!("Not connected to the server right now."))?;
    let (s, k, n) = (shared.clone(), key.to_string(), name.clone());
    let (dir, database) = on_disk(move || {
        let dir = folder(&s, &k, &n);
        for d in [dir.clone(), dir.join("identity"), dir.join("files"), dir.join("database")] {
            if let Err(e) = private_dir(&d) {
                let at = root(&s);
                if !at.is_dir() {
                    return Err(Away(at).into());
                }
                return Err(anyhow::Error::new(e).context(format!("making the backup folder {}", dir.display())));
            }
        }
        // (What's due to go goes first: there may be no room for the next copy otherwise.)
        prune(&dir.join("database"));
        for d in ["", "identity", "files", "database"] {
            sweep(&dir.join(d));
        }
        // Another database about as big as the last has to fit: the server isn't asked for anything before one does.
        let database = newest(&dir);
        make_room(&dir, database)?;
        can_be_replaced(&dir.join("database").join("latest.db"))?;
        Ok((dir, database))
    })
    .await?;
    let manifest: BackupManifest =
        serde_json::from_slice(&get(&conn, BACKUP_MANIFEST).await.context("the list of what to back up")?).context("reading the list")?;

    // The server's identity (rarely changes, but cheap): its certificate as it is, its private
    // key sealed to me (a backup folder that leaks, a synced cloud folder say, then can't be
    // used to pass for the server).
    let cert = get(&conn, BACKUP_CERT).await.context("the server's certificate")?;
    let private = get(&conn, BACKUP_KEY).await.context("the server's private key")?;
    let sealed = pyr_proto::crypto::seal(&pyr_proto::crypto::backup_key(&shared.identity), &private);
    // Files: only the new ones.
    let mut bytes_total = manifest.files.iter().map(|(_, size)| size).sum::<u64>();
    let (at, files) = (dir.clone(), manifest.files.clone());
    let new = on_disk(move || {
        write_private(&at.join("identity").join(BACKUP_CERT), &cert)?;
        write_private(&at.join("identity").join(format!("{BACKUP_KEY}.sealed")), &sealed)?;
        // (Backups before 0.8 kept it as it is.)
        let _ = std::fs::remove_file(at.join("identity").join(BACKUP_KEY));
        let id = |id: &str| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit());
        let here = |id: &str, size: u64| std::fs::metadata(at.join("files").join(id)).is_ok_and(|m| m.len() == size);
        let new: Vec<(String, u64)> = files.into_iter().filter(|(f, size)| id(f) && !here(f, *size)).collect();
        make_room(&at, new.iter().map(|(_, size)| size).sum::<u64>() + database)?;
        Ok(new)
    })
    .await?;
    for (id, _) in &new {
        match fetch(shared, &conn, &format!("{BACKUP_FILE_PREFIX}{id}"), &dir.join("files").join(id), b"").await {
            Ok(_) => {}
            // Deleted on the server meanwhile: fine. (As it says so, `conn::backup_item`.)
            Err(e) if e.to_string().contains("That file is gone") => {}
            Err(e) => return Err(e.context(format!("file {id}"))),
        }
    }
    // The database, last (so it never points at files the backup doesn't have yet).
    let stamp = chrono::Local::now().format("%Y-%m-%d %H-%M").to_string();
    let latest = dir.join("database").join("latest.db");
    bytes_total += fetch(shared, &conn, BACKUP_DATABASE, &latest, b"SQLite format 3\0").await.context("the database")?;
    let at = dir.clone();
    let (takes, alone) = on_disk(move || {
        // (The backup's whole without it. That there are no copies of earlier hours, the Backups tab says.)
        let kept = by_its_time(&latest, &latest.with_file_name(format!("{stamp}.db")));
        if let Err(e) = &kept {
            tracing::warn!("this backup has no copy that's kept by its time: {e:#}");
        }
        Ok((takes(&at), kept.is_err() && by_time(&at.join("database")).is_empty()))
    })
    .await?;

    let info = BackupInfo {
        key: key.to_string(),
        name: if manifest.name.is_empty() { name } else { manifest.name.clone() },
        host: entry.as_ref().map(|e| e.host.clone()).unwrap_or_default(),
        port: entry.as_ref().map(|e| e.port).unwrap_or_default(),
        last_backup: pyr_proto::now_ms(),
        files: manifest.files.len(),
        bytes: bytes_total,
        server_version: manifest.version.clone(),
        takes,
        alone,
    };
    let (at, said) = (dir.clone(), serde_json::to_vec_pretty(&info)?);
    on_disk(move || {
        // (Whatever keeps the folder somewhere else as well may have it open for a moment: all of the database needn't come again for that.)
        let mut tries = 1;
        while let Err(e) = write_private(&at.join("server.json"), &said) {
            if tries == 5 {
                return Err(e);
            }
            tries += 1;
            std::thread::sleep(Duration::from_secs(1));
        }
        let _ = write_private(&at.join("READ ME.txt"), READ_ME);
        Ok(())
    })
    .await?;
    tracing::info!(server = %info.name, files = info.files, "backed up to {}", dir.display());
    shared.state.write().backups.entry(key.to_string()).or_default().made_in = Some(dir);
    Ok(info)
}

const READ_ME: &[u8] = b"This is a backup of a Pyr server you own: every message, channel, member, role, emoji, picture and file,\n\
         and the server's identity (the identity folder; its private key is sealed to your Pyr identity, so only your Pyr\n\
         can put it back: keep a copy of your identity.key somewhere safe too). Keep this folder to yourself.\n\n\
         To put the server back (on a new VPS, say): in Pyr, + (Add a server) > Create my own > Restore from a backup,\n\
         and pick this folder. Or by hand, as a server with a new identity (everyone needs a new invite link then), before\n\
         the server first starts: copy database/latest.db to <data folder>/pyr.db and files/ to <data folder>/files/.\n";

/// The newest copy of the database, kept by its time as well: a copy of its own, or, where that would take the room the next hour's
/// newest one needs, the same file under another name, which takes none.
fn by_its_time(latest: &Path, to: &Path) -> Result<()> {
    let tmp = coming(to);
    let made = match has_room(latest.parent().unwrap_or(latest), 2 * std::fs::metadata(latest)?.len()) {
        Ok(()) => std::fs::copy(latest, &tmp).and_then(|_| flush(&std::fs::OpenOptions::new().write(true).open(&tmp)?)),
        Err(_) => std::fs::hard_link(latest, &tmp),
    };
    done(&tmp, to, made.with_context(|| format!("writing {}", to.display())))
}

/// How much of the drive the files in a backup's folder take: a copy of the database that has two names (`by_its_time`), once.
fn takes(dir: &Path) -> u64 {
    let mut seen = std::collections::HashSet::new();
    let mut all = 0;
    for d in ["", "identity", "files", "database"] {
        for e in std::fs::read_dir(dir.join(d)).into_iter().flatten().flatten() {
            let Some(m) = e.metadata().ok().filter(|m| m.is_file()) else { continue };
            if d != "database" || which(&e.path()).is_none_or(|w| seen.insert(w)) {
                all += m.len();
            }
        }
    }
    all
}

/// Which file on which drive that is, whatever it's called (`None`: that can't be told).
#[cfg(unix)]
fn which(at: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(at).ok().map(|m| (m.dev(), m.ino()))
}

#[cfg(windows)]
fn which(at: &Path) -> Option<(u64, u64)> {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    use windows::Win32::Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle};
    // (Opened to ask about it, not to read it.)
    let f = std::fs::OpenOptions::new().access_mode(0).share_mode(7).open(at).ok()?;
    let mut i = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the file's open for as long as the call takes, and `i` is what it fills in.
    unsafe { GetFileInformationByHandle(windows::Win32::Foundation::HANDLE(f.as_raw_handle()), &mut i) }.ok()?;
    Some((i.dwVolumeSerialNumber as u64, (i.nFileIndexHigh as u64) << 32 | i.nFileIndexLow as u64))
}

/// Does `f` on a thread that may wait for the disk.
async fn on_disk<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tokio::task::spawn_blocking(f).await.map_err(|e| anyhow!("{e}"))?
}

/// Asks the server for one part of a backup: what it's sent on, and how big it is.
async fn ask(conn: &quinn::Connection, item: &str) -> Result<(quinn::RecvStream, u64)> {
    let (mut send, mut recv) = conn.open_bi().await?;
    send.write_all(FILE_PREAMBLE).await?;
    send.write_all(&framing::encode(&FileRequest::Backup { item: item.to_string() })).await?;
    send.finish()?;
    // (A database is looked through and copied before there's an answer: a very big one takes minutes.)
    let most = Duration::from_secs(if item == BACKUP_DATABASE { 600 } else { 60 });
    let reply: FileReply = tokio::time::timeout(most, crate::net::read_frame(&mut recv))
        .await
        .map_err(|_| anyhow!("the server didn't answer"))??
        .ok_or_else(|| anyhow!("the server didn't answer"))?;
    if !reply.ok {
        bail!("{}", reply.error);
    }
    if reply.size > 8 << 30 {
        bail!("too big ({} bytes)", reply.size);
    }
    Ok((recv, reply.size))
}

/// A small part of a backup, in memory.
async fn get(conn: &quinn::Connection, item: &str) -> Result<Vec<u8>> {
    let (mut recv, size) = ask(conn, item).await?;
    let bytes = tokio::time::timeout(Duration::from_secs(1800), recv.read_to_end(size as usize + 1)).await.map_err(|_| anyhow!("the download took too long"))??;
    if bytes.len() as u64 != size {
        bail!("the download was cut short");
    }
    Ok(bytes)
}

/// What a file is called until it's all there: a name of its own, that another Pyr of the owner's (on another PC, with the
/// same folder) doesn't write to as well.
fn coming(to: &Path) -> PathBuf {
    let tag = u32::from_le_bytes(pyr_proto::crypto::random_bytes::<4>());
    to.with_extension(format!("{tag:08x}.partial"))
}

/// What's written is on the disk itself. A drive somewhere else may not know how to do that, and what's written there is no worse
/// for it. Whatever else it says means that it isn't there: a network folder that's full, or a drive that's failing, may say so
/// only now, and what doesn't count as written never takes the last whole one's place.
fn flush(f: &std::fs::File) -> std::io::Result<()> {
    match f.sync_all() {
        Err(e) if cant_flush(&e) => {
            tracing::debug!("a backup's file couldn't be flushed: {e}");
            Ok(())
        }
        r => r,
    }
}

/// Whether that only says that the drive doesn't know how. (Windows: a function, a request or a call it doesn't have; Linux: EINVAL,
/// ENOSYS and EOPNOTSUPP.)
fn cant_flush(e: &std::io::Error) -> bool {
    let codes: [i32; 3] = if cfg!(windows) { [1, 50, 120] } else { [22, 38, 95] };
    e.raw_os_error().is_some_and(|c| codes.contains(&c))
}

/// There's as much of it on the drive as was written.
fn all_there(at: &Path, bytes: u64) -> Result<()> {
    let there = std::fs::metadata(at)?.len();
    if there != bytes {
        bail!("the drive has {there} of its {bytes} bytes");
    }
    Ok(())
}

/// `tmp` is written, and `to` now; or, if it didn't work out, gone.
fn done(tmp: &Path, to: &Path, written: Result<()>) -> Result<()> {
    let r = written.and_then(|()| std::fs::rename(tmp, to).with_context(|| format!("writing {}", to.display())));
    if r.is_err() {
        let _ = std::fs::remove_file(tmp);
    }
    r
}

/// A part of a backup straight to the disk, and `to` once it's whole. It has to start with `starts`. How big it was.
async fn fetch(shared: &Shared, conn: &quinn::Connection, item: &str, to: &Path, starts: &[u8]) -> Result<u64> {
    let (recv, size) = ask(conn, item).await?;
    let (tmp, to) = (coming(to), to.to_path_buf());
    let whole = take_in(shared, recv, size, &tmp, starts).await;
    on_disk(move || done(&tmp, &to, whole)).await?;
    Ok(size)
}

/// What comes, into a new file at `tmp`, a part at a time.
async fn take_in(shared: &Shared, mut recv: quinn::RecvStream, size: u64, tmp: &Path, starts: &[u8]) -> Result<()> {
    let at = tmp.to_path_buf();
    let mut file = on_disk(move || {
        has_room(at.parent().unwrap_or(&at), size)?;
        new_private(&at)
    })
    .await?;
    let (mut part, mut done) = (Vec::with_capacity(PART), 0u64);
    loop {
        // (Nothing at all for a minute: it isn't coming.)
        let next = tokio::time::timeout(Duration::from_secs(60), recv.read_chunk(PART - part.len(), true)).await;
        let next = next.map_err(|_| anyhow!("the download took too long"))??;
        let last = next.is_none();
        part.extend_from_slice(next.as_ref().map_or(&[][..], |c| &c.bytes));
        if part.len() < PART && !last {
            continue;
        }
        if done == 0 && !part.starts_with(starts) {
            bail!("the server sent something that isn't a database");
        }
        let n = part.len();
        done += n as u64;
        if done > size {
            bail!("the server sent more than it said it would");
        }
        (file, part) = on_disk(move || {
            use std::io::Write;
            crate::config::slow_disk();
            file.write_all(&part)?;
            part.clear();
            Ok((file, part))
        })
        .await
        .with_context(|| format!("writing {}", tmp.display()))?;
        if shared.call.lock().is_some() {
            tokio::time::sleep(Duration::from_secs_f64(n as f64 / IN_CALL)).await;
        }
        if last {
            break;
        }
    }
    if done != size {
        bail!("the download was cut short");
    }
    // (On the disk itself before it has its name: a power cut then leaves no empty file that looks like a copy. And closing
    // a file can take its time too: whatever looks through new ones for viruses has a look then.)
    let at = tmp.to_path_buf();
    on_disk(move || {
        crate::config::slow_disk();
        flush(&file)?;
        drop(file);
        all_there(&at, size)
    })
    .await
    .with_context(|| format!("writing {}", tmp.display()))
}

/// A new file, readable only by you from the moment it exists (on Linux: on Windows, as the folder allows).
fn new_private(path: &Path) -> Result<std::fs::File> {
    let _ = std::fs::remove_file(path);
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(path).with_context(|| format!("writing {}", path.display()))
}

/// Writes a file readable only by you, whole or not at all.
fn write_private(path: &Path, data: &[u8]) -> Result<()> {
    use std::io::Write;
    let tmp = coming(path);
    let mut f = new_private(&tmp)?;
    let written = f.write_all(data).and_then(|()| flush(&f));
    drop(f);
    done(&tmp, path, written.with_context(|| format!("writing {}", path.display())))
}

/// A folder (and those above it that are new) only you can open, on Linux: one an older Pyr
/// made, that others could open, is made yours alone too.
fn private_dir(dir: &Path) -> std::io::Result<()> {
    let mut b = std::fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(dir)?;
    #[cfg(unix)]
    std::fs::set_permissions(dir, <std::fs::Permissions as std::os::unix::fs::PermissionsExt>::from_mode(0o700))?;
    Ok(())
}

/// Files in `dir` that were cut short, as Pyr was stopped, go a day after (`coming`).
fn sweep(dir: &Path) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let day_old = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|t| t > Duration::from_secs(24 * 60 * 60)));
    for p in rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "partial") && day_old(p)) {
        let _ = std::fs::remove_file(p);
    }
}

/// The copies in `dir` that are kept by their time, the newest first.
fn by_time(dir: &Path) -> Vec<(chrono::NaiveDateTime, PathBuf)> {
    let mut copies: Vec<(chrono::NaiveDateTime, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        // (One that was cut short is no copy to keep in another's place.)
        .filter(|p| p.extension().is_some_and(|e| e == "db"))
        .filter_map(|p| {
            let t = chrono::NaiveDateTime::parse_from_str(p.file_stem()?.to_str()?, "%Y-%m-%d %H-%M").ok()?;
            Some((t, p))
        })
        .collect();
    copies.sort_by(|a, b| b.0.cmp(&a.0));
    copies
}

/// Which of them are due to go at `now`: every copy from the last two days stays, then one a day for three months, then one a
/// month for good.
fn due_to_go(copies: Vec<(chrono::NaiveDateTime, PathBuf)>, now: chrono::NaiveDateTime) -> Vec<PathBuf> {
    let (mut days, mut months) = (std::collections::HashSet::new(), std::collections::HashSet::new());
    let mut stays = |t: chrono::NaiveDateTime| match now - t {
        age if age < chrono::Duration::days(2) => true,
        age if age < chrono::Duration::days(92) => days.insert(t.date()),
        _ => months.insert(t.format("%Y-%m").to_string()),
    };
    copies.into_iter().filter(|(t, _)| !stays(*t)).map(|(_, p)| p).collect()
}

/// The ones that are due to go do.
fn prune(dir: &Path) {
    prune_at(dir, chrono::Local::now().naive_local());
}

fn prune_at(dir: &Path, now: chrono::NaiveDateTime) {
    let copies = by_time(dir);
    // (How old they are, to the newest of them: a clock that's months ahead for once would have the last days' copies thinned out. And
    // one made then, from a time that hasn't come, makes none of the others any older.)
    let now = copies.first().map_or(now, |c| c.0.min(now));
    for p in due_to_go(copies, now) {
        let _ = std::fs::remove_file(&p);
    }
}

/// Whether `bytes` more fit, once what may make way for them has. (An outside reader: `prune` counts to the newest copy there is, and while
/// there's no room no newer one is made. None was ever due again, and on a drive that had filled up backups stopped for good.)
fn make_room(dir: &Path, bytes: u64) -> std::result::Result<(), NoRoom> {
    thin_out(&dir.join("database"), chrono::Local::now().naive_local(), || has_room(dir, bytes))
}

/// Where it doesn't fit, the copies that are due to go by the clock itself do, the oldest first, and no more of them than it takes.
fn thin_out(dir: &Path, now: chrono::NaiveDateTime, fits: impl Fn() -> std::result::Result<(), NoRoom>) -> std::result::Result<(), NoRoom> {
    let mut r = fits();
    if r.is_err() {
        for p in due_to_go(by_time(dir), now).iter().rev() {
            if std::fs::remove_file(p).is_ok() {
                r = fits();
            }
            if r.is_ok() {
                break;
            }
        }
    }
    r
}

/// Whether it's time for the next one: an hour after the last whole one, at once where there's none, and each time it's looked at while
/// they go wrong. (A last one from a time that hasn't come: the PC's clock was ahead. That says nothing.)
fn due(last: Option<i64>, failed: bool, now: i64) -> bool {
    failed || last.is_none_or(|t| now - t >= EVERY.as_millis() as i64 || t > now + 60_000)
}

/// Whether it's said that a backup didn't work: once as they begin to go wrong and once a day while they do, not every few
/// minutes. One the connection cut short is made again once there's a connection (`run`): that's said only when there has been
/// no whole one for a day. (`last`, `said`: how long ago the last whole one was, or the first was begun where there's been none, and
/// how long since it was last said, in ms.)
fn worth_saying(cut: bool, last: Option<i64>, said: Option<i64>) -> bool {
    (!cut || last.is_some_and(|t| t > SAY_AGAIN)) && said.is_none_or(|t| t >= SAY_AGAIN)
}

/// While connected to a server I own: back it up now and then every hour.
pub fn spawn_schedule(shared: Arc<Shared>, key: String, conn: quinn::Connection) {
    shared.rt.clone().spawn(async move {
        // Give the app a moment to settle after connecting.
        tokio::time::sleep(Duration::from_secs(20)).await;
        loop {
            if conn.close_reason().is_some() {
                return;
            }
            // (Not while one's being made already, by hand say.)
            let (making, failed, known) = shared.state.read_recursive().backups.get(&key).map_or((false, false, None), |b| (b.running, b.error.is_some(), b.last()));
            if somebody_elses(&shared, &key) {
                // (I've handed it over: what was said of its backups isn't mine to see to any more.)
                shared.state.write().over(&about(&key));
            }
            // (By what's known of the last one at first: the drive it's on isn't woken for less.)
            if can_back_up(&shared, &key) && !making && due(known, failed, pyr_proto::now_ms()) {
                let kept = look_again(&shared, &key).await;
                if due(if kept.away { known } else { kept.last }, failed, pyr_proto::now_ms()) {
                    let said = || shared.state.read_recursive().backups.get(&key).map_or((None, false), |b| (b.said, b.running));
                    let before = said().0;
                    match run(shared.clone(), key.clone()).await {
                        // (It had been said that they go wrong: they don't any more.)
                        Ok(i) if before.is_some() => {
                            shared.state.write().toast(format!("{} is backed up again.", i.name), false);
                            (shared.repaint)();
                        }
                        Ok(_) => {}
                        Err(e) => {
                            tracing::warn!("backup failed: {e:#}");
                            let (now, cut, (said, running)) = (pyr_proto::now_ms(), conn.close_reason().is_some(), said());
                            // (One's being made by hand since a moment ago: that one says how it goes.)
                            if running || !worth_saying(cut, kept.last.or(kept.begun).map(|t| now - t), said.map(|t| now - t)) {
                            } else if cut {
                                let name = name(&shared, &key);
                                let text = match kept.last {
                                    Some(_) => format!("{name} hasn't been backed up for over a day: the connection's cut each time."),
                                    None => format!("There's no backup of {name} yet: the connection's cut each time."),
                                };
                                say_as(&shared, &key, None, text, true);
                            } else {
                                say(&shared, &key, e).await;
                            }
                        }
                    }
                }
            }
            tokio::time::sleep(Duration::from_secs(5 * 60)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Kept: every copy of the last two days, and the last of each day before. One that was cut short (a call holds a
    /// download back to a minute or more, 0.16.28) takes no copy's place, however late in the day it is, and goes after one.
    #[test]
    fn one_cut_short_takes_no_copys_place() {
        let dir = std::env::temp_dir().join(format!("pyr-prune-{}-{}", std::process::id(), pyr_proto::now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let at = |days: i64, hour: u32| {
            let day = chrono::Local::now().date_naive() - chrono::Duration::days(days);
            day.and_hms_opt(hour, 0, 0).unwrap().format("%Y-%m-%d %H-%M").to_string()
        };
        let make = |name: String, days: u64| {
            let f = std::fs::File::create(dir.join(name)).unwrap();
            f.set_modified(std::time::SystemTime::now() - Duration::from_secs(days * 24 * 60 * 60)).unwrap();
        };
        for (name, days) in [(at(1, 9), 1), (at(1, 15), 1), (at(3, 9), 3), (at(3, 15), 3), (at(4, 10), 4)] {
            make(format!("{name}.db"), days);
        }
        make("latest.db".into(), 0);
        make(format!("{}.0a1b2c3d.partial", at(3, 23)), 3);
        // (As one was called before 0.16.28: by its date alone.)
        make(format!("{}.partial", at(3, 22)), 3);
        make("coming.partial".into(), 0);
        prune(&dir);
        let names = || std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned());
        assert!(names().any(|n| n == format!("{}.db", at(3, 15))), "a whole copy went for one that isn't");
        sweep(&dir);
        let mut left: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        let mut kept: Vec<String> = [at(4, 10), at(3, 15), at(1, 9), at(1, 15)].iter().map(|n| format!("{n}.db")).chain(["coming.partial".into(), "latest.db".into()]).collect();
        kept.sort();
        assert_eq!(left, kept);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// (0.18.1) What a server's owner reads when there's no room: how much is wanted, where, and how much there is; that the
    /// last backup's safe; and that it's tried again. No code of Windows' or Linux's.
    #[test]
    fn no_room_is_said_in_words() {
        use chrono::TimeZone;
        let at = |d: u32, h: u32, m: u32| chrono::Local.with_ymd_and_hms(2026, 12, d, h, m, 0).unwrap();
        let docs = if cfg!(windows) { r"C:\Users\kit\Documents\Pyr Server Backups" } else { "/home/kit/Documents/Pyr Server Backups" };
        let on = if cfg!(windows) { "drive C" } else { "the drive they're on" };
        let full = NoRoom { needs: 92_700_672 + SPARE, left: 88 << 20, at: docs.into() }.to_string();
        assert_eq!(full, format!("a backup needs about 290 MB free on {on}, and there's 88 MB"));
        let said = |last| words("Ember Hall", &full, true, last, at(30, 1, 32));
        let ends = "Pyr tries again every few minutes.";
        assert_eq!(said(Some(at(30, 0, 30).timestamp_millis())), format!("Ember Hall wasn't backed up: {full}. The last backup, from 12:30 AM today, is safe. {ends}"));
        assert_eq!(said(Some(at(29, 23, 28).timestamp_millis())), format!("Ember Hall wasn't backed up: {full}. The last backup, from Dec 29 at 11:28 PM, is safe. {ends}"));
        assert_eq!(said(None), format!("Ember Hall wasn't backed up: {full}. {ends}"), "there's none to speak of");
        // Anything else that's wrong comes first, as it was told: a report's by that.
        assert_eq!(words("Ember Hall", "the server didn't answer.", false, None, at(30, 1, 32)), format!("Couldn't back up Ember Hall: the server didn't answer. {ends}"));
        let sizes: Vec<String> = [0, 5 << 20, 999 << 20, 1000 << 20, 1_600 << 20, 98 << 30].map(size).into();
        assert_eq!(sizes, ["less than 1 MB", "5 MB", "999 MB", "1.0 GB", "1.6 GB", "98.0 GB"]);
    }

    /// The drive can fill up while a backup's being written, too: that's the same trouble, however deep in what went wrong it's told.
    #[test]
    fn a_full_drive_is_known_for_one() {
        let code = if cfg!(windows) { 112 } else { 28 };
        let io = || std::io::Error::from_raw_os_error(code);
        let e = anyhow::Error::new(io()).context("writing latest.db").context("the database");
        assert!(crate::state::drive_is_full(&format!("Couldn't save your settings: {e:#}")), "{e:#}");
        let dir = std::env::temp_dir();
        assert_eq!(no_room(&e, &dir).map(|n| (n.needs, n.at)), Some((SPARE, dir.clone())));
        let told = NoRoom { needs: 7, left: 3, at: dir.clone() };
        assert_eq!(no_room(&anyhow::Error::new(told.clone()).context("the database"), &dir), Some(told), "as it was found");
        assert_eq!(no_room(&anyhow!("the server didn't answer"), &dir), None);
        assert_eq!(no_room(&anyhow::Error::new(std::io::Error::from(std::io::ErrorKind::PermissionDenied)), &dir), None);
        // (A server that has no room says so of itself: this PC's drive has nothing to do with it.)
        assert!(!crate::state::drive_is_full(&format!("The server couldn't read its database: {}", io())));
        assert!(!crate::state::drive_is_full("Couldn't open it: Access is denied. (os error 5)"));
        // How much there really is can be told, here and in a folder that isn't made yet.
        assert!(room(&dir).is_some_and(|n| n > 0) && room(&dir.join("not").join("yet")).is_some());
    }

    /// Said as they begin to go wrong and once a day while they do; one the connection cut short only when there has been no
    /// whole one for a day.
    #[test]
    fn its_said_once_a_day_at_most() {
        let (minute, day) = (60_000, SAY_AGAIN);
        for (cut, last, said, want) in [
            (false, Some(65 * minute), None, true),
            (false, None, None, true),
            (false, Some(70 * minute), Some(5 * minute), false),
            (false, Some(2 * day), Some(day - minute), false),
            (false, Some(2 * day), Some(day), true),
            (true, Some(65 * minute), None, false),
            (true, None, None, false),
            (true, Some(day + minute), None, true),
            (true, Some(day + 6 * minute), Some(5 * minute), false),
        ] {
            assert_eq!(worth_saying(cut, last, said), want, "cut {cut}, the last {last:?} ago, said {said:?} ago");
        }
    }

    /// A clock that's months ahead for once thins out nothing of the last days, and a copy made then makes none of the others older.
    #[test]
    fn a_clock_thats_ahead_thins_out_nothing() {
        let dir = std::env::temp_dir().join(format!("pyr-clock-{}-{}", std::process::id(), pyr_proto::now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let now = chrono::NaiveDate::from_ymd_opt(2026, 12, 30).unwrap().and_hms_opt(12, 0, 0).unwrap();
        let put = |t: chrono::NaiveDateTime| std::fs::write(dir.join(format!("{}.db", t.format("%Y-%m-%d %H-%M"))), b"x").unwrap();
        let hours: Vec<_> = (1..=30).map(|h| now - chrono::Duration::hours(h)).collect();
        hours.iter().for_each(|t| put(*t));
        let left = || std::fs::read_dir(&dir).unwrap().count();
        prune_at(&dir, now + chrono::Duration::days(200));
        assert_eq!(left(), 30, "the clock was ahead");
        put(now + chrono::Duration::days(200));
        prune_at(&dir, now);
        assert_eq!(left(), 31, "it's right again");
        // (and two days on they're thinned out as ever: one a day)
        std::fs::remove_file(dir.join(format!("{}.db", (now + chrono::Duration::days(200)).format("%Y-%m-%d %H-%M")))).unwrap();
        put(now + chrono::Duration::days(5));
        prune_at(&dir, now + chrono::Duration::days(5));
        assert_eq!(left(), 1 + 2, "the last of the 29th, the last of the 30th, and the new one");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// (An outside reader.) A drive that's filled up: no newer copy has been made since, and the ones that are due to go by the clock make way for one, the oldest first and no more of them than it takes.
    /// None that isn't due goes, room or no room; and where there's room none goes at all.
    #[test]
    fn a_full_drive_makes_room_for_the_next() {
        let dir = std::env::temp_dir().join(format!("pyr-full-{}-{}", std::process::id(), pyr_proto::now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let hour = |h: i64| chrono::NaiveDate::from_ymd_opt(2026, 12, 30).unwrap().and_hms_opt(1, 30, 0).unwrap() - chrono::Duration::hours(h);
        let name = |t: chrono::NaiveDateTime| format!("{}.db", t.format("%Y-%m-%d %H-%M"));
        // (Thirty hours: two of them on the 30th, twenty-four on the 29th, four on the 28th.)
        let fill = || (0..30).for_each(|h| std::fs::write(dir.join(name(hour(h))), b"x").unwrap());
        std::fs::write(dir.join("latest.db"), b"x").unwrap();
        let left = || by_time(&dir).len();
        let fits = |most: usize| {
            let dir = dir.clone();
            move || if by_time(&dir).len() <= most { Ok(()) } else { Err(NoRoom { needs: 2, left: 1, at: dir.clone() }) }
        };
        let two_days_on = hour(0) + chrono::Duration::hours(47);
        fill();
        prune_at(&dir, two_days_on);
        assert_eq!(left(), 30, "to the newest of them none is two days old");
        thin_out(&dir, two_days_on, fits(30)).unwrap();
        assert_eq!(left(), 30, "there's room");
        thin_out(&dir, two_days_on, fits(27)).unwrap();
        assert!(left() == 27 && (27..30).all(|h| !dir.join(name(hour(h))).exists()), "the oldest three make way");
        // As much as may go, and it's not enough: the last of each day stays, and whatever isn't two days old.
        fill();
        assert_eq!(thin_out(&dir, two_days_on, fits(3)).unwrap_err().left, 1);
        let kept: Vec<_> = by_time(&dir).into_iter().map(|c| c.0).collect();
        assert_eq!(kept, [hour(0), hour(1), hour(2), hour(26)], "the clock has it that all but the two newest are two days old");
        assert!(dir.join("latest.db").exists());
        // Nothing's due within the two days: nothing goes, however full it is.
        fill();
        assert!(thin_out(&dir, hour(0) + chrono::Duration::hours(12), fits(5)).is_err());
        assert_eq!(left(), 30);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What a look at the folder found is taken for what's there now only while no later look has been: another folder was picked meanwhile, say. And a folder that's away for a moment doesn't make the
    /// last backup any older.
    #[test]
    fn a_late_look_says_nothing() {
        let mut b = crate::state::BackupStatus { last_ok: Some(500), ..Default::default() };
        assert_eq!(b.last(), Some(500), "what I made myself, till it's been looked at");
        let there = |folder: &str, last| Kept { folder: folder.into(), last, ..Default::default() };
        b.found(2, there("new", None));
        b.found(1, there("old", Some(400)));
        assert_eq!((b.kept.as_ref().unwrap().folder.as_path(), b.last()), (Path::new("new"), None), "the old folder came back");
        b.found(3, there("new", Some(700)));
        assert_eq!(b.last(), Some(700));
        b.found(4, Kept { away: true, ..there("new", None) });
        assert_eq!(b.last(), Some(500), "away isn't gone");
        let e = anyhow::Error::new(Away("Z:/Backups".into()));
        assert!(e.is::<Away>() && format!("{e:#}").contains("isn't there right now (Z:/Backups)"));
    }

    /// A folder that isn't there is away if the last one was made in it, or if the one that was picked for all of them isn't there; and with another picked since, or the server called something else, it's only new.
    #[test]
    fn a_new_folder_isnt_away() {
        let root = std::env::temp_dir().join(format!("pyr-away-{}-{}", std::process::id(), pyr_proto::now_ms()));
        let (first, second) = (root.join("first"), root.join("second"));
        for d in [first.join("Ember Hall (abc)"), second.clone()] {
            std::fs::create_dir_all(d).unwrap();
        }
        let (made, renamed) = (first.join("Ember Hall (abc)"), first.join("Ash Hall (abc)"));
        // (The folder, whether the last one was made, and where, the one that's picked; and whether it's away.)
        for (folder, made_in, picked, want) in [
            (&made, Some(&made), Some(&first), false),
            (&second.join("Ember Hall (abc)"), Some(&made), Some(&second), false),
            (&second.join("Ember Hall (abc)"), None, Some(&second), false),
            (&renamed, Some(&made), Some(&first), false),
            (&renamed, Some(&renamed), Some(&first), true),
            (&renamed, Some(&renamed), None, true),
            (&root.join("Z/Ember Hall (abc)"), Some(&made), Some(&root.join("Z")), true),
            (&root.join("Z/Ember Hall (abc)"), None, Some(&root.join("Z")), true),
            (&root.join("Z/Ember Hall (abc)"), None, None, false),
        ] {
            assert_eq!(is_away(folder, made_in.map(PathBuf::as_path), picked.map(PathBuf::as_path)), want, "{folder:?}, the last in {made_in:?}, picked: {picked:?}");
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// An hour after the last whole one, at once where there's none or the last try failed, and a last one from the future holds nothing up.
    #[test]
    fn the_next_one_comes_when_its_due() {
        let (now, minute) = (1_000_000_000_000, 60_000);
        for (last, failed, want) in [
            (None, false, true),
            (Some(now - 59 * minute), false, false),
            (Some(now - 60 * minute), false, true),
            (Some(now - 5 * minute), true, true),
            (Some(now + 30_000), false, false),
            (Some(now + 90 * 24 * 60 * minute), false, true),
        ] {
            assert_eq!(due(last, failed, now), want, "the last {last:?}, the last try failed: {failed}");
        }
    }

    /// What isn't on the drive isn't a backup: a drive that says so as it's asked to have it all fails it, and only one that doesn't know
    /// how to be asked is let by; a file that's shorter than what was written fails it too.
    #[test]
    fn what_isnt_on_the_drive_is_no_backup() {
        let err = std::io::Error::from_raw_os_error;
        let (by, no) = if cfg!(windows) { ([1, 50, 120], [112, 39, 1117, 64]) } else { ([22, 38, 95], [28, 122, 5, 116]) };
        assert!(by.into_iter().all(|c| cant_flush(&err(c))) && !no.into_iter().any(|c| cant_flush(&err(c))));
        assert!(!cant_flush(&std::io::Error::other("something else")));
        let dir = std::env::temp_dir().join(format!("pyr-there-{}-{}", std::process::id(), pyr_proto::now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let (tmp, to) = (dir.join("a.partial"), dir.join("latest.db"));
        std::fs::write(&to, b"the last whole one").unwrap();
        std::fs::write(&tmp, b"half of").unwrap();
        assert!(done(&tmp, &to, all_there(&tmp, 14)).is_err());
        assert!(!tmp.exists() && std::fs::read(&to).unwrap() == b"the last whole one", "it took the last whole one's place");
        // (A quota: the drive has room, and I have none.)
        let full = no_room(&anyhow::Error::new(err(if cfg!(windows) { 112 } else { 122 })), &dir).unwrap();
        assert!(full.left < full.needs, "{full:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// "The last backup is safe" is said of one that's there: not of a folder with `server.json` alone, nor of one that's gone.
    #[test]
    fn whats_there_is_what_the_folder_says() {
        let dir = std::env::temp_dir().join(format!("pyr-look-{}-{}", std::process::id(), pyr_proto::now_ms()));
        assert_eq!(look(dir.clone()), Kept { folder: dir.clone(), ..Default::default() }, "there's no such folder");
        std::fs::create_dir_all(dir.join("database")).unwrap();
        let k = look(dir.clone());
        assert!(k.last.is_none() && k.begun.is_some_and(|t| (pyr_proto::now_ms() - t).abs() < 60_000), "begun just now, and none yet: {k:?}");
        let info = BackupInfo { last_backup: 1_700_000_000_000, takes: 5, alone: true, ..Default::default() };
        std::fs::write(dir.join("server.json"), serde_json::to_vec(&info).unwrap()).unwrap();
        assert_eq!(look(dir.clone()).last, None, "server.json alone");
        std::fs::write(dir.join("database/latest.db"), b"").unwrap();
        assert_eq!(look(dir.clone()).last, None, "an empty one");
        std::fs::write(dir.join("database/latest.db"), b"SQLite format 3\0").unwrap();
        let k = look(dir.clone());
        assert_eq!((k.last, k.takes, k.alone), (Some(1_700_000_000_000), 5, true));
        // (One an older Pyr made has no word of what's new.)
        std::fs::write(dir.join("server.json"), br#"{"key":"k","last_backup":1700000000000}"#).unwrap();
        assert_eq!((look(dir.clone()).last, look(dir.clone()).alone), (Some(1_700_000_000_000), false));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The copy that's kept by its time is one of its own where there's room for it, and the newest one under another name where
    /// there isn't; what's in it is the same, and stays as the next backup takes the newest one's place.
    #[test]
    fn a_copy_by_its_time_never_wants_for_room() {
        let dir = std::env::temp_dir().join(format!("pyr-by-its-time-{}-{}", std::process::id(), pyr_proto::now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let (latest, one, two) = (dir.join("latest.db"), dir.join("2026-12-30 01-37.db"), dir.join("2026-12-30 02-37.db"));
        std::fs::write(&latest, b"as it was at 1:37").unwrap();
        // (As if there were room for it and for the next hour's newest one, and then as if there weren't quite.)
        let both = SPARE + 2 * std::fs::metadata(&latest).unwrap().len();
        ROOM_LEFT.store(both, Ordering::Relaxed);
        by_its_time(&latest, &one).unwrap();
        ROOM_LEFT.store(both - 1, Ordering::Relaxed);
        by_its_time(&latest, &two).unwrap();
        ROOM_LEFT.store(u64::MAX, Ordering::Relaxed);
        std::fs::create_dir_all(dir.join("database")).unwrap();
        for (from, to) in [(&latest, "latest.db"), (&two, "a.db"), (&one, "b.db")] {
            std::fs::hard_link(from, dir.join("database").join(to)).unwrap();
        }
        let len = std::fs::metadata(&latest).unwrap().len();
        // (The three beside it are the same two files: what's in the folder itself is counted by its name.)
        assert_eq!(takes(&dir), 3 * len + 2 * len, "one that has two names is one file");
        // (The same file or another: what's written to the one is in the other, or isn't.)
        let same = |a: &Path, b: &Path| {
            let was = std::fs::read(a).unwrap();
            std::fs::write(a, b"written to").unwrap();
            let r = std::fs::read(b).unwrap() == b"written to";
            std::fs::write(a, was).unwrap();
            r
        };
        assert!(!same(&latest, &one), "there's room: a copy of its own");
        assert!(same(&latest, &two), "one file, two names");
        // The next backup: a new file under the newest one's name.
        let tmp = coming(&latest);
        std::fs::write(&tmp, b"as it was at 2:37").unwrap();
        done(&tmp, &latest, Ok(())).unwrap();
        assert_eq!(std::fs::read(&two).unwrap(), b"as it was at 1:37");
        assert_eq!(std::fs::read(&latest).unwrap(), b"as it was at 2:37");
        assert_eq!(takes(dir.parent().unwrap().join("nowhere").as_path()), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
