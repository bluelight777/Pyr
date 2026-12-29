//! Whiteboards, end to end (0.17.3): a real server and headless clients in a call. What one draws on anyone's board
//! is on it for everyone, a picture too; whoever comes later gets all of it; a locked one is only its owner's to
//! draw on; whoever a moderator has muted can't draw; it's known whose Pyr has them; and whoever leaves takes theirs
//! along, with nothing of it left when they come back.

use std::sync::Arc;
use std::time::{Duration, Instant};

use pyr_engine::audio::{AudioInput, AudioOutput};
use pyr_engine::config::Settings;
use pyr_engine::state::ConnStatus;
use pyr_engine::whiteboard::Do;
use pyr_engine::{Engine, EngineOptions};
use pyr_proto::control::{ChannelKind, SessionId};
use pyr_proto::whiteboard::{Body, Id};

fn temp_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("pyr-board-{}-{}", name, pyr_proto::now_ms()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn person(name: &str) -> Engine {
    let dir = temp_dir(name);
    let cfg = pyr_engine::config::Config { display_name: name.to_string(), ..Default::default() };
    pyr_engine::config::save_config(&dir, &cfg).unwrap();
    let factory = |_s: &Settings| {
        let input = AudioInput::Synthetic(Box::new(|buf: &mut [f32]| buf.fill(0.0)));
        let output = AudioOutput::Synthetic(Box::new(|_: &[f32]| {}));
        (input, output)
    };
    Engine::start(EngineOptions { config_dir: Some(dir), audio: Some(Box::new(factory)), push_to_talk: false, ..Default::default() }).unwrap()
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

fn me(e: &Engine) -> SessionId {
    e.state().call.as_ref().unwrap().session
}

/// What's on `whose` board as `e` has it: each thing, how many points it has, and where it is.
fn on(e: &Engine, whose: SessionId) -> Vec<(Id, usize, (f32, f32), Body)> {
    e.board(whose, |b| b.items().iter().map(|k| (k.item.id, k.item.points(), k.item.at, k.item.body.clone())).collect()).unwrap_or_default()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_in_a_call_has_a_board() {
    let server = pyr_server::start(pyr_server::ServerConfig {
        data_dir: temp_dir("server"),
        bind: "127.0.0.1:0".parse().unwrap(),
        public_host: Some("127.0.0.1".into()),
        name: Some("Campfire".into()),
    })
    .await
    .unwrap();
    let (maanix, gonz, mag) = (person("Maanix"), person("Gonz"), person("Mag"));
    let everyone = [&maanix, &gonz, &mag];
    maanix.add_server(&server.owner_link().unwrap()).unwrap();
    wait_for("the first connected", 10, || maanix.state().servers.first().is_some_and(|s| s.status == ConnStatus::Connected)).await;
    for e in &everyone[1..] {
        e.add_server(&server.invite_link()).unwrap();
        wait_for("connected", 10, || e.state().servers.first().is_some_and(|s| s.status == ConnStatus::Connected)).await;
    }
    let key = maanix.state().servers[0].key.clone();
    let lounge = maanix.state().servers[0].channels.iter().find(|c| c.kind == ChannelKind::Voice).unwrap().id;
    for e in [&maanix, &gonz] {
        e.join_voice(&key, lounge);
        wait_for("in the call", 10, || e.state().call.is_some()).await;
    }
    wait_for("keyed", 10, || [&maanix, &gonz].iter().all(|e| e.state().call.as_ref().is_some_and(|c| c.e2ee_ready)) && gonz.state().servers[0].voice.len() == 2 && maanix.state().servers[0].voice.len() == 2).await;
    let (m, g) = (me(&maanix), me(&gonz));

    // Gonz draws a line on Maanix's, a bit at a time; Maanix writes on it.
    let line = gonz.board_id(g);
    let body = Body::Line { rgb: [255, 0, 0], size: 90, points: vec![(0.1, 0.1)] };
    gonz.board_do(m, vec![Do::Step, Do::Put { id: line, at: (0.0, 0.0), k: 1.0, body }]);
    for i in 1..=900 {
        gonz.board_do(m, vec![Do::More { id: line, points: vec![(0.1 + i as f32 / 2000.0, 0.5)] }]);
        if i % 30 == 0 {
            tokio::time::sleep(Duration::from_millis(8)).await;
        }
    }
    let said = maanix.board_id(m);
    maanix.board_do(m, vec![Do::Step, Do::Put { id: said, at: (0.2, 0.2), k: 1.0, body: Body::Words { rgb: [0; 3], size: 90, text: "Look".into() } }]);
    wait_for("both have both", 10, || [&maanix, &gonz].iter().all(|e| on(e, m).len() == 2 && on(e, m).iter().any(|i| i.1 == 901))).await;
    assert_eq!(on(&maanix, m), on(&gonz, m));
    assert!(on(&maanix, g).is_empty() && on(&gonz, g).is_empty(), "only on the one it was drawn on");

    // A picture, whole at the other end.
    let bytes: Arc<Vec<u8>> = Arc::new((0..150_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect());
    let pic = gonz.board_id(g);
    gonz.board_do(m, vec![Do::Step, Do::Picture { id: pic, bytes: bytes.clone(), at: (0.5, 0.5), wide: 0.3, aspect: 1.5 }]);
    let has = |e: &Engine| on(e, m).iter().find_map(|i| if let Body::Picture { pic, .. } = &i.3 { e.board_picture(*pic).ok() } else { None });
    let t = Instant::now();
    wait_for("the picture", 15, || has(&maanix).is_some()).await;
    println!("a picture of {} KB came in {:?}", bytes.len() / 1024, t.elapsed());
    assert_eq!(has(&maanix).unwrap(), bytes);

    // Mag comes later, and gets all of it.
    mag.join_voice(&key, lounge);
    let t = Instant::now();
    wait_for("in the call", 10, || mag.state().call.is_some()).await;
    wait_for("all of it", 20, || on(&mag, m).len() == 3).await;
    println!("whoever came had the board after {:?}", t.elapsed());
    assert_eq!(on(&mag, m), on(&maanix, m));
    wait_for("its picture too", 25, || has(&mag).is_some()).await;
    println!("and its picture after {:?}", t.elapsed());
    assert_eq!(has(&mag).unwrap(), bytes);

    // Everyone's Pyr has whiteboards, and everyone's knows it, with most of them empty.
    let known = |e: &Engine| everyone.iter().filter(|o| me(o) != me(e)).all(|o| e.board_known(me(o)));
    wait_for("known to everyone", 10, || everyone.iter().all(|e| known(e))).await;
    assert!(everyone.iter().all(|e| e.boards_unseen().is_empty()));

    // Moved by one, taken back by them; erased by another.
    mag.board_do(m, vec![Do::Step, Do::Place(vec![(said, (0.7, 0.1), 2.0)])]);
    wait_for("moved for everyone", 10, || everyone.iter().all(|e| on(e, m).iter().any(|i| i.0 == said && i.2 == (0.7, 0.1)))).await;
    mag.board_do(m, vec![Do::Undo]);
    wait_for("back for everyone", 10, || everyone.iter().all(|e| on(e, m).iter().any(|i| i.0 == said && i.2 == (0.2, 0.2)))).await;
    gonz.board_do(m, vec![Do::Step, Do::Remove(vec![said])]);
    wait_for("gone for everyone", 10, || everyone.iter().all(|e| on(e, m).len() == 2)).await;

    // Muted by a moderator, Gonz can't draw (nor on their own), till they may talk again.
    let dot = |id| Do::Put { id, at: (0.0, 0.0), k: 1.0, body: Body::Line { rgb: [0; 3], size: 9, points: vec![(0.5, 0.5)] } };
    let who = gonz.state().my_uid.clone();
    let muted = |e: &Engine| e.state().servers[0].voice.get(&g).is_some_and(|p| p.server_mute);
    maanix.server_mute(&key, &who, true);
    wait_for("muted", 10, || everyone.iter().all(|e| muted(e))).await;
    let quiet = gonz.board_id(g);
    gonz.board_do(m, vec![dot(quiet)]);
    gonz.board_do(g, vec![dot(quiet)]);
    maanix.server_mute(&key, &who, false);
    wait_for("unmuted", 10, || everyone.iter().all(|e| !muted(e))).await;
    let heard = gonz.board_id(g);
    gonz.board_do(m, vec![dot(heard)]);
    wait_for("it's on it for everyone", 10, || everyone.iter().all(|e| on(e, m).iter().any(|i| i.0 == heard))).await;
    assert!(everyone.iter().all(|e| !on(e, m).iter().any(|i| i.0 == quiet) && on(e, g).is_empty()));
    gonz.board_do(m, vec![Do::Remove(vec![heard])]);
    wait_for("two again", 10, || everyone.iter().all(|e| on(e, m).len() == 2)).await;

    // Locked: only Maanix draws on it now.
    maanix.board_do(m, vec![Do::Open(false)]);
    wait_for("locked for everyone", 10, || everyone.iter().all(|e| e.board(m, |b| !b.open()) == Some(true))).await;
    let more = mag.board_id(me(&mag));
    mag.board_do(m, vec![dot(more)]);
    maanix.board_do(m, vec![dot(maanix.board_id(m))]);
    wait_for("the owner's is on it", 10, || everyone.iter().all(|e| on(e, m).len() == 3)).await;
    assert!(everyone.iter().all(|e| !on(e, m).iter().any(|i| i.0 == more)));

    // Mag has something on their own; Maanix leaves, and theirs goes with them.
    let mg = me(&mag);
    mag.board_do(mg, vec![dot(mag.board_id(mg))]);
    wait_for("on Mag's", 10, || on(&gonz, mg).len() == 1).await;
    maanix.leave_voice();
    wait_for("gone with them", 10, || [&gonz, &mag].iter().all(|e| e.board(m, |_| ()).is_none())).await;
    assert_eq!((on(&gonz, mg).len(), maanix.board(m, |_| ()).is_none()), (1, true));
    maanix.join_voice(&key, lounge);
    wait_for("back", 10, || maanix.state().call.is_some()).await;
    let m = me(&maanix);
    wait_for("Mag's, for whoever comes back", 20, || on(&maanix, mg).len() == 1).await;
    assert!(everyone.iter().all(|e| on(e, m).is_empty()), "a clean one");
    for e in everyone {
        e.shutdown();
    }
}
