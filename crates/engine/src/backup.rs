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

use std::path::{Path, PathBuf};
use std::sync::Arc;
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

/// Whether I own `key` and it can be backed up.
pub fn can_back_up(shared: &Shared, key: &str) -> bool {
    let st = shared.state.read_recursive();
    st.server(key)
        .map(|s| s.features.iter().any(|f| f == BACKUP_FEATURE) && s.me.as_ref().map(|m| m.role == Role::Owner).unwrap_or(false))
        .unwrap_or(false)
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
            bail!("A backup of this server is already running.");
        }
        b.running = true;
    }
    let conn = shared.servers.lock().get(&key).and_then(|h| h.connection());
    let r = run_inner(&shared, &key).await;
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
            }
            Err(_) if cut => {}
            Err(e) => b.error = Some(format!("{e:#}")),
        }
    }
    (shared.repaint)();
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
    let dir = on_disk(move || {
        let dir = folder(&s, &k, &n);
        for d in [dir.clone(), dir.join("identity"), dir.join("files"), dir.join("database")] {
            private_dir(&d).with_context(|| format!("making the backup folder {}", dir.display()))?;
        }
        Ok(dir)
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
        Ok(files.into_iter().filter(|(f, size)| id(f) && !here(f, *size)).map(|(f, _)| f).collect::<Vec<_>>())
    })
    .await?;
    for id in &new {
        match fetch(shared, &conn, &format!("{BACKUP_FILE_PREFIX}{id}"), &dir.join("files").join(id), b"").await {
            Ok(_) => {}
            // Deleted on the server meanwhile: fine. (As it says so, `conn::backup_item`.)
            Err(e) if e.to_string().contains("That file is gone") => {}
            Err(e) => return Err(e.context(format!("file {id}"))),
        }
    }
    // The database, last (so it never points at files the backup doesn't have yet).
    let now = chrono::Local::now();
    let stamp = now.format("%Y-%m-%d %H-%M").to_string();
    let newest = dir.join("database").join(format!("{stamp}.db"));
    bytes_total += fetch(shared, &conn, BACKUP_DATABASE, &newest, b"SQLite format 3\0").await.context("the database")?;
    let at = dir.clone();
    on_disk(move || {
        let latest = at.join("database").join("latest.db");
        let tmp = coming(&latest);
        let copied = std::fs::copy(&newest, &tmp).and_then(|_| Ok(flush(&std::fs::OpenOptions::new().write(true).open(&tmp)?)));
        done(&tmp, &latest, copied.with_context(|| format!("writing {}", latest.display())))?;
        prune(&at.join("database"));
        for d in ["", "identity", "files", "database"] {
            sweep(&at.join(d));
        }
        Ok(())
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
    };
    let (at, said) = (dir.clone(), serde_json::to_vec_pretty(&info)?);
    on_disk(move || {
        write_private(&at.join("server.json"), &said)?;
        let _ = write_private(&at.join("READ ME.txt"), READ_ME);
        Ok(())
    })
    .await?;
    tracing::info!(server = %info.name, files = info.files, "backed up to {}", dir.display());
    Ok(info)
}

const READ_ME: &[u8] = b"This is a backup of a Pyr server you own: every message, channel, member, role, emoji, picture and file,\n\
         and the server's identity (the identity folder; its private key is sealed to your Pyr identity, so only your Pyr\n\
         can put it back: keep a copy of your identity.key somewhere safe too). Keep this folder to yourself.\n\n\
         To put the server back (on a new VPS, say): in Pyr, + (Add a server) > Create my own > Restore from a backup,\n\
         and pick this folder. Or by hand, as a server with a new identity (everyone needs a new invite link then), before\n\
         the server first starts: copy database/latest.db to <data folder>/pyr.db and files/ to <data folder>/files/.\n";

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

/// What's written is on the disk itself, as far as the disk will have it. (A drive somewhere else may not know how: what's
/// written there is no worse for that.)
fn flush(f: &std::fs::File) {
    if let Err(e) = f.sync_all() {
        tracing::debug!("a backup's file couldn't be flushed: {e}");
    }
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
    let mut file = on_disk(move || new_private(&at)).await?;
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
    on_disk(move || {
        crate::config::slow_disk();
        flush(&file);
        Ok(())
    })
    .await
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
    let written = f.write_all(data);
    flush(&f);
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

/// Keeps every copy from the last two days, then one a day for three months, then one a
/// month for good.
fn prune(dir: &Path) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut copies: Vec<(chrono::NaiveDateTime, PathBuf)> = rd
        .flatten()
        .map(|e| e.path())
        // (One that was cut short is no copy to keep in another's place.)
        .filter(|p| p.extension().is_some_and(|e| e == "db"))
        .filter_map(|p| {
            let stem = p.file_stem()?.to_str()?.to_string();
            let t = chrono::NaiveDateTime::parse_from_str(&stem, "%Y-%m-%d %H-%M").ok()?;
            Some((t, p))
        })
        .collect();
    copies.sort_by(|a, b| b.0.cmp(&a.0));
    let now = chrono::Local::now().naive_local();
    let mut seen_days = std::collections::HashSet::new();
    let mut seen_months = std::collections::HashSet::new();
    for (t, p) in copies {
        let age = now - t;
        let keep = if age < chrono::Duration::days(2) {
            true
        } else if age < chrono::Duration::days(92) {
            seen_days.insert(t.date())
        } else {
            seen_months.insert((t.format("%Y-%m").to_string(), ()))
        };
        if !keep {
            let _ = std::fs::remove_file(&p);
        }
    }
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
            let making = shared.state.read_recursive().backups.get(&key).is_some_and(|b| b.running);
            if can_back_up(&shared, &key) && !making {
                let (mut last, name) = {
                    let st = shared.state.read_recursive();
                    (st.backups.get(&key).and_then(|b| b.last_ok), st.server(&key).map(|s| s.info.name.clone()).unwrap_or_default())
                };
                // (Not since Pyr started: what the backup itself says.)
                if last.is_none() {
                    let (s, k) = (shared.clone(), key.clone());
                    last = on_disk(move || Ok(info(&folder(&s, &k, &name)).map(|i| i.last_backup))).await.ok().flatten();
                }
                if last.is_none_or(|t| pyr_proto::now_ms() - t >= EVERY.as_millis() as i64) {
                    let failing = shared.state.read_recursive().backups.get(&key).map(|b| b.error.is_some()).unwrap_or(false);
                    if let Err(e) = run(shared.clone(), key.clone()).await {
                        tracing::warn!("backup failed: {e:#}");
                        // Said once per run of failures, not every few minutes. One the connection cut short isn't one of
                        // them (`run`): but if there's been no whole one for a day, that's said, once.
                        let cut = conn.close_reason().is_some();
                        let old = last.is_some_and(|t| pyr_proto::now_ms() - t > 24 * 60 * 60 * 1000);
                        let name = || shared.state.read_recursive().server(&key).map(|s| s.info.name.clone()).unwrap_or_default();
                        if !failing && !cut {
                            crate::errors::report(format!("Couldn't back up {}: {e:#}", name()));
                        } else if cut && old && !std::mem::replace(&mut shared.state.write().backups.entry(key.clone()).or_default().said_old, true) {
                            crate::errors::report(format!("{} hasn't been backed up for over a day: the connection's cut each time.", name()));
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
}
