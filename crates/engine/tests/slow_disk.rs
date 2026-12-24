//! (0.16.28) A PC whose disk is busy, with a game going in or a big download: what's written can take over a second to be on
//! it. Pyr's settings are saved now and then through it all (how far I've read, for one), and a server of mine is backed up
//! every hour; nobody's to wait for either, least of all a call (Blue, Dec 24: "Sometimes when Mag speaks it skip, skip,
//! skip, it's very bad sometimes. Then it goes away").

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use pyr_engine::audio::{AudioInput, AudioOutput};
use pyr_engine::config::{Config, NoiseSuppression, SLOW_DISK_MS, Saver, Settings, load_config};
use pyr_engine::state::ConnStatus;
use pyr_engine::{Engine, EngineOptions};
use pyr_proto::control::ChannelKind;

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pyr-slow-disk-{name}-{}-{}", std::process::id(), pyr_proto::now_ms()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// What someone hears, 10 ms at a time: since when there's been a tone, and the longest it was gone for since.
#[derive(Default)]
struct Heard {
    tone: bool,
    gone: u32,
    longest: u32,
}

fn bot(dir: &Path, name: &str, talks: bool, heard: Arc<Mutex<Heard>>) -> Engine {
    pyr_engine::config::save_config(dir, &Config { display_name: name.to_string(), backup_dir: Some(dir.join("backups")), ..Default::default() }).unwrap();
    let factory = move |_: &Settings| {
        let (mut n, heard) = (0u64, heard.clone());
        let input = AudioInput::Synthetic(Box::new(move |buf: &mut [f32]| {
            for v in buf.iter_mut() {
                *v = if talks { (n as f32 / 48_000.0 * 440.0 * std::f32::consts::TAU).sin() * 0.3 } else { 0.0 };
                n += 1;
            }
        }));
        let output = AudioOutput::Synthetic(Box::new(move |stereo: &[f32]| {
            let loud = stereo.iter().any(|v| v.abs() > 0.05);
            let mut h = heard.lock();
            h.tone |= loud;
            h.gone = if loud || !h.tone { 0 } else { h.gone + 10 };
            h.longest = h.longest.max(h.gone);
        }));
        (input, output)
    };
    let engine = Engine::start(EngineOptions { config_dir: Some(dir.to_path_buf()), audio: Some(Box::new(factory)), push_to_talk: false, ..Default::default() }).unwrap();
    let mut s = engine.state().settings.clone();
    (s.noise_suppression, s.vad_auto, s.vad_threshold_db, s.echo_cancellation, s.auto_gain) = (NoiseSuppression::Off, false, -40.0, false, false);
    engine.update_settings(s);
    engine
}

fn wait_for(what: &str, secs: u64, mut cond: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(secs);
    while !cond() {
        assert!(Instant::now() < deadline, "timed out waiting for: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// (One test: how slow the disk is, is for the whole program.)
#[test]
fn a_busy_disk_holds_up_nobody() {
    // Saving: asked for however often, it takes no time to ask, the newest is what's there in the end, and there's a wait for
    // that where one's wanted (Pyr's closing).
    let dir = temp_dir("saver");
    let saver = Saver::new(dir.clone());
    SLOW_DISK_MS.store(400, Ordering::Relaxed);
    let t = Instant::now();
    for i in 0..50 {
        saver.save(&Config { display_name: format!("Sam {i}"), ..Default::default() });
    }
    assert!(t.elapsed() < Duration::from_millis(200), "asking took {:?}", t.elapsed());
    assert!(!saver.settled(Duration::from_millis(50)), "not on the disk yet");
    assert!(saver.settled(Duration::from_secs(20)));
    assert_eq!(load_config(&dir).display_name, "Sam 49");
    assert!(t.elapsed() < Duration::from_secs(4), "each one that's been outdone isn't written: {:?}", t.elapsed());
    // Again, after its thread has gone.
    saver.save(&Config { display_name: "Kit".into(), ..Default::default() });
    assert!(saver.settled(Duration::from_secs(20)));
    assert_eq!(load_config(&dir).display_name, "Kit");

    // A call, on a PC with a disk like that: one talks, the other has the chat open, where something's said all the time, and
    // the server's his.
    SLOW_DISK_MS.store(0, Ordering::Relaxed);
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let config = pyr_server::ServerConfig { data_dir: temp_dir("server"), bind: "127.0.0.1:0".parse().unwrap(), public_host: Some("127.0.0.1".into()), name: Some("Ember Hall".into()) };
    let server = rt.block_on(pyr_server::start(config)).unwrap();
    let heard: Arc<Mutex<Heard>> = Arc::default();
    let (adir, bdir) = (temp_dir("a"), temp_dir("b"));
    let (a, b) = (bot(&adir, "Mara", true, Arc::default()), bot(&bdir, "Theo", false, heard.clone()));
    let began = Instant::now();
    b.add_server(&server.owner_link().unwrap()).unwrap();
    wait_for("theo's server", 15, || b.state().servers[0].status == ConnStatus::Connected);
    a.add_server(&server.invite_link()).unwrap();
    for (e, who) in [(&a, "mara"), (&b, "theo")] {
        wait_for(who, 15, || e.state().servers[0].status == ConnStatus::Connected);
    }
    let (key, chat, lounge) = {
        let st = a.state();
        let of = |k: ChannelKind| st.servers[0].channels.iter().find(|c| c.kind == k).unwrap().id;
        (st.servers[0].key.clone(), of(ChannelKind::Text), of(ChannelKind::Voice))
    };
    b.set_window_focused(true);
    b.load_history(&key, chat, false);
    b.set_active_channel(&key, chat);
    for e in [&a, &b] {
        e.join_voice(&key, lounge);
    }
    wait_for("theo hears mara", 20, || heard.lock().tone);
    std::thread::sleep(Duration::from_millis(500));
    SLOW_DISK_MS.store(1200, Ordering::Relaxed);
    heard.lock().longest = 0;
    // (What's been read is saved every fifteen seconds; the server's backed up twenty after he's come. Over both.)
    let mut said = 0;
    while began.elapsed() < Duration::from_secs(26) {
        said += 1;
        a.send_message(&key, chat, &format!("message {said}"), None);
        std::thread::sleep(Duration::from_millis(200));
    }
    let longest = heard.lock().longest;
    assert!(longest <= 60, "nothing of her for {longest} ms");
    // And it was all done: the backup (once the disk's itself again), and the settings, as Pyr's closed at the latest.
    SLOW_DISK_MS.store(0, Ordering::Relaxed);
    let backup = || std::fs::read_dir(bdir.join("backups")).ok()?.flatten().map(|d| d.path().join("database").join("latest.db")).find(|p| p.is_file());
    wait_for("theo's backup of it", 20, || backup().is_some());
    assert!(std::fs::read(backup().unwrap()).unwrap().starts_with(b"SQLite format 3\0"));
    SLOW_DISK_MS.store(1200, Ordering::Relaxed);
    b.shutdown();
    let last = b.state().servers[0].logs[&chat].messages.last().unwrap().id;
    assert!(last > 5, "the chat was going");
    assert_eq!(load_config(&bdir).last_read[&key][&chat], last);
    SLOW_DISK_MS.store(0, Ordering::Relaxed);
    a.shutdown();
}
