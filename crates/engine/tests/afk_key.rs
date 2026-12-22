//! AFK by the AFK key, end to end (0.16.22, Blue: "afk key. Feature to bind a key to flag you as
//! AFK so others have an indicator you walked away, when you come back, pressing any key or
//! mouseclick would take you out of AFK"): a real server and headless clients. The key makes me
//! AFK for everyone (and idle, for apps from before it); a press ends it for everyone, from
//! whichever of my PCs it was said on; Do Not Disturb and Idle set by hand are as they were; a
//! press right after it's set is that same press, not me back; and a server from before it is
//! told I'm idle meanwhile. (Finding the press anywhere on the PC: `afk`'s own tests.)

use std::sync::Arc;
use std::time::{Duration, Instant};

use pyr_engine::state::ConnStatus;
use pyr_engine::{Engine, EngineOptions};
use pyr_proto::control::{AFK_KEY_FEATURE, Member};

fn temp_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("pyr-afk-{}-{}", name, pyr_proto::now_ms()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// `identity`: another PC of the same person.
fn client(name: &str, identity: Option<&std::path::Path>) -> (Engine, std::path::PathBuf) {
    let dir = temp_dir(name);
    let cfg = pyr_engine::config::Config { display_name: name.to_string(), ..Default::default() };
    pyr_engine::config::save_config(&dir, &cfg).unwrap();
    if let Some(from) = identity {
        std::fs::copy(from.join("identity.key"), dir.join("identity.key")).unwrap();
    }
    let e = Engine::start(EngineOptions { config_dir: Some(dir.clone()), push_to_talk: false, repaint: Arc::new(|| {}), ..Default::default() }).unwrap();
    (e, dir)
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

fn online(e: &Engine) -> bool {
    e.state().servers.first().is_some_and(|s| s.status == ConnStatus::Connected)
}

fn seen(e: &Engine, uid: &str) -> Member {
    e.state().servers[0].members.get(uid).cloned().unwrap_or_default()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_afk_key_tells_everyone_and_a_press_takes_it_back() {
    let server = pyr_server::start(pyr_server::ServerConfig {
        data_dir: temp_dir("server"),
        bind: "127.0.0.1:0".parse().unwrap(),
        public_host: Some("127.0.0.1".into()),
        name: Some("Camp".into()),
    })
    .await
    .unwrap();
    let (host, _) = client("Host", None);
    host.add_server(&server.owner_link().unwrap()).unwrap();
    wait_for("the host online", 10, || online(&host)).await;
    let (me, my_dir) = client("Me", None);
    me.add_server(&server.invite_link()).unwrap();
    wait_for("me online", 10, || online(&me)).await;
    let uid = me.state().my_uid.clone();
    wait_for("the host sees me", 5, || seen(&host, &uid).online).await;
    assert!(host.state().servers[0].has(AFK_KEY_FEATURE));

    // ---- the key: AFK for everyone, and idle for apps that don't know it
    me.afk_key();
    assert!(me.is_afk(), "here at once");
    wait_for("the host sees AFK", 5, || seen(&host, &uid).afk && seen(&host, &uid).idle).await;
    // (Pyr's own window heard the same press: that isn't me back.)
    me.heard_in_window();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(me.is_afk() && seen(&host, &uid).afk, "the press that set it doesn't end it");
    // ---- a press: back, for everyone
    tokio::time::sleep(Duration::from_millis(300)).await;
    me.heard_in_window();
    assert!(!me.is_afk());
    wait_for("the host sees me back", 5, || !seen(&host, &uid).afk && !seen(&host, &uid).idle).await;
    // (The AFK key itself pressed on coming back: that press ends it, and isn't AFK again.)
    tokio::time::sleep(Duration::from_millis(500)).await;
    me.afk_key();
    wait_for("AFK again", 5, || seen(&host, &uid).afk).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    me.heard_in_window();
    me.afk_key();
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!me.is_afk() && !seen(&host, &uid).afk, "one press, one way");

    // ---- Do Not Disturb and Idle set by hand stay as they were through it
    let mut s = me.state().settings.clone();
    s.dnd = true;
    me.update_settings(s);
    wait_for("Do Not Disturb", 10, || seen(&host, &uid).dnd).await;
    me.afk_key();
    wait_for("AFK, and still Do Not Disturb", 5, || { let m = seen(&host, &uid); m.afk && m.dnd }).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    me.heard_in_window();
    wait_for("back, and still Do Not Disturb", 5, || { let m = seen(&host, &uid); !m.afk && m.dnd }).await;

    // ---- said on one PC, ended by a press on another of mine
    let (other, _) = client("Me", Some(&my_dir));
    other.add_server(&server.invite_link()).unwrap();
    wait_for("my other PC online", 10, || online(&other)).await;
    assert_eq!(other.state().my_uid, uid);
    // (Past the moment after coming back when the same press can't set it.)
    tokio::time::sleep(Duration::from_millis(500)).await;
    me.afk_key();
    wait_for("AFK seen from my other PC", 5, || other.is_afk() && seen(&host, &uid).afk).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    other.heard_in_window();
    wait_for("back everywhere", 5, || !seen(&host, &uid).afk && !other.is_afk() && !me.is_afk()).await;
}
