//! A message that pings me is always told of (0.17.1; Blue, Dec 26: "when someone gets a message it doesn't always give a notification in Pyr"): on the desktop while
//! Pyr's window isn't in front, unread and heard in the conversation that's open with me away from the PC or scrolled up in it, and once the line's back for what came
//! while it was down. And not where I've asked for quiet.

use std::net::SocketAddr;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pyr_engine::config::Pings;
use pyr_engine::notes::Note;
use pyr_engine::state::{CallView, ConnStatus};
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
    joins_at(&temp_dir(name), name, link).await
}

async fn joins_at(dir: &Path, name: &str, link: &str) -> Engine {
    pyr_engine::config::save_config(dir, &pyr_engine::config::Config { display_name: name.into(), ..Default::default() }).unwrap();
    let e = opens(dir);
    e.add_server(link).unwrap();
    wait_for("connected", 15, || up(&e)).await;
    e
}

/// Pyr's opened, with what it keeps there.
fn opens(dir: &Path) -> Engine {
    Engine::start(EngineOptions { config_dir: Some(dir.into()), push_to_talk: false, ..Default::default() }).unwrap()
}

/// It's closed, and opened again.
async fn again(e: Engine, dir: &Path, meanwhile: impl AsyncFnOnce()) -> (Engine, Told) {
    e.shutdown();
    drop(e);
    tokio::time::sleep(Duration::from_millis(300)).await;
    meanwhile().await;
    let e = opens(dir);
    let told = Told::of(&e);
    wait_for("connected again", 15, || up(&e)).await;
    (e, told)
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

/// How it's marked there: unread, and by how many that are to me.
fn marks(e: &Engine, c: i64) -> (bool, u32) {
    let st = e.state();
    let s = &st.servers[0];
    (s.unread.contains(&c), s.mentions.get(&c).copied().unwrap_or(0))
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

    // With what they say left out, who and where alone.
    let set = |f: &dyn Fn(&mut pyr_engine::config::Settings)| {
        let mut s = a.state().settings.clone();
        f(&mut s);
        a.update_settings(s);
    };
    set(&|s| s.notices_say = false);
    says(&b, &a, &key, dm, "a secret").await;
    assert_eq!(told.take(), one("Bob", "Sent you a message."));
    // And so with my screen shared, whoever it's from: an app has its words from somebody too.
    set(&|s| s.notices_say = true);
    a.shared.state.write().call = Some(sharing(&key, general));
    says(&b, &a, &key, dm, "another").await;
    assert_eq!(told.take(), one("Bob", "Sent you a message."));
    a.shared.rings(Note::of_an_app("Reminders", "Dentist at three"));
    assert_eq!(told.take(), (0, vec![("Reminders".into(), "Has something to tell you.".into())]));
    a.shared.state.write().call = None;
    a.shared.rings(Note::of_an_app("Reminders", "Dentist at three"));
    assert_eq!(told.take(), (0, vec![("Reminders".into(), "Dentist at three".into())]));
    // Off, in streamer mode, in Do Not Disturb: nothing on the desktop, and the ping's as it was.
    set(&|s| s.notices = false);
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

/// A call of mine with my screen in it.
fn sharing(key: &str, channel_id: i64) -> CallView {
    CallView {
        server_key: key.into(),
        channel_id,
        session: 1,
        muted: false,
        deafened: false,
        camera_on: false,
        screen_on: true,
        stream_audio_on: false,
        stream_muted: false,
        transmitting: false,
        speaking: Default::default(),
        watching: Default::default(),
        call_code: String::new(),
        e2ee_ready: false,
        stats: Default::default(),
        audio_error: None,
        video_error: None,
        joined_at: Instant::now(),
        sounds: Vec::new(),
    }
}

/// The first thing a friend writes after Pyr's opened again comes sealed, with its key a moment after: what it does here goes by what's in it. (It was taken for one with nothing in it: with
/// the server muted, or pinging for mentions alone, one with my name in it did nothing at all, and anywhere else it was "New message.")
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_friends_first_message_after_pyrs_opened_again() {
    let server = camp().await;
    let dir = temp_dir("Alice");
    let a = joins_at(&dir, "Alice", &server.owner_link().unwrap()).await;
    let b = joins("Bob", &server.invite_link()).await;
    let key = a.state().servers[0].key.clone();
    let (general, dm) = (channel(&a, "General"), dm(&a, &b, &key).await);
    // (They have their keys from here on, and mine's to read them with.)
    says(&b, &a, &key, general, "before").await;
    says(&b, &a, &key, dm, "before that").await;
    a.set_active_channel(&key, dm);
    a.set_active_channel(&key, general);
    a.clear_active_channel();
    a.set_muted(&key, None, true);
    let (a, told) = again(a, &dir, async || ()).await;
    a.set_window_focused(false);
    says(&b, &a, &key, general, "@Alice look").await;
    assert_eq!(told.take(), one("Bob in #General", "@Alice look"));
    assert_eq!(marks(&a, general), (true, 1));
    says(&b, &a, &key, dm, "are you there?").await;
    assert_eq!(told.take(), one("Bob", "are you there?"));
    assert_eq!(marks(&a, dm), (true, 1));
    let said: Vec<String> = a.state().toasts.iter().map(|t| t.text.clone()).collect();
    assert_eq!(said, ["Bob mentioned you in #General: @Alice look", "Bob: are you there?"]);
    // And three in a row, the first of them sealed: in the order they came, and one ping for those that waited.
    let (a, told) = again(a, &dir, async || ()).await;
    a.set_window_focused(false);
    ["one", "two", "three"].iter().for_each(|t| b.send_message(&key, dm, t, None));
    wait_for("all three", 8, || has(&a, dm, "one") && has(&a, dm, "two") && has(&a, dm, "three")).await;
    // (They're here before the last of them has been gone through, on a PC with much else to do.)
    wait_for("each of them", 8, || marks(&a, dm) == (true, 4)).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    let (pings, notes) = told.take();
    assert!((1..=3).contains(&pings) && notes.last() == Some(&("Bob".into(), "three".into())), "{pings} {notes:?}");
    // (One that's been unread since before, and these.)
    assert_eq!(marks(&a, dm), (true, 4));
    server.shutdown().await;
}

/// What came with Pyr closed shows as unread as it's opened, with a red mark for each that's to me (it had none for a mention, and in a muted server there was no mark at all); and nothing
/// of it pings.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_came_with_pyr_closed() {
    let server = camp().await;
    let dir = temp_dir("Alice");
    let a = joins_at(&dir, "Alice", &server.owner_link().unwrap()).await;
    let b = joins("Bob", &server.invite_link()).await;
    let key = a.state().servers[0].key.clone();
    let (general, clips, dm) = (channel(&a, "General"), channel(&a, "Links and clips"), dm(&a, &b, &key).await);
    says(&b, &a, &key, dm, "before").await;
    a.set_window_focused(true);
    a.note_activity();
    a.set_active_channel(&key, dm);
    assert_eq!(marks(&a, dm), (false, 0));
    a.clear_active_channel();
    let writes = async |c: i64, text: &str| {
        b.send_message(&key, c, text, None);
        wait_for(text, 8, || has(&b, c, text)).await;
    };
    let (a, told) = again(a, &dir, async || {
        for (c, t) in [(general, "hello all"), (general, "@Alice look"), (general, "bye"), (clips, "a clip"), (dm, "one"), (dm, "two")] {
            writes(c, t).await;
        }
    })
    .await;
    wait_for("they've been gone through", 10, || a.state().servers[0].behind.is_empty()).await;
    assert_eq!((marks(&a, general), marks(&a, clips), marks(&a, dm)), ((true, 1), (true, 0), (true, 2)));
    assert_eq!(told.take(), NOTHING);
    // Read, and the server muted: what's to me has its mark, and the rest none.
    for c in [general, clips, dm] {
        a.set_window_focused(true);
        a.note_activity();
        a.load_history(&key, c, false);
        wait_for("its page", 8, || a.state().servers[0].logs.get(&c).is_some_and(|l| l.loaded)).await;
        a.set_active_channel(&key, c);
        assert_eq!(marks(&a, c), (false, 0));
    }
    a.clear_active_channel();
    a.set_muted(&key, None, true);
    let (a, told) = again(a, &dir, async || {
        for (c, t) in [(clips, "@Alice one more"), (clips, "and that's it"), (general, "just talk")] {
            writes(c, t).await;
        }
    })
    .await;
    wait_for("they've been gone through", 10, || a.state().servers[0].behind.is_empty()).await;
    assert_eq!((marks(&a, general), marks(&a, clips)), ((false, 0), (true, 1)));
    assert_eq!(told.take(), NOTHING);
    server.shutdown().await;
}

/// Another PC of mine: what I've answered there I've read, here too. (Its red mark stayed here till it was opened.)
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_ive_answered_on_another_pc_of_mine() {
    let server = camp().await;
    let (here, there) = (temp_dir("Alice"), temp_dir("Alice-too"));
    let a = joins_at(&here, "Alice", &server.owner_link().unwrap()).await;
    let b = joins("Bob", &server.invite_link()).await;
    let key = a.state().servers[0].key.clone();
    let (general, dm) = (channel(&a, "General"), dm(&a, &b, &key).await);
    a.settings_saved();
    for f in std::fs::read_dir(&here).unwrap().flatten().filter(|f| f.path().is_file()) {
        std::fs::copy(f.path(), there.join(f.file_name())).unwrap();
    }
    let too = opens(&there);
    wait_for("on both", 15, || up(&too)).await;
    assert_eq!(too.state().my_uid, a.state().my_uid);
    let told = Told::of(&a);
    a.set_window_focused(false);
    says(&b, &a, &key, dm, "coming?").await;
    says(&b, &a, &key, general, "@Alice coming?").await;
    assert_eq!((marks(&a, dm), marks(&a, general), told.take().0), ((true, 1), (true, 1), 2));
    says(&too, &a, &key, dm, "on my way").await;
    says(&too, &a, &key, general, "yes").await;
    assert_eq!((marks(&a, dm), marks(&a, general)), ((false, 0), (false, 0)));
    assert_eq!(told.take(), NOTHING);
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

/// I'm let into a group with a lot in it already, and don't open it. That's no news as the line's back.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_old_group_is_no_news() {
    let server = camp().await;
    let (port, whole) = line(server.local_addr).await;
    let through = server.owner_link().unwrap().replace(&format!(":{}", server.local_addr.port()), &format!(":{port}"));
    let a = joins("Alice", &through).await;
    let b = joins("Bob", &server.invite_link()).await;
    let c = joins("Carol", &server.invite_link()).await;
    let key = a.state().servers[0].key.clone();
    wait_for("they know of each other", 8, || b.state().servers[0].members.len() == 3 && a.state().servers[0].members.len() == 3).await;
    let d = joins("Dan", &server.invite_link()).await;
    b.create_group(&key, vec![c.state().my_uid.clone(), d.state().my_uid.clone()], None, None);
    wait_for("the group", 8, || !b.state().servers[0].groups.is_empty() && !c.state().servers[0].groups.is_empty()).await;
    let g = b.state().servers[0].groups[0].id;
    says(&b, &c, &key, g, "an old one").await;
    a.set_window_focused(false);
    b.add_to_group(&key, g, vec![a.state().my_uid.clone()], false);
    wait_for("I'm in", 8, || !a.state().servers[0].groups.is_empty()).await;
    let g = a.state().servers[0].groups[0].id;
    let told = Told::of(&a);
    whole.store(false, Ordering::Relaxed);
    let conn = a.shared.servers.lock().get(&key).and_then(|h| h.connection()).unwrap();
    conn.close(0u32.into(), b"gone");
    wait_for("it's noticed", 5, || !up(&a)).await;
    whole.store(true, Ordering::Relaxed);
    wait_for("the line's back", 30, || up(&a)).await;
    wait_for("it's been gone through", 10, || a.state().servers[0].behind.is_empty()).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(told.take(), NOTHING);
    // And what's written there next is.
    says(&b, &a, &key, g, "welcome").await;
    assert_eq!(told.take().0, 1);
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
    let c = joins("Carol", &server.invite_link()).await;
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
        wait_for("it's been gone through", 10, || a.state().servers[0].behind.is_empty()).await;
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    // Nothing came: nothing's said, though there's something unread from before.
    drops(&|| {}).await;
    assert_eq!(a.state().servers[0].new_in(general), Some(1));
    assert_eq!(told.take(), NOTHING);
    // Two in a channel are one ping.
    drops(&|| {
        b.send_message(&key, general, "are you coming?", None);
        b.send_message(&key, general, "we're starting", None);
    })
    .await;
    assert_eq!(told.take(), one("#General", "New messages came in while Pyr was reconnecting."));
    // (0.17.2: the channel list says how many.)
    assert_eq!(a.state().servers[0].new_in(general), Some(3));
    // One by itself is told of as if it had just come; and that's what's told of, whatever else came.
    drops(&|| {
        b.send_message(&key, general, "anybody?", None);
        b.send_message(&key, dm, "call me", None);
    })
    .await;
    let pings = told.pings.lock().unwrap().clone();
    assert!(pings[0]["dm"] == true && pings[0]["from"] == "Bob", "{pings:?}");
    assert_eq!(told.take(), one("Bob", "call me"));
    assert_eq!(marks(&a, dm), (true, 1));
    assert_eq!(a.state().servers[0].new_in(general), Some(4));
    // More of them from one person: how many.
    drops(&|| ["one", "two", "three"].iter().for_each(|t| b.send_message(&key, dm, t, None))).await;
    assert_eq!(told.take(), one("Bob", "Sent you 3 messages while Pyr was reconnecting."));
    assert_eq!(marks(&a, dm), (true, 4));
    // A mention pings in a server that's muted, and in one that pings for those alone; and the rest doesn't. (Only what was newest there was known, and not what it said.)
    let read = |c: i64| {
        a.set_window_focused(true);
        a.note_activity();
        a.set_active_channel(&key, c);
        a.clear_active_channel();
        a.set_window_focused(false);
        assert_eq!(marks(&a, c), (false, 0));
    };
    read(general);
    a.set_muted(&key, None, true);
    drops(&|| {
        b.send_message(&key, general, "@Alice we need you", None);
        b.send_message(&key, general, "or not", None);
    })
    .await;
    assert_eq!(told.take(), one("Bob in #General", "@Alice we need you"));
    assert_eq!(marks(&a, general), (true, 1));
    a.set_muted(&key, None, false);
    read(general);
    a.change_shown(&key, |s| s.pings = Pings::Mentions);
    drops(&|| b.send_message(&key, general, "just talk", None)).await;
    assert_eq!((told.take(), marks(&a, general)), (NOTHING, (true, 0)));
    a.change_shown(&key, |s| s.pings = Pings::All);
    read(general);
    // Somebody I've blocked wrote the last of it: a friend's before that is told of.
    a.block(&c.state().my_uid.clone());
    drops(&|| {
        b.send_message(&key, general, "it's Bob", None);
        std::thread::sleep(Duration::from_millis(400));
        c.send_message(&key, general, "it's Carol", None);
    })
    .await;
    assert_eq!((told.take(), marks(&a, general)), (one("Bob in #General", "it's Bob"), (true, 0)));
    // And with nothing but theirs there's nothing.
    read(general);
    drops(&|| c.send_message(&key, general, "still Carol", None)).await;
    assert_eq!((told.take(), marks(&a, general)), (NOTHING, (false, 0)));
    // One in a channel that's muted, and one that's open in front of me: no.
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

/// The line to it drops, this happens meanwhile, and it's back.
async fn drops(a: &Engine, key: &str, whole: &AtomicBool, away: impl AsyncFnOnce()) {
    whole.store(false, Ordering::Relaxed);
    let conn = a.shared.servers.lock().get(key).and_then(|h| h.connection()).unwrap();
    conn.close(0u32.into(), b"gone");
    wait_for("it's noticed", 5, || !up(a)).await;
    away().await;
    whole.store(true, Ordering::Relaxed);
    wait_for("the line's back", 30, || up(a)).await;
    wait_for("it's been gone through", 10, || a.state().servers[0].behind.is_empty()).await;
    tokio::time::sleep(Duration::from_millis(150)).await;
}

/// I open it, and look at it to its end.
async fn reads(a: &Engine, key: &str, c: i64, newest: &str) {
    a.set_window_focused(true);
    a.note_activity();
    a.load_history(key, c, false);
    wait_for(newest, 8, || has(a, c, newest)).await;
    a.set_active_channel(key, c);
    a.clear_active_channel();
    a.set_window_focused(false);
    assert_eq!(marks(a, c), (false, 0));
}

/// What's been read or taken back while the line was down is nobody's news once it's back (0.17.2, a reader before it went out): it's what I've answered on another PC of mine, with only
/// what came after that still new, and messages that aren't there any more. It said "3 new messages" till the channel was opened.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn whats_read_or_gone_while_the_line_was_down() {
    let server = camp().await;
    let (port, whole) = line(server.local_addr).await;
    let b = joins("Bob", &server.invite_link()).await;
    let through = server.owner_link().unwrap().replace(&format!(":{}", server.local_addr.port()), &format!(":{port}"));
    let (here, there) = (temp_dir("Alice"), temp_dir("Alice-too"));
    let a = joins_at(&here, "Alice", &through).await;
    let key = a.state().servers[0].key.clone();
    let (general, dm) = (channel(&a, "General"), dm(&a, &b, &key).await);
    // (My other PC, by a line of its own.)
    a.settings_saved();
    for f in std::fs::read_dir(&here).unwrap().flatten().filter(|f| f.path().is_file()) {
        std::fs::copy(f.path(), there.join(f.file_name())).unwrap();
    }
    let its = there.join("config.json");
    let mut cfg: serde_json::Value = serde_json::from_slice(&std::fs::read(&its).unwrap()).unwrap();
    assert_eq!(cfg["servers"][0]["port"], port);
    cfg["servers"][0]["port"] = server.local_addr.port().into();
    std::fs::write(&its, serde_json::to_vec(&cfg).unwrap()).unwrap();
    let too = opens(&there);
    wait_for("on both", 15, || up(&too)).await;
    a.set_window_focused(false);
    let new = |c: i64| a.state().servers[0].new_in(c);

    // Answered there: there's nothing new here.
    says(&b, &a, &key, general, "one").await;
    says(&b, &a, &key, general, "two").await;
    says(&b, &a, &key, dm, "you there?").await;
    assert_eq!((new(general), marks(&a, dm)), (Some(2), (true, 1)));
    drops(&a, &key, &whole, async || {
        says(&too, &b, &key, general, "three").await;
        says(&too, &b, &key, dm, "here").await;
    })
    .await;
    assert_eq!((new(general), marks(&a, general), marks(&a, dm)), (None, (false, 0), (false, 0)));

    // More came after the answer: that's what's new, and no more of it.
    says(&b, &a, &key, general, "@Alice four").await;
    says(&b, &a, &key, dm, "good").await;
    drops(&a, &key, &whole, async || {
        says(&too, &b, &key, general, "five").await;
        says(&too, &b, &key, dm, "soon").await;
        for t in ["six", "seven"] {
            says(&b, &too, &key, general, t).await;
        }
        says(&b, &too, &key, dm, "great").await;
    })
    .await;
    assert_eq!((new(general), marks(&a, general)), (Some(2), (true, 0)));
    assert_eq!((new(dm), marks(&a, dm)), (Some(1), (true, 1)));

    // Taken back: some of what was new, then the rest, and what's come and gone while nobody was told of it.
    reads(&a, &key, general, "seven").await;
    reads(&a, &key, dm, "great").await;
    let takes_back = async |c: i64, text: &str| {
        let id = b.state().servers[0].logs[&c].messages.iter().find(|m| m.content == text).unwrap().id;
        b.delete_message(&key, id);
        wait_for("it's gone", 8, || !has(&b, c, text)).await;
    };
    for t in ["x", "y", "z"] {
        says(&b, &a, &key, general, t).await;
    }
    says(&b, &a, &key, dm, "never mind").await;
    assert_eq!((new(general), marks(&a, dm)), (Some(3), (true, 1)));
    drops(&a, &key, &whole, async || {
        takes_back(general, "y").await;
        takes_back(general, "z").await;
        takes_back(dm, "never mind").await;
    })
    .await;
    assert_eq!((new(general), marks(&a, dm)), (Some(1), (false, 0)));
    drops(&a, &key, &whole, async || {
        takes_back(general, "x").await;
        says(&b, &too, &key, general, "w").await;
        takes_back(general, "w").await;
    })
    .await;
    assert_eq!((new(general), marks(&a, general)), (None, (false, 0)));
    server.shutdown().await;
}

/// Muted, what was new there has nothing more to say (0.17.2: its mark stayed on the server, the title and the taskbar). What's to me does, whatever comes after it; and somebody's I've
/// muted by themselves makes no notice.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn whats_muted_says_nothing_more() {
    let server = camp().await;
    let a = joins("Alice", &server.owner_link().unwrap()).await;
    let b = joins("Bob", &server.invite_link()).await;
    let key = a.state().servers[0].key.clone();
    let (general, clips, dm) = (channel(&a, "General"), channel(&a, "Links and clips"), dm(&a, &b, &key).await);
    a.set_window_focused(false);
    let new = |c: i64| a.state().servers[0].new_in(c);
    says(&b, &a, &key, general, "hello").await;
    says(&b, &a, &key, clips, "a clip").await;
    says(&b, &a, &key, dm, "psst").await;
    a.set_muted(&key, Some(general), true);
    assert_eq!((new(general), new(clips)), (None, Some(1)));
    says(&b, &a, &key, general, "anybody?").await;
    a.set_muted(&key, Some(general), false);
    assert_eq!(new(general), None);
    // All of the server: but not who's written to me.
    says(&b, &a, &key, general, "@Alice look").await;
    a.set_muted(&key, None, true);
    assert_eq!((new(clips), marks(&a, general), marks(&a, dm)), (None, (true, 1), (true, 1)));
    // (There's one to me, and more that nobody was told of: it's marked, and doesn't say how many.)
    says(&b, &a, &key, general, "nice, isn't it").await;
    assert_eq!((new(general), marks(&a, general)), (Some(0), (true, 1)));
    a.set_muted(&key, None, false);

    let noticed = |text: &str| a.state().toasts.iter().any(|t| t.text.contains(text));
    assert!(noticed("psst"));
    a.set_muted(&key, Some(dm), true);
    says(&b, &a, &key, dm, "are you ignoring me").await;
    assert!(!noticed("ignoring"));
    a.set_muted(&key, Some(dm), false);
    says(&b, &a, &key, dm, "there you are").await;
    assert!(noticed("there you are") && a.state().toasts.last().unwrap().to == Some((key.clone(), dm)));
    server.shutdown().await;
}
