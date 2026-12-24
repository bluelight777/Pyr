//! Pyr says so when there's noise around you (0.16.27), end to end: a real server and three headless Pyrs in a
//! voice channel, one with a fan in the room, one in a quiet room and one with a fan and the microphone off.
//! In real time: a fan's told of a quarter of a minute into a call.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use pyr_engine::audio::{AudioInput, AudioOutput};
use pyr_engine::config::{NoiseSuppression, Settings};
use pyr_engine::room::Kind;
use pyr_engine::state::ConnStatus;
use pyr_engine::{Engine, EngineOptions};
use pyr_proto::control::ChannelKind;

fn temp_dir(name: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("pyr-noise-{}-{}-{n}", name, pyr_proto::now_ms()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A made-up voice in sentences and pauses (as `room`'s tests have it), with a fan `fan` dB under full scale.
fn microphone(fan: f32) -> impl FnMut(&mut [f32]) + Send {
    let (mut n, mut phase, mut seed, mut b) = (0u64, 0.0f64, 0x2545_f491u32, [0.0f32; 3]);
    let loud = 10f32.powf((fan + 17.0) / 20.0);
    move |out| {
        for o in out.iter_mut() {
            const VOWELS: [(f64, f64); 6] = [(730.0, 1090.0), (530.0, 1840.0), (270.0, 2290.0), (570.0, 840.0), (300.0, 870.0), (520.0, 1190.0)];
            let t = n as f64 / 48_000.0;
            n += 1;
            let pitch = 125.0 * (1.0 + 0.2 * (t * 0.9).sin() + 0.08 * (t * 5.0).sin());
            phase += std::f64::consts::TAU * pitch / 48_000.0;
            let mut v = 0.0;
            if t % 5.0 < 2.6 {
                let (syllable, within) = ((t * 4.2) as usize, (t * 4.2).fract());
                let (a, c) = VOWELS[(syllable * 7 + syllable / 3) % 6];
                let near = |f: f64, c: f64, w: f64| (-((f - c) / w).powi(2)).exp();
                let sum: f64 = (1..=30)
                    .map(|k| (k as f64, k as f64 * pitch))
                    .take_while(|(_, f)| *f < 6000.0)
                    .map(|(k, f)| (near(f, a, 110.0) + 0.7 * near(f, c, 160.0) + 0.35 * near(f, 2600.0, 250.0) + 0.04) / k.sqrt() * (phase * k).sin())
                    .sum();
                v = sum * 0.2 * (within * std::f64::consts::PI).sin().powf(0.7);
            }
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let w = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
            b = [0.99765 * b[0] + w * 0.099_046, 0.963 * b[1] + w * 0.296_516_4, 0.57 * b[2] + w * 1.052_691_3];
            *o = v as f32 + (b.iter().sum::<f32>() + w * 0.1848) * 0.1 * loud;
        }
    }
}

/// A Pyr with that microphone; and how many times one was opened.
fn pyr(name: &str, fan: f32) -> (Engine, Arc<AtomicUsize>, PathBuf) {
    let dir = temp_dir(name);
    let cfg = pyr_engine::config::Config { display_name: name.to_string(), ..Default::default() };
    pyr_engine::config::save_config(&dir, &cfg).unwrap();
    let opened = Arc::new(AtomicUsize::new(0));
    let o = opened.clone();
    let factory = move |_: &Settings| {
        o.fetch_add(1, Ordering::Relaxed);
        (AudioInput::Synthetic(Box::new(microphone(fan))), AudioOutput::Synthetic(Box::new(|_: &[f32]| {})))
    };
    let e = Engine::start(EngineOptions { config_dir: Some(dir.clone()), audio: Some(Box::new(factory)), push_to_talk: false, ..Default::default() }).unwrap();
    (e, opened, dir)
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

fn told(dir: &Path) -> pyr_engine::ear::Told {
    pyr_engine::config::load_config(dir).noise_told
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn noise_around_you_is_told_of_and_voice_isolation_takes_it_out() {
    let server = pyr_server::start(pyr_server::ServerConfig { data_dir: temp_dir("server"), bind: "127.0.0.1:0".parse().unwrap(), public_host: Some("127.0.0.1".into()), name: Some("Ember Hall".into()) }).await.unwrap();
    let (fan, fan_opened, fan_dir) = pyr("Maanix", -43.0);
    let (quiet, quiet_opened, quiet_dir) = pyr("Gonz", -66.0);
    let (off, off_opened, off_dir) = pyr("Chimbita", -43.0);
    fan.add_server(&server.owner_link().unwrap()).unwrap();
    let up = |e: &Engine| e.state().servers.first().is_some_and(|s| s.status == ConnStatus::Connected);
    wait_for("the first connected", 15, || up(&fan)).await;
    for e in [&quiet, &off] {
        e.add_server(&server.invite_link()).unwrap();
        wait_for("another connected", 15, || up(e)).await;
    }
    let key = fan.state().servers[0].key.clone();
    fan.create_channel(&key, "The Tavern", ChannelKind::Voice);
    let find = |e: &Engine| e.state().servers[0].channels.iter().find(|c| c.name == "The Tavern").map(|c| c.id);
    wait_for("the channel, for all of them", 10, || [&fan, &quiet, &off].iter().all(|e| find(e).is_some())).await;
    let ch = find(&fan).unwrap();
    off.set_mute(true);
    let began = Instant::now();
    for e in [&fan, &quiet, &off] {
        e.join_voice(&key, ch);
        wait_for("in voice", 15, || e.state().call.is_some()).await;
    }
    let mine = |e: &Engine| e.state().noise;
    // (They talk half the time, both of them: it listens to the room while nobody does.)
    wait_for("the fan told of", 90, || mine(&fan).is_some()).await;
    println!("told of after {:.1} s", began.elapsed().as_secs_f32());
    let n = mine(&fan).unwrap();
    assert_eq!((n.kind, n.seen, n.on, Some(n.call)), (Kind::Steady, None, None, fan.state().call.as_ref().map(|c| c.joined_at)));
    // (The call's microphone was opened once, and the ear's; with the microphone off, there's no ear.)
    assert_eq!((fan_opened.load(Ordering::Relaxed), off_opened.load(Ordering::Relaxed)), (2, 1));
    // Its picture moves once it's seen: the fan going in and, but for the voice, nothing coming out.
    let still = fan.noise_lanes().unwrap().n;
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(fan.noise_lanes().unwrap().n, still);
    fan.noise_seen();
    wait_for("the picture moving", 5, || fan.noise_lanes().is_some_and(|l| l.n > still + 100)).await;
    let l = fan.noise_lanes().unwrap();
    let (loud, calm) = (l.last.iter().filter(|t| t.before > -55.0).count(), l.last.iter().filter(|t| t.after < -70.0).count());
    assert!(loud > l.last.len() * 9 / 10 && calm > l.last.len() / 5, "{loud} and {calm} of {}", l.last.len());

    // Turned on: it's on in the call, the card says so for a moment, and it's over.
    fan.noise_turn_on();
    assert_eq!(fan.state().settings.noise_suppression, NoiseSuppression::Isolation);
    wait_for("the card saying so", 3, || mine(&fan).is_some_and(|n| n.on.is_some())).await;
    wait_for("the card gone", 12, || mine(&fan).is_none()).await;
    assert!(fan.state().call.is_some() && fan.noise_lanes().is_none());

    // In the quiet room nothing's said, however long it listened; and it did listen.
    assert_eq!((mine(&quiet), quiet_opened.load(Ordering::Relaxed)), (None, 2));
    // The microphone on again (and the others gone): now it's heard, and told of. Not now, and it's not asked again.
    for e in [&fan, &quiet] {
        e.leave_voice();
    }
    off.set_mute(false);
    wait_for("the other fan told of", 60, || mine(&off).is_some()).await;
    off.noise_not_now();
    assert_eq!(mine(&off), None);
    assert!(off.settings_saved() && fan.settings_saved() && quiet.settings_saved());
    assert_eq!((told(&off_dir).no, told(&fan_dir).no, told(&quiet_dir).no), (1, 0, 0));
    off.leave_voice();
    wait_for("out of voice", 5, || off.state().call.is_none()).await;
    let opened = off_opened.load(Ordering::Relaxed);
    off.join_voice(&key, ch);
    wait_for("in voice again", 15, || off.state().call.is_some()).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(off_opened.load(Ordering::Relaxed), opened + 1, "only the call's");
}
