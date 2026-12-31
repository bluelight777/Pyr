//! (0.18.1) A server of mine is backed up to a drive that fills up (Blue, Dec 30: "Couldn't back up ... There is not enough space on
//! the disk. (os error 112)", in a red box that was still there half an hour after the next backup had worked). The last whole one
//! stays as it was, it's said in words and not sent in as a bug, and that goes by itself once there's room again and a backup has
//! worked.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use pyr_engine::backup::ROOM_LEFT;
use pyr_engine::state::{ConnStatus, Toast};
use pyr_engine::{Engine, EngineOptions};
use pyr_proto::control::ChannelKind;

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pyr-backup-room-{name}-{}-{}", std::process::id(), pyr_proto::now_ms()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

async fn wait_for(what: &str, secs: u64, mut cond: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(secs);
    while !cond() {
        assert!(Instant::now() < deadline, "timed out waiting for: {what}");
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
}

/// Everything in a backup's folder: what it's called, how it is, and when it was written.
fn all(dir: &Path) -> Vec<(String, Vec<u8>, std::time::SystemTime)> {
    let mut v = Vec::new();
    for d in ["", "identity", "files", "database"] {
        for e in std::fs::read_dir(dir.join(d)).unwrap().flatten().filter(|e| e.path().is_file()) {
            v.push((format!("{d}/{}", e.file_name().to_string_lossy()), std::fs::read(e.path()).unwrap(), e.metadata().unwrap().modified().unwrap()));
        }
    }
    v.sort();
    v
}

/// (One test: how much room there is, is for the whole program.)
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_drive_that_fills_up() {
    let server = pyr_server::start(pyr_server::ServerConfig { data_dir: temp_dir("server"), bind: "127.0.0.1:0".parse().unwrap(), public_host: Some("127.0.0.1".into()), name: Some("Ember Hall".into()) }).await.unwrap();
    let (dir, backups) = (temp_dir("kit"), temp_dir("backups"));
    let cfg = pyr_engine::config::Config { display_name: "Kit".into(), backup_dir: Some(backups.clone()), ..Default::default() };
    pyr_engine::config::save_config(&dir, &cfg).unwrap();
    let e = Engine::start(EngineOptions { config_dir: Some(dir), push_to_talk: false, audio: None, ..Default::default() }).unwrap();
    e.add_server(&server.owner_link().unwrap()).unwrap();
    wait_for("kit's server", 10, || e.state().servers.first().is_some_and(|s| s.status == ConnStatus::Connected)).await;
    let key = e.state().servers[0].key.clone();
    wait_for("it can be backed up", 10, || e.can_back_up(&key)).await;
    let general = e.state().servers[0].channels.iter().find(|c| c.kind == ChannelKind::Text).unwrap().id;
    let says = async |what: &str| {
        e.send_message(&key, general, what, None);
        wait_for(what, 10, || e.state().servers[0].logs.get(&general).is_some_and(|l| l.messages.iter().any(|m| m.content == what))).await;
    };
    let status = || e.state().backups.get(&key).cloned().unwrap_or_default();
    let up = || -> Vec<Toast> { e.state().toasts.iter().filter(|t| t.error).cloned().collect() };
    let folder = e.backup_folder(&key);

    // One while there's room: whole, and kept by its time as well, as a copy of its own.
    says("the first evening").await;
    e.backup_now(&key);
    wait_for("the first backup", 30, || !status().running && status().last_ok.is_some()).await;
    let was = all(&folder);
    assert_eq!(was.iter().filter(|f| f.0.starts_with("/database/") || f.0.starts_with("database/")).count(), 2, "the newest, and by its time");
    let info = pyr_engine::backup::info(&folder).unwrap();
    assert!(info.takes >= was.iter().filter(|f| f.0.starts_with("database/")).map(|f| f.1.len() as u64).sum::<u64>(), "{}", info.takes);
    assert!(up().is_empty());
    let kept = || status().kept.unwrap_or_default();
    assert_eq!((kept().folder, kept().last, kept().takes), (folder.clone(), Some(info.last_backup), info.takes), "what the Backups tab says");

    // Another folder has none in it yet, and that's what's said of it, though one's been made since Pyr started (it isn't "away", and the first one is due there at once); and back in the first one it's there.
    let other = temp_dir("other");
    e.set_backup_dir(Some(other.clone()));
    wait_for("a look at the other folder", 10, || kept().folder.starts_with(&other)).await;
    assert_eq!((kept().last, kept().away, status().last_ok), (None, false, Some(info.last_backup)));
    e.set_backup_dir(Some(backups.clone()));
    wait_for("a look at the first folder", 10, || kept().folder == folder && kept().last == Some(info.last_backup)).await;

    // The drive's full: nothing in the folder is any different after, and it's said once, in words.
    ROOM_LEFT.store(90 << 20, Ordering::Relaxed);
    says("the second evening").await;
    for _ in 0..2 {
        // (The last try's word put away: what's waited for is this one's.)
        e.shared.state.write().backups.get_mut(&key).unwrap().error = None;
        e.backup_now(&key);
        wait_for("that it went wrong", 30, || !status().running && status().error.is_some() && !up().is_empty()).await;
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    assert!(all(&folder) == was, "something in the last whole backup was touched");
    let said = up();
    assert_eq!(said.len(), 1, "{:?}", said.iter().map(|t| &t.text).collect::<Vec<_>>());
    let t = &said[0];
    assert_eq!((t.title, t.report, t.about.as_deref()), (Some("No room for a backup"), false, Some(format!("backup:{key}").as_str())));
    assert!(t.text.starts_with("Ember Hall wasn't backed up: a backup needs about 210 MB free on ") && t.text.contains(", and there's 90 MB. The last backup, from "), "{}", t.text);
    assert!(t.text.ends_with(" is safe. Pyr tries again every few minutes.") && !t.text.contains("os error"), "{}", t.text);
    assert_eq!(status().last_ok, Some(info.last_backup));

    // There's room again: the next one works, has what was said meanwhile, and takes what was said of it away.
    ROOM_LEFT.store(u64::MAX, Ordering::Relaxed);
    e.backup_now(&key);
    wait_for("a backup again", 30, || !status().running && status().last_ok.is_some_and(|t| t > info.last_backup)).await;
    assert!(up().is_empty(), "{:?}", up().iter().map(|t| &t.text).collect::<Vec<_>>());
    assert_eq!((status().error, status().said), (None, None));
    let now = std::fs::read(folder.join("database/latest.db")).unwrap();
    assert!(now.starts_with(b"SQLite format 3\0") && now != was.iter().find(|f| f.0 == "database/latest.db").unwrap().1);

    // Room for one more and not for the next one after it: it's whole all the same, and kept by its time too (the same file, under another name).
    let size = now.len() as u64;
    ROOM_LEFT.store((200 << 20) + size + size / 2, Ordering::Relaxed);
    let before = status().last_ok.unwrap();
    says("the third evening").await;
    e.backup_now(&key);
    wait_for("one with little room", 30, || !status().running && status().last_ok.is_some_and(|t| t > before)).await;
    assert!(up().is_empty());
    let newest = std::fs::read(folder.join("database/latest.db")).unwrap();
    let copies: Vec<_> = std::fs::read_dir(folder.join("database")).unwrap().flatten().filter(|e| e.file_name() != "latest.db").collect();
    let by_time = copies.iter().find(|e| std::fs::read(e.path()).unwrap() == newest).expect("the newest is kept by its time");
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        assert_eq!(by_time.metadata().unwrap().ino(), std::fs::metadata(folder.join("database/latest.db")).unwrap().ino(), "it took the room the next one needs");
    }
    let _ = by_time;
    assert!(copies.iter().all(|e| e.path().extension().is_some_and(|x| x == "db")), "nothing's left over");

    // The folder's on a drive that's away: it's said in words, it isn't sent in as a bug, and it isn't said that there's no backup. Once it's back all's as it was.
    ROOM_LEFT.store(u64::MAX, Ordering::Relaxed);
    let last = status().last_ok;
    let gone = other.join("a file, not a folder");
    std::fs::write(&gone, b"").unwrap();
    e.set_backup_dir(Some(gone.join("backups")));
    wait_for("a look at the folder that's away", 10, || kept().away).await;
    e.backup_now(&key);
    wait_for("that it's away", 30, || !status().running && up().len() == 1).await;
    let t = up().remove(0);
    assert!(t.text.starts_with("Couldn't back up Ember Hall: the folder backups go to isn't there right now (") && !t.text.contains("is safe") && !t.report, "{}", t.text);
    e.set_backup_dir(Some(backups.clone()));
    wait_for("it's back", 10, || !kept().away && kept().last == last).await;
    e.backup_now(&key);
    wait_for("one more, now that it's back", 30, || !status().running && status().last_ok > last && up().is_empty()).await;

    // It's gone wrong again, and then I leave that server: what was said of its backups goes with it.
    ROOM_LEFT.store(90 << 20, Ordering::Relaxed);
    e.backup_now(&key);
    wait_for("that it went wrong again", 30, || !status().running && up().len() == 1).await;
    e.remove_server(&key);
    assert!(up().is_empty() && !e.state().backups.contains_key(&key), "it outlived its server");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(up().is_empty() && !e.state().backups.contains_key(&key), "it came back");
    ROOM_LEFT.store(u64::MAX, Ordering::Relaxed);
    e.shutdown();
    server.shutdown().await;
}
