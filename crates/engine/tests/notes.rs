//! A message that pings me is always told of (0.17.1; Blue, Dec 26: "when someone gets a message it doesn't always give a notification in Pyr"): on the desktop while
//! Pyr's window isn't in front, unread and heard in the conversation that's open with me away from the PC or scrolled up in it, and once the line's back for what came
//! while it was down. And not where I've asked for quiet.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pyr_engine::config::Pings;
use pyr_engine::notes::Note;
use pyr_engine::state::ConnStatus;
use pyr_engine::{Engine, EngineOptions};

fn temp_dir(name: &str) -> std::path::PathBuf {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("pyr-notes-{name}-{}-{n}", pyr_proto::now_ms()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

async fn camp() -> pyr_server::RunningServer {
    let cfg = pyr_server::ServerConfig { data_dir: temp_dir("server"), bind: "127.0.0.1:0".parse().unwrap(), public_host: Some("127.0.0.1".into()), name: Some("Notes Camp".into()) };
    pyr_server::start(cfg).await.unwrap()
}

/// Someone on it, by `link`.
async fn joins(name: &str, link: &str) -> Engine {
    let dir = temp_dir(name);
    pyr_engine::config::save_config(&dir, &pyr_engine::config::Config { display_name: name.into(), ..Default::default() }).unwrap();
    let e = Engine::start(EngineOptions { config_dir: Some(dir), push_to_talk: false, ..Default::default() }).unwrap();
    e.add_server(link).unwrap();
    wait_for("connected", 15, || up(&e)).await;
    e
}

fn up(e: &Engine) -> bool {
    e.state().servers.first().is_some_and(|s| s.status == ConnStatus::Connected)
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

/// What's told of from here on: each ping there is (as its sound would be), and what's said on the desktop.
#[derive(Clone, Default)]
struct Told {
    pings: Arc<Mutex<Vec<serde_json::Value>>>,
    notes: Arc<Mutex<Vec<Note>>>,
}

impl Told {
    fn of(e: &Engine) -> Told {
        let t = Told::default();
        let (p, n) = (t.pings.clone(), t.notes.clone());
        // (One who has a say in pings, and leaves them all as they are.)
        *e.shared.ping_to.lock() = Some(Box::new(move |told, _| {
            p.lock().unwrap().push(told);
            false
        }));
        e.on_note(move |note| n.lock().unwrap().push(note));
        t
    }

    fn pings(&self) -> usize {
        self.pings.lock().unwrap().len()
    }

    fn take(&self) -> (usize, Vec<(String, String)>) {
        let pings = std::mem::take(&mut *self.pings.lock().unwrap()).len();
        (pings, std::mem::take(&mut *self.notes.lock().unwrap()).into_iter().map(|n| (n.title, n.text)).collect())
    }
}

fn channel(e: &Engine, name: &str) -> i64 {
    e.state().servers[0].channels.iter().find(|c| c.name == name).unwrap_or_else(|| panic!("no #{name}")).id
}

fn has(e: &Engine, c: i64, text: &str) -> bool {
    e.state().servers[0].logs.get(&c).is_some_and(|l| l.messages.iter().any(|m| m.content == text))
}

/// `from` says it there, and `to` has it.
async fn says(from: &Engine, to: &Engine, key: &str, c: i64, text: &str) {
    from.send_message(key, c, text, None);
    wait_for(text, 8, || has(to, c, text)).await;
    // (What's told of it comes right after it's there.)
    tokio::time::sleep(Duration::from_millis(60)).await;
}

async fn dm(a: &Engine, b: &Engine, key: &str) -> i64 {
    let bob = b.state().my_uid.clone();
    a.open_dm(key, &bob);
    let mut opened = None;
    wait_for("the conversation", 8, || {
        opened = opened.take().or_else(|| a.take_opened_dm());
        opened.is_some()
    })
    .await;
    let id = opened.unwrap().1;
    wait_for("bob has it too", 8, || b.state().servers[0].dm(id).is_some()).await;
    id
}

fn one(title: &str, text: &str) -> (usize, Vec<(String, String)>) {
    (1, vec![(title.into(), text.into())])
}

const NOTHING: (usize, Vec<(String, String)>) = (0, Vec::new());

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_message_is_told_of_on_the_desktop() {
    let server = camp().await;
    let a = joins("Alice", &server.owner_link().unwrap()).await;
    let b = joins("Bob", &server.invite_link()).await;
    let key = a.state().servers[0].key.clone();
    let (general, dm) = (channel(&a, "General"), dm(&a, &b, &key).await);
    let told = Told::of(&a);

    // In another window: who, where and what.
    a.set_window_focused(false);
    says(&b, &a, &key, general, "the fire's **lit**").await;
    assert_eq!(told.take(), one("Bob in #General", "the fire's lit"));
    says(&b, &a, &key, dm, "are you there?").await;
    assert_eq!(told.take(), one("Bob", "are you there?"));

    // With what they say left out, who and where alone; so with my screen shared (`Shared::rings`).
    let set = |f: &dyn Fn(&mut pyr_engine::config::Settings)| {
        let mut s = a.state().settings.clone();
        f(&mut s);
        a.update_settings(s);
    };
    set(&|s| s.notices_say = false);
    says(&b, &a, &key, dm, "a secret").await;
    assert_eq!(told.take(), one("Bob", "Sent you a message."));
    // Off, in streamer mode, in Do Not Disturb: nothing on the desktop, and the ping's as it was.
    set(&|s| (s.notices, s.notices_say) = (false, true));
    says(&b, &a, &key, dm, "off").await;
    assert_eq!(told.take(), (1, vec![]));
    set(&|s| (s.notices, s.streamer_mode) = (true, true));
    says(&b, &a, &key, dm, "live").await;
    assert_eq!(told.take(), (1, vec![]));
    set(&|s| s.streamer_mode = false);
    a.set_dnd(true);
    says(&b, &a, &key, dm, "busy").await;
    assert_eq!(told.take(), (1, vec![]));
    a.set_dnd(false);

    // In front of me, and another conversation open: heard, and there's nothing to say on the desktop.
    a.set_window_focused(true);
    a.set_active_channel(&key, general);
    says(&b, &a, &key, dm, "over here").await;
    assert_eq!(told.take(), (1, vec![]));
    // The one that's open: I'm reading it.
    says(&b, &a, &key, general, "seen").await;
    assert_eq!(told.take(), NOTHING);
    assert!(!a.state().servers[0].unread.contains(&general));

    server.shutdown().await;
}

/// Where I've asked for quiet there's none of it: a muted server's messages, but the ones that mention me; those of one that pings me for mentions alone; and somebody's I've blocked.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn quiet_where_its_asked_for() {
    let server = camp().await;
    let a = joins("Alice", &server.owner_link().unwrap()).await;
    let b = joins("Bob", &server.invite_link()).await;
    let key = a.state().servers[0].key.clone();
    let general = channel(&a, "General");
    let told = Told::of(&a);
    a.set_window_focused(false);
    a.set_muted(&key, None, true);
    says(&b, &a, &key, general, "chatter").await;
    assert_eq!(told.take(), NOTHING);
    says(&b, &a, &key, general, "@Alice look").await;
    assert_eq!(told.take(), one("Bob in #General", "@Alice look"));
    a.set_muted(&key, None, false);
    a.change_shown(&key, |s| s.pings = Pings::Mentions);
    says(&b, &a, &key, general, "more chatter").await;
    assert_eq!(told.take(), NOTHING);
    says(&b, &a, &key, general, "@Alice again").await;
    assert_eq!(told.take(), one("Bob in #General", "@Alice again"));
    a.change_shown(&key, |s| s.pings = Pings::All);
    // And nothing of somebody I've blocked.
    let bob = b.state().my_uid.clone();
    a.block(&bob);
    says(&b, &b, &key, general, "hello?").await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(told.take(), NOTHING);
    server.shutdown().await;
}

/// The window's in front and the conversation's open, and there's nobody there to read it: five minutes without a key or the mouse, or the AFK key. Or it's scrolled up to
/// what's older, with what comes in out of sight below. (It went as read, without a sound.)
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn whats_open_is_read_only_by_somebody_who_sees_it() {
    let server = camp().await;
    let a = joins("Alice", &server.owner_link().unwrap()).await;
    let b = joins("Bob", &server.invite_link()).await;
    let key = a.state().servers[0].key.clone();
    let dm = dm(&a, &b, &key).await;
    let told = Told::of(&a);
    let unread = |a: &Engine| a.state().servers[0].unread.contains(&dm);
    a.set_window_focused(true);
    a.note_activity();
    a.set_active_channel(&key, dm);
    says(&b, &a, &key, dm, "one").await;
    assert!(told.take() == NOTHING && !unread(&a), "read as it comes");

    // Off to make tea.
    a.as_if_away_for(Duration::from_secs(400));
    wait_for("away", 8, || a.state().my_away).await;
    says(&b, &a, &key, dm, "two").await;
    assert_eq!(told.take(), (1, vec![]), "heard; and the window's in front, so there's nothing on the desktop");
    a.set_active_channel(&key, dm);
    assert!(unread(&a) && a.state().servers[0].mentions.get(&dm) == Some(&1), "the page being drawn reads nothing");
    let two = a.state().servers[0].logs[&dm].messages.last().unwrap().id;
    // Back: read, and the "NEW" line's above what they missed.
    a.as_if_away_for(Duration::ZERO);
    wait_for("back", 8, || !a.state().my_away).await;
    a.set_active_channel(&key, dm);
    assert!(!unread(&a) && a.state().servers[0].new_since.get(&dm) == Some(&two));

    // Scrolled up.
    a.set_reading_older(true);
    says(&b, &a, &key, dm, "three").await;
    assert_eq!(told.take().0, 1);
    a.set_active_channel(&key, dm);
    assert!(unread(&a));
    a.set_reading_older(false);
    a.set_active_channel(&key, dm);
    assert!(!unread(&a), "down at the newest again");

    // And the AFK key.
    a.afk_key();
    wait_for("AFK", 5, || a.is_afk()).await;
    says(&b, &a, &key, dm, "four").await;
    assert!(told.take().0 == 1 && unread(&a));
    server.shutdown().await;
}

/// A line to the server that can be cut, and be there again.
async fn line(to: SocketAddr) -> (u16, Arc<AtomicBool>) {
    let (near, far) = (tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap(), tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap());
    let (port, whole) = (near.local_addr().unwrap().port(), Arc::new(AtomicBool::new(true)));
    let on = whole.clone();
    tokio::spawn(async move {
        let (mut out, mut back, mut who) = (vec![0u8; 65536], vec![0u8; 65536], None);
        loop {
            tokio::select! {
                Ok((n, from)) = near.recv_from(&mut out) => {
                    who = Some(from);
                    if on.load(Ordering::Relaxed) { _ = far.send_to(&out[..n], to).await; }
                }
                Ok((n, _)) = far.recv_from(&mut back) => if let Some(who) = who.filter(|_| on.load(Ordering::Relaxed)) { _ = near.send_to(&back[..n], who).await; },
                else => {}
            }
        }
    });
    (port, whole)
}

/// The line drops for a moment, a laptop sleeps, a server starts again for its update: nobody's told of what comes meanwhile one by one. It pings once the line's back, all of
/// it together; and nothing does that was there before, or that I'd have had no ping for.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_came_while_the_line_was_down() {
    let server = camp().await;
    let (port, whole) = line(server.local_addr).await;
    let b = joins("Bob", &server.invite_link()).await;
    let through = server.owner_link().unwrap().replace(&format!(":{}", server.local_addr.port()), &format!(":{port}"));
    let a = joins("Alice", &through).await;
    let key = a.state().servers[0].key.clone();
    let (general, clips, dm) = (channel(&a, "General"), channel(&a, "Links and clips"), dm(&a, &b, &key).await);
    a.set_window_focused(false);
    says(&b, &a, &key, general, "before").await;
    let told = Told::of(&a);

    let drops = async |away: &dyn Fn()| {
        whole.store(false, Ordering::Relaxed);
        let conn = a.shared.servers.lock().get(&key).and_then(|h| h.connection()).unwrap();
        conn.close(0u32.into(), b"gone");
        wait_for("it's noticed", 5, || !up(&a)).await;
        away();
        tokio::time::sleep(Duration::from_millis(700)).await;
        assert_eq!(told.pings(), 0);
        whole.store(true, Ordering::Relaxed);
        wait_for("the line's back", 30, || up(&a)).await;
        tokio::time::sleep(Duration::from_millis(200)).await;
    };
    // Nothing came: nothing's said, though there's something unread from before.
    drops(&|| {}).await;
    assert!(a.state().servers[0].unread.contains(&general));
    assert_eq!(told.take(), NOTHING);
    // Two in a channel are one ping.
    drops(&|| {
        b.send_message(&key, general, "are you coming?", None);
        b.send_message(&key, general, "we're starting", None);
    })
    .await;
    assert_eq!(told.take(), one("#General", "New messages came in while Pyr was reconnecting."));
    // From a person: said as theirs.
    drops(&|| b.send_message(&key, dm, "call me", None)).await;
    let pings = told.pings.lock().unwrap().clone();
    assert!(pings[0]["dm"] == true && pings[0]["from"] == "Bob", "{pings:?}");
    assert_eq!(told.take(), one("Bob", "Sent you a message while Pyr was reconnecting."));
    // One I wrote elsewhere, one in a channel that's muted, and one that's open in front of me: no.
    a.set_muted(&key, Some(clips), true);
    a.set_window_focused(true);
    a.set_active_channel(&key, general);
    drops(&|| {
        b.send_message(&key, clips, "a clip", None);
        b.send_message(&key, general, "hello", None);
    })
    .await;
    assert_eq!(told.take(), NOTHING);
    server.shutdown().await;
}
