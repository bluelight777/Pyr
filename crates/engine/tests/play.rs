//! Playing together, end to end (0.17.0): a real server and headless clients in a call. Those who have the same app open find
//! each other, whoever came first, and come to the same host; what the app says gets to the others' in order, or to one of them
//! alone, and to nobody who hasn't it open, or has another version of it. Whoever closes it, leaves the call, is blocked or is in
//! another channel is out of it.

use std::time::{Duration, Instant};

use pyr_engine::audio::{AudioInput, AudioOutput};
use pyr_engine::config::Settings;
use pyr_engine::play::Player;
use pyr_engine::state::ConnStatus;
use pyr_engine::{Engine, EngineOptions};
use pyr_proto::control::{ChannelKind, PLAY_FEATURE};

fn temp_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("pyr-play-{}-{}", name, pyr_proto::now_ms()));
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

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_app_is_played_by_those_who_have_it_open() {
    let server = pyr_server::start(pyr_server::ServerConfig {
        data_dir: temp_dir("server"),
        bind: "127.0.0.1:0".parse().unwrap(),
        public_host: Some("127.0.0.1".into()),
        name: Some("Campfire".into()),
    })
    .await
    .unwrap();
    let (maanix, gonz, mag, nobody) = (person("Maanix"), person("Gonz"), person("Mag"), person("Nobody"));
    let everyone = [&maanix, &gonz, &mag, &nobody];
    maanix.add_server(&server.owner_link().unwrap()).unwrap();
    wait_for("the first connected", 10, || maanix.state().servers.first().is_some_and(|s| s.status == ConnStatus::Connected)).await;
    for e in &everyone[1..] {
        e.add_server(&server.invite_link()).unwrap();
        wait_for("connected", 10, || e.state().servers.first().is_some_and(|s| s.status == ConnStatus::Connected)).await;
    }
    let key = maanix.state().servers[0].key.clone();
    assert!(maanix.state().servers[0].has(PLAY_FEATURE));
    let uid = |e: &Engine| e.state().my_uid.clone();
    let app = "trivia-night@1.0";
    let names = |e: &Engine| -> Vec<(String, bool)> { e.players(app).into_iter().map(|p: Player| (e.state().servers[0].member_name(&p.uid), p.host)).collect() };
    let is = |e: &Engine, want: &[(&str, bool)]| names(e).iter().map(|(n, h)| (n.as_str(), *h)).eq(want.iter().copied());

    // On my own, in no call: me, and what I say goes nowhere.
    maanix.play_open(app, true);
    assert!(is(&maanix, &[("Maanix", true)]));
    maanix.play_say(app, "1", None);
    let lounge = maanix.state().servers[0].channels.iter().find(|c| c.kind == ChannelKind::Voice).unwrap().id;
    for e in everyone {
        e.join_voice(&key, lounge);
        wait_for("in the call", 10, || e.state().call.is_some()).await;
    }
    wait_for("everyone keyed", 10, || everyone.iter().all(|e| e.state().call.as_ref().is_some_and(|c| c.e2ee_ready)) && maanix.state().servers[0].voice.len() == 4).await;

    // The next to open it finds the one who has it open, and is found; the one who's had it longest is the host for both.
    tokio::time::sleep(Duration::from_millis(30)).await;
    gonz.play_open(app, true);
    wait_for("two in it", 10, || is(&maanix, &[("Maanix", true), ("Gonz", false)]) && is(&gonz, &[("Gonz", false), ("Maanix", true)])).await;
    assert!(names(&mag).is_empty(), "nobody's in an app that isn't open here");
    wait_for("the others can see it's open", 10, || nobody.playing().iter().filter(|(_, a)| a == app).count() == 2).await;

    // What it says is heard, in order, by those in it.
    for i in 0..50 {
        gonz.play_say(app, &i.to_string(), None);
    }
    let mut came = Vec::new();
    wait_for("all of it", 10, || {
        came.extend(maanix.play_heard(app));
        came.len() == 50
    })
    .await;
    let by = gonz.state().call.as_ref().unwrap().session;
    assert!(came.iter().enumerate().all(|(i, (from, d))| *from == by && *d == i.to_string()), "{came:?}");
    assert!(gonz.play_heard(app).is_empty(), "nobody hears themselves");

    // Another version of it isn't the same app.
    mag.play_open("trivia-night@2.0", true);
    wait_for("another version seen", 10, || maanix.playing().iter().any(|(_, a)| a == "trivia-night@2.0")).await;
    assert_eq!(names(&maanix).len(), 2);
    mag.play_open("trivia-night@2.0", false);
    mag.play_open(app, true);
    wait_for("three in it", 10, || everyone[..3].iter().all(|e| names(e).len() == 3 && names(e).iter().filter(|n| n.1).all(|n| n.0 == "Maanix"))).await;

    // To one of them: the other hears nothing of it.
    maanix.play_say(app, "for mag", Some(&uid(&mag)));
    maanix.play_say(app, "for all", None);
    let (mut a, mut b) = (Vec::new(), Vec::new());
    wait_for("both heard", 10, || {
        a.extend(mag.play_heard(app).into_iter().map(|c| c.1));
        b.extend(gonz.play_heard(app).into_iter().map(|c| c.1));
        a.len() == 2 && b.len() == 1
    })
    .await;
    assert_eq!((a.as_slice(), b.as_slice()), (&["for mag".to_string(), "for all".to_string()][..], &["for all".to_string()][..]));
    // (The most it may say at once, and more than that.)
    maanix.play_say(app, &"x".repeat(5000), None);
    maanix.play_say(app, &"y".repeat(4096), None);
    let mut c = Vec::new();
    wait_for("the longest", 10, || {
        c.extend(gonz.play_heard(app));
        !c.is_empty()
    })
    .await;
    assert!(c.len() == 1 && c[0].1.starts_with('y') && c[0].1.len() == 4096);

    // The host closes it: the next one is it, for everyone.
    maanix.play_open(app, false);
    wait_for("the next host", 10, || is(&gonz, &[("Gonz", true), ("Mag", false)]) && is(&mag, &[("Mag", false), ("Gonz", true)])).await;
    assert!(maanix.players(app).is_empty() && maanix.play_heard(app).is_empty());

    // Someone I've blocked isn't in it with me.
    mag.block(&uid(&gonz));
    wait_for("gone for the one who blocked them", 10, || names(&mag).len() == 1).await;
    mag.unblock(&uid(&gonz));
    wait_for("back", 40, || names(&mag).len() == 2).await;

    // And whoever leaves the call is out of it.
    gonz.leave_voice();
    wait_for("left", 10, || is(&mag, &[("Mag", true)]) && is(&gonz, &[("Gonz", true)])).await;
    // Coming back with it still open, they've had it open longer than whoever's playing: whoever's playing goes on being the host, for both.
    gonz.join_voice(&key, lounge);
    wait_for("back in the call", 10, || gonz.state().call.is_some()).await;
    wait_for("in it again", 20, || is(&mag, &[("Mag", true), ("Gonz", false)]) && is(&gonz, &[("Gonz", false), ("Mag", true)])).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(is(&mag, &[("Mag", true), ("Gonz", false)]) && is(&gonz, &[("Gonz", false), ("Mag", true)]), "and it stays so");
    for e in everyone {
        e.shutdown();
    }
}
