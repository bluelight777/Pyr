//! (0.16.25) A server says which Pyr it runs as someone comes in, and a Pyr older than it hears a release
//! is out, once: what has the app look for the update the moment pyr.gg's own server starts again with it.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pyr_engine::audio::{AudioInput, AudioOutput};
use pyr_engine::config::Settings;
use pyr_engine::state::ConnStatus;
use pyr_engine::{Engine, EngineOptions};

fn temp_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("pyr-newer-{}-{}", name, pyr_proto::now_ms()));
    std::fs::create_dir_all(&d).unwrap();
    d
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

/// Has the servers here say this version (none: their own).
fn say(version: Option<&str>) {
    // (The one test in this program: nothing else reads the environment meanwhile.)
    unsafe {
        match version {
            Some(v) => std::env::set_var("PYR_DEV_VERSION", v),
            None => std::env::remove_var("PYR_DEV_VERSION"),
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_server_that_starts_again_newer_is_heard_of_once() {
    let data = temp_dir("server");
    let cfg = |bind| pyr_server::ServerConfig { data_dir: data.clone(), bind, public_host: Some("127.0.0.1".into()), name: None };
    say(None);
    let mut server = pyr_server::start(cfg("127.0.0.1:0".parse().unwrap())).await.unwrap();
    let addr = server.local_addr;
    let silent = |_s: &Settings| (AudioInput::Synthetic(Box::new(|b: &mut [f32]| b.fill(0.0))), AudioOutput::Synthetic(Box::new(|_: &[f32]| {})));
    let a = Engine::start(EngineOptions { config_dir: Some(temp_dir("a")), push_to_talk: false, audio: Some(Box::new(silent)), ..Default::default() }).unwrap();
    let heard: Arc<Mutex<Vec<String>>> = Default::default();
    let h = heard.clone();
    a.on_newer_pyr(move |v| h.lock().unwrap().push(v.to_string()));
    a.add_server(&server.owner_link().unwrap()).unwrap();
    let connected = |a: &Engine| a.state().servers.first().is_some_and(|s| s.status == ConnStatus::Connected);
    let version = |a: &Engine| a.state().servers.first().map(|s| s.version.clone()).unwrap_or_default();
    wait_for("connected", 10, || connected(&a)).await;
    // The same Pyr as mine: its version's known, and nothing's out.
    assert_eq!(version(&a), env!("CARGO_PKG_VERSION"));
    assert!(heard.lock().unwrap().is_empty());

    // The server starts again as each of these: a release; the same again (heard already); one from before
    // 0.16.25, which says nothing; an older one; what isn't a version at all; the next release.
    for (says, then) in [("99.1.0", vec!["99.1.0"]), ("99.1.0", vec!["99.1.0"]), ("", vec!["99.1.0"]), ("0.1.0", vec!["99.1.0"]), ("99.9 <b>now</b>", vec!["99.1.0"]), ("99.1.1", vec!["99.1.0", "99.1.1"])] {
        server.shutdown().await;
        wait_for("the server gone", 20, || !connected(&a)).await;
        say(Some(says));
        let mut again = None;
        for _ in 0..50 {
            match pyr_server::start(cfg(addr)).await {
                Ok(s) => {
                    again = Some(s);
                    break;
                }
                Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
            }
        }
        server = again.expect("the server's port");
        let key = a.state().servers[0].key.clone();
        a.retry_server(&key);
        wait_for("connected again", 40, || connected(&a)).await;
        assert_eq!(version(&a), says);
        assert_eq!(*heard.lock().unwrap(), then, "after {says:?}");
    }
    // Someone who asks later is told of the newest at once.
    let late: Arc<Mutex<Vec<String>>> = Default::default();
    let l = late.clone();
    a.on_newer_pyr(move |v| l.lock().unwrap().push(v.to_string()));
    assert_eq!(*late.lock().unwrap(), ["99.1.1"]);
    a.shutdown();
    server.shutdown().await;
}
