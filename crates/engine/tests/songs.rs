//! A song sent in a direct message, played where it was sent: two headless clients and a real server. It comes
//! when it's asked for; its length and bars are its own; it plays, goes elsewhere, waits where it's left, and
//! one that isn't a song says so.

use std::time::{Duration, Instant};

use pyr_engine::state::ConnStatus;
use pyr_engine::{Engine, EngineOptions};

fn temp_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("pyr-songs-{}-{}", name, pyr_proto::now_ms()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn client(name: &str) -> Engine {
    let dir = temp_dir(name);
    let cfg = pyr_engine::config::Config { display_name: name.to_string(), ..Default::default() };
    pyr_engine::config::save_config(&dir, &cfg).unwrap();
    Engine::start(EngineOptions { config_dir: Some(dir), push_to_talk: false, ..Default::default() }).unwrap()
}

async fn wait_for(what: &str, secs: u64, mut cond: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < deadline {
        if cond() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("timed out waiting for: {what}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_song_sent_in_a_direct_message_plays_there() {
    let server = pyr_server::start(pyr_server::ServerConfig {
        data_dir: temp_dir("server"),
        bind: "127.0.0.1:0".parse().unwrap(),
        public_host: Some("127.0.0.1".into()),
        name: Some("Song Camp".into()),
    })
    .await
    .unwrap();
    let (a, b) = (client("Alice"), client("Bob"));
    let connected = |e: &Engine| e.state().servers.first().is_some_and(|s| s.status == ConnStatus::Connected);
    a.add_server(&server.owner_link().unwrap()).unwrap();
    wait_for("alice connected", 10, || connected(&a)).await;
    b.add_server(&server.invite_link()).unwrap();
    wait_for("bob connected", 10, || connected(&b)).await;
    let key = a.state().servers[0].key.clone();
    let (alice_id, bob_id) = (a.state().my_uid.clone(), b.state().my_uid.clone());
    a.open_dm(&key, &bob_id);
    wait_for("dm opened", 10, || a.state().servers[0].dm_with(&bob_id).is_some()).await;
    let dm = a.state().servers[0].dm_with(&bob_id).unwrap().id;
    wait_for("bob sees the dm", 10, || b.state().servers[0].dm_with(&alice_id).is_some()).await;
    b.load_history(&key, dm, false);

    // Sent: two seconds of a tone, and one that only says it's a song.
    let dir = temp_dir("songs");
    let n = 88_200u32;
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + n * 2).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    for v in [16u32, 1 | 1 << 16, 44_100, 88_200, 2 | 16 << 16] {
        wav.extend_from_slice(&v.to_le_bytes());
    }
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(n * 2).to_le_bytes());
    wav.extend((0..n).flat_map(|i| (((i as f32 * 0.06).sin() * 12_000.0) as i16).to_le_bytes()));
    std::fs::write(dir.join("tone.wav"), wav).unwrap();
    std::fs::write(dir.join("not.mp3"), b"this was never a song").unwrap();
    let got = |name: &str| b.state().servers[0].logs.get(&dm).and_then(|l| l.messages.iter().flat_map(|m| m.attachments.iter()).find(|x| x.name == name).cloned());
    for name in ["tone.wav", "not.mp3"] {
        a.send_dm_file(&key, dm, dir.join(name)).unwrap();
        wait_for(name, 20, || got(name).is_some()).await;
    }
    let (song, not) = (got("tone.wav").unwrap(), got("not.mp3").unwrap());

    b.song_volume(0.0);
    assert!(b.song(&song.id).is_none(), "nothing till it's wanted");
    b.load_song(&key, &song, false);
    wait_for("the song", 20, || b.song(&song.id).is_some_and(|v| v.ready)).await;
    let v = b.song(&song.id).unwrap();
    assert!((v.length - 2.0).abs() < 0.05 && v.bars.len() == pyr_engine::songs::BARS && !v.playing, "{v:?}");

    // Played, stopped by something else, and played on from there to its end.
    let at = || b.song(&song.id).unwrap().at;
    b.toggle_song(&song.id);
    wait_for("it playing", 10, || at() > 0.3).await;
    b.quiet_songs();
    let left = at();
    assert!(!b.song(&song.id).unwrap().playing && left > 0.3);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(at(), left, "it waits where it was");
    b.seek_song(&song.id, 1.4);
    b.toggle_song(&song.id);
    assert!(at() >= 1.4);
    b.toggle_song(&song.id);
    assert!(!b.song(&song.id).unwrap().playing, "paused");
    b.toggle_song(&song.id);
    wait_for("its end", 10, || !b.song(&song.id).unwrap().playing).await;
    assert_eq!(at(), 0.0, "it starts over next time");

    // More of them near the window than are kept: none's let go of while it's there, or it'd be fetched again at once,
    // in place of another, for ever. Scrolled away from, they're down to two dozen.
    let near: Vec<String> = (0..27).map(|i| format!("n{i:02}.wav")).collect();
    for (i, name) in near.iter().enumerate() {
        std::fs::copy(dir.join("tone.wav"), dir.join(name)).unwrap();
        // (From both of them by turns, and not all at once: the server takes one and a half a second from each.)
        [&a, &b][i % 2].send_dm_file(&key, dm, dir.join(name)).unwrap();
        tokio::time::sleep(Duration::from_millis(350)).await;
    }
    wait_for("them all", 60, || near.iter().all(|n| got(n).is_some())).await;
    let near: Vec<_> = near.iter().map(|n| got(n).unwrap()).collect();
    let ready = |n: &pyr_proto::control::Attachment| b.song(&n.id).is_some_and(|v| v.ready);
    for n in &near {
        let began = Instant::now();
        near.iter().for_each(|n| b.song_near(&n.id));
        b.load_song(&key, n, false);
        b.songs_laid_out(began);
        wait_for(&n.name, 20, || ready(n)).await;
    }
    let began = Instant::now();
    near.iter().for_each(|n| b.song_near(&n.id));
    b.songs_laid_out(began);
    assert!(near.iter().all(ready), "all of them are kept");
    b.songs_laid_out(Instant::now());
    assert_eq!(near.iter().filter(|n| ready(n)).count(), 24);

    // Its message deleted while it plays: it stops, with nothing left to stop it with.
    let last = near.last().unwrap();
    b.toggle_song(&last.id);
    assert!(b.song(&last.id).unwrap().playing);
    let message = a.state().servers[0].logs[&dm].messages.iter().find(|m| m.attachments.iter().any(|x| x.id == last.id)).unwrap().id;
    a.delete_message(&key, message);
    wait_for("it to be gone", 10, || b.song(&last.id).is_none()).await;

    b.load_song(&key, &not, true);
    wait_for("why not", 20, || b.song(&not.id).is_some_and(|v| v.failed.is_some())).await;
    assert!(!b.song(&not.id).unwrap().playing);
}
