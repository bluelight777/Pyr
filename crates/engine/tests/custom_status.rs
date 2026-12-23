//! A custom status, end to end: a real server and headless clients. What I say I'm up to shows to
//! everyone at once, to people who come later too, and again after I've been away; not while I'm
//! invisible; the last one said when it's said on two PCs; it's cleaned and cut as it's kept; and
//! one that's to go by itself goes.

use std::sync::Arc;
use std::time::{Duration, Instant};

use pyr_engine::state::ConnStatus;
use pyr_engine::{Engine, EngineOptions};
use pyr_proto::control::{CUSTOM_STATUS_FEATURE, Member};

fn temp_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("pyr-status-{}-{}", name, pyr_proto::now_ms()));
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
async fn a_status_shows_to_everyone_until_its_over() {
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
    assert!(host.state().servers[0].has(CUSTOM_STATUS_FEATURE));
    // Set before I'm anywhere: it's there as I come in.
    let (me, my_dir) = client("Me", None);
    me.set_custom_status("  best\n soup \u{202e} this week 🍜 ", 0);
    assert_eq!(me.state().settings.status_text, "best soup this week 🍜");
    me.add_server(&server.invite_link()).unwrap();
    wait_for("me online", 10, || online(&me)).await;
    let uid = me.state().my_uid.clone();
    wait_for("the host sees it", 10, || seen(&host, &uid).status == "best soup this week 🍜").await;

    // Changed; and someone who comes in later sees it too.
    me.set_custom_status(&"é".repeat(300), 0);
    wait_for("cut to its most", 5, || seen(&host, &uid).status == "é".repeat(128)).await;
    me.set_custom_status("fishing", 0);
    wait_for("changed", 5, || seen(&host, &uid).status == "fishing").await;
    let (late, _) = client("Late", None);
    late.add_server(&server.invite_link()).unwrap();
    wait_for("the one who came later sees it", 10, || online(&late) && seen(&late, &uid).status == "fishing").await;

    // Invisible, I'm offline to them and say nothing; back, it's as it was.
    me.set_status(pyr_engine::idle::Status::Invisible);
    wait_for("out of sight", 5, || { let m = seen(&host, &uid); !m.online && m.status.is_empty() }).await;
    me.set_status(pyr_engine::idle::Status::Online);
    wait_for("back with it", 5, || { let m = seen(&host, &uid); m.online && m.status == "fishing" }).await;

    // On another PC of mine: the last one said shows, and taken off there, the first's again.
    let (other, _) = client("Me", Some(&my_dir));
    other.set_custom_status("at work", 0);
    other.add_server(&server.invite_link()).unwrap();
    wait_for("the other PC's", 10, || seen(&host, &uid).status == "at work").await;
    other.set_custom_status("", 0);
    wait_for("this PC's again", 5, || seen(&host, &uid).status == "fishing").await;

    // One that goes by itself; and changed more often than a server takes, the last still gets there.
    for n in 0..8 {
        me.set_custom_status(&format!("{n}"), 0);
        tokio::time::sleep(Duration::from_millis(60)).await;
    }
    me.set_custom_status("back in a second", pyr_proto::now_ms() + 12_000);
    wait_for("there", 11, || seen(&host, &uid).status == "back in a second").await;
    wait_for("gone", 25, || seen(&host, &uid).status.is_empty()).await;
    assert_eq!((me.state().settings.status_text.as_str(), me.state().settings.status_until), ("", 0));
}
