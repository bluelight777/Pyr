//! A film sent in a direct message, played where it was sent (0.16.25, Blue: "make it so I can see the
//! .mp4"): two headless clients and a real server. Its size comes with the message; nothing's fetched till
//! it's opened; opened, its first picture's there; played, its pictures come one after another to its end;
//! and it's still a file, saved byte for byte.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pyr_engine::clip::{State, is_film};
use pyr_engine::state::ConnStatus;
use pyr_engine::{Engine, EngineOptions};

fn temp_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("pyr-films-{}-{}", name, pyr_proto::now_ms()));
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
async fn a_film_sent_in_a_direct_message_plays_there() {
    let server = pyr_server::start(pyr_server::ServerConfig {
        data_dir: temp_dir("server"),
        bind: "127.0.0.1:0".parse().unwrap(),
        public_host: Some("127.0.0.1".into()),
        name: Some("Film Camp".into()),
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

    // Sent: a phone's film, held upright, and one that only says it's a film.
    let films = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/media");
    let real = std::fs::read(films.join("turned.mp4")).unwrap();
    let not = temp_dir("not").join("holiday.mp4");
    std::fs::write(&not, b"this was never a film").unwrap();
    a.send_dm_file(&key, dm, films.join("turned.mp4")).unwrap();
    let got = |name: &str| b.state().servers[0].logs.get(&dm).and_then(|l| l.messages.iter().flat_map(|m| m.attachments.iter()).find(|x| x.name == name).cloned());
    wait_for("the film", 20, || got("turned.mp4").is_some()).await;
    let film = got("turned.mp4").unwrap();
    assert_eq!((film.width, film.height, film.parts, film.size), (180, 320, 1, real.len() as u64), "its size as it's shown came with it");
    a.send_dm_file(&key, dm, not).unwrap();
    wait_for("the other", 20, || got("holiday.mp4").is_some()).await;

    // Opened: its first picture, small enough for its card.
    let sent = b.open_film(&key, &film.id).unwrap();
    assert!(b.video_frame(sent.key).is_none() && sent.parts.done() == 0.0, "nothing till it's wanted");
    let found: Arc<Mutex<Option<_>>> = Default::default();
    let f = found.clone();
    b.peek_film(&sent, move |r| *f.lock().unwrap() = Some(r));
    wait_for("its first picture", 20, || found.lock().unwrap().is_some()).await;
    let opened = found.lock().unwrap().take().unwrap().expect("it opens");
    let first = b.video_frame(sent.key).expect("its picture's up");
    assert_eq!((first.width, first.height), (320, 180), "as it's stored: its card turns it");

    // Played: one picture after another, to its end. (And saved while it is.)
    let p = b.play_film(&sent, opened, 0, 0.0);
    let to = temp_dir("saved").join("turned.mp4");
    b.save_dm_file(&key, &film.id, to.clone()).unwrap();
    let mut shown = std::collections::BTreeSet::new();
    let t = Instant::now();
    while p.seen().state != State::Over {
        assert!(!matches!(p.seen().state, State::Failed(_)), "{:?}", p.seen());
        assert!(t.elapsed() < Duration::from_secs(20), "{:?}", p.seen());
        shown.extend(b.video_frame(sent.key).map(|f| f.generation));
        tokio::time::sleep(Duration::from_millis(4)).await;
    }
    assert!(shown.len() > 40, "{} of its 60 pictures were seen", shown.len());
    drop(p);
    b.film_stopped(&sent);

    // It's a file all the same: saved, it's what was sent.
    wait_for("it saved", 20, || b.state().servers[0].dm_saves.get(&film.id).is_some_and(|d| d.finished)).await;
    assert_eq!(std::fs::read(&to).unwrap(), real);

    // The one that isn't a film says so, and nothing else happens.
    let not = got("holiday.mp4").unwrap();
    assert!(is_film(&not.name) && (not.width, not.height) == (0, 0));
    let sent2 = b.open_film(&key, &not.id).unwrap();
    let f = found.clone();
    b.peek_film(&sent2, move |r| *f.lock().unwrap() = Some(r));
    wait_for("why not", 20, || found.lock().unwrap().is_some()).await;
    let why = found.lock().unwrap().take().unwrap().expect_err("it isn't one");
    assert!(why.words().contains("isn't an MP4"), "{}", why.words());

    // Let go of, its picture goes too.
    let gone = sent.key;
    drop(sent);
    assert!(b.video_frame(gone).is_none());
}
