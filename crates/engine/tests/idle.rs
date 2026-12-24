//! Idle, like Discord: a Pyr that's idle shows its person with a moon on everyone else's
//! Pyr; while they're on another Pyr that isn't idle, they show as online; coming back
//! shows at once.

use std::time::{Duration, Instant};

use pyr_engine::state::ConnStatus;
use pyr_engine::{Engine, EngineOptions};

fn temp_dir(name: &str) -> std::path::PathBuf {
    // (Tests run side by side: each folder its own, even made in the same millisecond.)
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("pyr-idle-{}-{}-{n}", name, pyr_proto::now_ms()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A Pyr named `name`; with `same_as`, one that's the same person (their identity copied,
/// like Pyr on a second PC).
fn client(name: &str, same_as: Option<&std::path::Path>) -> (Engine, std::path::PathBuf) {
    let dir = temp_dir(name);
    let cfg = pyr_engine::config::Config { display_name: name.to_string(), ..Default::default() };
    pyr_engine::config::save_config(&dir, &cfg).unwrap();
    if let Some(other) = same_as {
        std::fs::copy(other.join("identity.key"), dir.join("identity.key")).unwrap();
    }
    let e = Engine::start(EngineOptions { config_dir: Some(dir.clone()), push_to_talk: false, ..Default::default() }).unwrap();
    (e, dir)
}

async fn wait_for(what: &str, secs: u64, mut cond: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < deadline {
        if cond() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("timed out waiting for: {what}");
}

fn connected(e: &Engine) -> bool {
    e.state().servers.first().is_some_and(|s| s.status == ConnStatus::Connected)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn idle_shows_as_a_moon_on_everyone_elses_pyr() {
    let server = pyr_server::start(pyr_server::ServerConfig {
        data_dir: temp_dir("server"),
        bind: "127.0.0.1:0".parse().unwrap(),
        public_host: Some("127.0.0.1".into()),
        name: Some("Night Camp".into()),
    })
    .await
    .unwrap();
    let (a, a_dir) = client("Alice", None);
    let (b, _) = client("Bob", None);
    a.add_server(&server.owner_link().unwrap()).unwrap();
    wait_for("alice", 10, || connected(&a)).await;
    b.add_server(&server.invite_link()).unwrap();
    wait_for("bob", 10, || connected(&b)).await;
    wait_for("everyone known", 5, || b.state().servers[0].members.len() == 2).await;
    let ua = a.state().my_uid.clone();
    let alice_on_bobs = || b.state().servers[0].members.get(&ua).map(|m| (m.online, m.idle));
    assert_eq!(alice_on_bobs(), Some((true, false)), "online, not idle, to start with");
    assert!(!a.state().my_idle);

    // Alice says she's idle: Bob sees the moon, and it's remembered.
    a.set_idle_by_hand(true);
    wait_for("bob sees alice idle", 10, || alice_on_bobs() == Some((true, true))).await;
    assert!(a.state().my_idle);
    assert!(a.settings_saved());
    let saved = std::fs::read_to_string(a_dir.join("config.json")).unwrap();
    assert!(saved.contains("\"idle_by_hand\": true"), "{saved}");

    // Alice on a second PC, not idle there: she's online again for everyone.
    let (a2, _) = client("Alice", Some(&a_dir));
    a2.add_server(&server.invite_link()).unwrap();
    wait_for("alice's second pc", 10, || connected(&a2)).await;
    assert_eq!(a2.state().my_uid, ua, "the same person");
    wait_for("online while one of her pcs isn't idle", 10, || alice_on_bobs() == Some((true, false))).await;
    // Idle there too: idle everywhere, so idle.
    a2.set_idle_by_hand(true);
    wait_for("idle on both", 10, || alice_on_bobs() == Some((true, true))).await;
    // Back on the first PC.
    a.set_idle_by_hand(false);
    wait_for("back", 10, || alice_on_bobs() == Some((true, false))).await;
    assert!(!a.state().my_idle);
    // The PC that's in use goes away: the one left is idle, so she is.
    a.shutdown();
    wait_for("idle again, with only the idle pc left", 15, || alice_on_bobs() == Some((true, true))).await;
    a2.shutdown();
    wait_for("offline", 15, || alice_on_bobs().is_some_and(|(online, _)| !online)).await;
    assert_eq!(alice_on_bobs(), Some((false, false)), "offline isn't idle");
    b.shutdown();
    server.shutdown().await;
}

/// Do Not Disturb, like Discord's: Bob sees Alice's red dot while she says so on a Pyr of
/// hers, it's remembered, and it goes when she turns it off (or the Pyr that said so leaves).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn do_not_disturb_shows_to_everyone() {
    let server = pyr_server::start(pyr_server::ServerConfig {
        data_dir: temp_dir("server-dnd"),
        bind: "127.0.0.1:0".parse().unwrap(),
        public_host: Some("127.0.0.1".into()),
        name: Some("Quiet Camp".into()),
    })
    .await
    .unwrap();
    let (a, a_dir) = client("Alice", None);
    let (b, _) = client("Bob", None);
    a.add_server(&server.owner_link().unwrap()).unwrap();
    wait_for("alice", 10, || connected(&a)).await;
    b.add_server(&server.invite_link()).unwrap();
    wait_for("bob", 10, || connected(&b)).await;
    wait_for("everyone known", 5, || b.state().servers[0].members.len() == 2).await;
    let ua = a.state().my_uid.clone();
    let alice_dnd = || b.state().servers[0].members.get(&ua).map(|m| m.dnd);
    assert_eq!(alice_dnd(), Some(false));

    a.set_dnd(true);
    wait_for("bob sees alice's do not disturb", 10, || alice_dnd() == Some(true)).await;
    assert!(a.settings_saved());
    let saved = std::fs::read_to_string(a_dir.join("config.json")).unwrap();
    assert!(saved.contains("\"dnd\": true"), "{saved}");
    // Her second PC hasn't said so: she still is (it's said somewhere).
    let (a2, _) = client("Alice", Some(&a_dir));
    a2.add_server(&server.invite_link()).unwrap();
    wait_for("alice's second pc", 10, || connected(&a2)).await;
    tokio::time::sleep(Duration::from_millis(800)).await;
    assert_eq!(alice_dnd(), Some(true));
    // The PC that said so goes: no longer.
    a.shutdown();
    wait_for("not after the pc that said so left", 15, || alice_dnd() == Some(false)).await;
    // Said on the other one, and turned off again.
    a2.set_dnd(true);
    wait_for("on again", 10, || alice_dnd() == Some(true)).await;
    a2.set_dnd(false);
    wait_for("off", 10, || alice_dnd() == Some(false)).await;
    a2.shutdown();
    b.shutdown();
    server.shutdown().await;
}

/// Invisible, like Discord's: Bob sees Alice as offline while a Pyr of hers says so, not even
/// for a moment as her Pyr connects again (its login says so); no green dot in between when she
/// goes from Do Not Disturb to Invisible and back; and she shows again once she's Online.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn invisible_shows_as_offline_to_everyone() {
    use pyr_engine::idle::Status;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    let server = pyr_server::start(pyr_server::ServerConfig {
        data_dir: temp_dir("server-invisible"),
        bind: "127.0.0.1:0".parse().unwrap(),
        public_host: Some("127.0.0.1".into()),
        name: Some("Hidden Camp".into()),
    })
    .await
    .unwrap();
    let (a, a_dir) = client("Alice", None);
    let (b, _) = client("Bob", None);
    a.add_server(&server.owner_link().unwrap()).unwrap();
    wait_for("alice", 10, || connected(&a)).await;
    b.add_server(&server.invite_link()).unwrap();
    wait_for("bob", 10, || connected(&b)).await;
    wait_for("everyone known", 5, || b.state().servers[0].members.len() == 2).await;
    let ua = a.state().my_uid.clone();
    // How Bob sees Alice: (online, idle, Do Not Disturb).
    let shown = {
        let (shared, ua) = (b.shared.clone(), ua.clone());
        move || shared.state.read().servers.first().and_then(|s| s.members.get(&ua)).map(|m| (m.online, m.idle, m.dnd))
    };
    // Everything Bob sees of her, as it changes (looked at every 100 µs), until it's stopped.
    let watch = |shown: Box<dyn Fn() -> Option<(bool, bool, bool)> + Send>| {
        let stop = Arc::new(AtomicBool::new(false));
        let seen = {
            let stop = stop.clone();
            std::thread::spawn(move || {
                let mut seen = vec![shown()];
                while !stop.load(Ordering::Relaxed) {
                    let now = shown();
                    if seen.last() != Some(&now) {
                        seen.push(now);
                    }
                    std::thread::sleep(Duration::from_micros(100));
                }
                seen
            })
        };
        move || {
            stop.store(true, Ordering::Relaxed);
            seen.join().unwrap()
        }
    };
    assert_eq!(shown(), Some((true, false, false)));

    // Do Not Disturb, then Invisible: from the red dot straight to offline.
    a.set_status(Status::Dnd);
    wait_for("bob sees alice's do not disturb", 10, || shown() == Some((true, false, true))).await;
    let stop = watch(Box::new(shown.clone()));
    a.set_status(Status::Invisible);
    wait_for("bob sees alice offline", 10, || shown() == Some((false, false, false))).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(stop(), vec![Some((true, false, true)), Some((false, false, false))], "nothing in between");
    assert_eq!(a.status(), Status::Invisible);
    assert!(a.settings_saved());
    let saved = std::fs::read_to_string(a_dir.join("config.json")).unwrap();
    assert!(saved.contains("\"invisible\": true") && saved.contains("\"dnd\": false"), "{saved}");
    // (Still connected: she can do everything.)
    assert!(connected(&a));

    // Her Pyr starts again, invisible from its first moment: Bob never sees her online.
    a.shutdown();
    tokio::time::sleep(Duration::from_millis(500)).await;
    let stop = watch(Box::new(shown.clone()));
    let a2 = Engine::start(EngineOptions { config_dir: Some(a_dir.clone()), push_to_talk: false, ..Default::default() }).unwrap();
    wait_for("alice again", 10, || connected(&a2)).await;
    assert_eq!(a2.status(), Status::Invisible, "remembered");
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(stop(), vec![Some((false, false, false))], "never online while she connected");

    // Back from Invisible to Do Not Disturb: the red dot, no green one before it.
    let stop = watch(Box::new(shown.clone()));
    a2.set_status(Status::Dnd);
    wait_for("do not disturb again", 10, || shown() == Some((true, false, true))).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(stop(), vec![Some((false, false, false)), Some((true, false, true))], "nothing in between");

    // Online: seen as before.
    a2.set_status(Status::Online);
    wait_for("online", 10, || shown() == Some((true, false, false))).await;
    assert!(a2.settings_saved());
    let saved = std::fs::read_to_string(a_dir.join("config.json")).unwrap();
    assert!(saved.contains("\"invisible\": false") && saved.contains("\"dnd\": false") && saved.contains("\"idle_by_hand\": false"), "{saved}");
    a2.shutdown();
    b.shutdown();
    server.shutdown().await;
}
