//! A custom status, end to end (0.16.25, Blue, with a picture of its window: "add this too."): a real
//! server and headless clients. What I say is going on shows to everyone, and to who comes in later; it
//! changes, clears, and goes by itself when its time's up; it's kept for the next time Pyr starts; of my
//! PCs, the one I said it on last is what shows; and nobody sees it while I'm invisible.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use pyr_engine::state::ConnStatus;
use pyr_engine::{Engine, EngineOptions};
use pyr_proto::control::{CUSTOM_STATUS_FEATURE, Member};
use pyr_proto::now_ms;

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pyr-saying-{}-{}", name, now_ms()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn start(dir: &Path) -> Engine {
    Engine::start(EngineOptions { config_dir: Some(dir.to_path_buf()), push_to_talk: false, repaint: Arc::new(|| {}), ..Default::default() }).unwrap()
}

/// `identity`: another PC of the same person.
fn client(name: &str, identity: Option<&Path>) -> (Engine, PathBuf) {
    let dir = temp_dir(name);
    let cfg = pyr_engine::config::Config { display_name: name.to_string(), ..Default::default() };
    pyr_engine::config::save_config(&dir, &cfg).unwrap();
    if let Some(from) = identity {
        std::fs::copy(from.join("identity.key"), dir.join("identity.key")).unwrap();
    }
    (start(&dir), dir)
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

/// What `e` sees `uid` say.
fn says(e: &Engine, uid: &str) -> Option<String> {
    seen(e, uid).saying(now_ms()).map(String::from)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_i_say_is_going_on_shows_to_everyone_till_its_time() {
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
    assert!(host.state().servers[0].has(CUSTOM_STATUS_FEATURE));
    assert_eq!(says(&host, &uid), None);

    // ---- said (on one line, whatever was typed), and to someone who comes in after
    me.say_custom_status(Some(" Best thing:\ngrandma's lasagna 🍝 "), None);
    let lasagna = Some("Best thing: grandma's lasagna 🍝".to_string());
    wait_for("the host sees it", 5, || says(&host, &uid) == lasagna).await;
    let (late, _) = client("Late", None);
    late.add_server(&server.invite_link()).unwrap();
    wait_for("who came in later sees it", 10, || online(&late) && says(&late, &uid) == lasagna).await;

    // ---- changed over and over (more than Idle may), and the last one shows
    for n in 1..=8 {
        me.say_custom_status(Some(&format!("number {n}")), None);
        tokio::time::sleep(Duration::from_millis(60)).await;
    }
    wait_for("the last of many", 5, || says(&host, &uid).as_deref() == Some("number 8")).await;

    // ---- nobody sees it while I'm invisible, and it's back when I am
    let mut s = me.state().settings.clone();
    s.invisible = true;
    me.update_settings(s.clone());
    wait_for("invisible", 10, || !seen(&host, &uid).online && seen(&host, &uid).custom.is_none()).await;
    s.invisible = false;
    me.update_settings(s);
    wait_for("back in sight", 10, || says(&host, &uid).as_deref() == Some("number 8")).await;

    // ---- it goes by itself when its time's up: at once for who's looking, and from the server
    let until = now_ms() + 2_500;
    me.say_custom_status(Some("back in a bit"), Some(until));
    wait_for("with a time", 5, || seen(&host, &uid).custom.as_ref().is_some_and(|c| c.until == Some(until))).await;
    assert_eq!(says(&host, &uid).as_deref(), Some("back in a bit"));
    tokio::time::sleep(Duration::from_millis((until - now_ms()).max(0) as u64 + 5)).await;
    assert_eq!(says(&host, &uid), None, "gone the moment it's over");
    wait_for("the server's told", 10, || seen(&host, &uid).custom.is_none() && me.state().my_custom.is_none()).await;

    // ---- kept for the next time Pyr starts
    me.say_custom_status(Some("still here"), None);
    wait_for("said", 5, || says(&host, &uid).as_deref() == Some("still here")).await;
    me.shutdown();
    drop(me);
    wait_for("me gone", 20, || !seen(&host, &uid).online).await;
    assert_eq!(says(&host, &uid), None);
    let me = start(&my_dir);
    wait_for("me back, and it with me", 15, || says(&host, &uid).as_deref() == Some("still here")).await;

    // ---- on two PCs: the one said last shows, and clearing it there leaves nothing said
    let (other, _) = client("Me", Some(&my_dir));
    other.add_server(&server.invite_link()).unwrap();
    wait_for("my other PC online", 10, || online(&other)).await;
    assert_eq!(other.state().my_uid, uid);
    other.say_custom_status(Some("from the laptop"), None);
    wait_for("the later one", 5, || says(&host, &uid).as_deref() == Some("from the laptop")).await;
    other.say_custom_status(None, None);
    wait_for("cleared", 5, || seen(&host, &uid).custom.is_none()).await;
    me.say_custom_status(Some("and here again"), None);
    wait_for("said here again", 5, || says(&host, &uid).as_deref() == Some("and here again")).await;
    // Words that come to nothing are nothing said.
    me.say_custom_status(Some(" \u{200B} "), None);
    wait_for("nothing said", 5, || seen(&host, &uid).custom.is_none()).await;
}
