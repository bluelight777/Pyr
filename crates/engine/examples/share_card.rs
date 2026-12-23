//! A share the graphics card makes, tried from end to end with no screen captured and nothing sent
//! (Windows; 0.16.23, Gonz's share on an AMD card): a synthetic screen put on the card, Pyr's own
//! publisher, and Pyr's own receiver watching it, with a fault put on (`video::hw::fault`) or none.
//! Each second: pictures captured, sent and shown, keyframes asked for, the bitrate, how late the
//! picture shown is, and what makes them.
//!
//!   share_card <none|b-frames|stalls|refuses|no-keyframes|busy|starved> <ways it's on> [seconds] [scene]
//!
//! `starved` (0.16.24) is for a real screen (`screen`, the first there is; nothing of it is shown, kept or
//! sent): Windows' capture gives one picture in eight, and the share goes over to the screen's copy.

#[cfg(windows)]
fn main() {
    use pyr_engine::state::VideoKey;
    use pyr_engine::video::hw::fault;
    use pyr_engine::video::{FrameSlot, Publisher, PublisherConfig, Receiver, SendLink, VideoStore, capture, testsrc};
    use std::sync::Arc;
    use std::sync::atomic::Ordering::Relaxed;
    use std::time::{Duration, Instant};

    let a: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize, or: &str| a.get(i).cloned().unwrap_or_else(|| or.to_string());
    let kind = match arg(0, "none").as_str() {
        "b-frames" => fault::B_FRAMES,
        "stalls" => fault::STALLS,
        "refuses" => fault::REFUSES,
        "no-keyframes" => fault::NO_KEYFRAMES,
        "busy" => fault::BUSY,
        "starved" => fault::STARVED,
        _ => fault::NONE,
    };
    fault::put_on(kind, arg(1, "1").parse().unwrap());
    let secs: u64 = arg(2, "10").parse().unwrap();
    tracing_subscriber::fmt().with_env_filter(std::env::var("RUST_LOG").unwrap_or_else(|_| "pyr_engine=debug".into())).with_ansi(false).with_target(false).init();
    let slot = Arc::new(FrameSlot::default().unframed());
    slot.keep_on_card(true);
    let scene = match arg(3, testsrc::MOTION_ID).as_str() {
        "screen" => capture::list_screens().into_iter().find(|s| s.id.starts_with("mon:")).expect("a screen").id,
        s => s.to_string(),
    };
    let from = slot.clone();
    let mut open: pyr_engine::video::Restart = Box::new(move || capture::start_screen(&scene, 60, from.clone()));
    let capture = open().unwrap();
    let store = Arc::new(VideoStore::new(Arc::new(|| {}), Arc::new(|| {})));
    let key = VideoKey { session: 1, track: pyr_proto::media::track::SCREEN };
    let want = Arc::new(std::sync::OnceLock::<Arc<std::sync::atomic::AtomicBool>>::new());
    let w = want.clone();
    let watching = Arc::new(Receiver::start(key, store.clone(), Box::new(move || w.get().unwrap().store(true, Relaxed)), Box::new(|| Duration::from_millis(30))));
    let (r, mut seq) = (watching.clone(), 0u32);
    let cfg = PublisherConfig { screen: true, max_width: 1920, max_height: 1080, fps: 60, bitrate: 8_000_000 };
    let p = Publisher::start(
        cfg,
        capture,
        slot.clone(),
        Box::new(move |f, _, _| {
            r.push(seq, f.keyframe, f.data);
            seq += 1;
        }),
        None,
        Arc::new(SendLink::default()),
        Some(open),
        Box::new(|e| println!("the capture: {e:?}")),
    )
    .unwrap();
    let _ = want.set(p.keyframe.clone());
    let start = Instant::now();
    let mut was = [0u64; 5];
    for s in 1..=secs {
        std::thread::sleep((start + Duration::from_secs(s)).saturating_duration_since(Instant::now()));
        // (Someone new to watch every so often: a keyframe asked for.)
        if s % 3 == 0 {
            p.keyframe.store(true, Relaxed);
        }
        let now = [slot.arrived(), p.stats.frames.load(Relaxed), watching.stats.frames.load(Relaxed), watching.stats.keyframe_requests.load(Relaxed), p.stats.bytes.load(Relaxed)];
        let late = store.get(key).and_then(|f| testsrc::read_stamp(&f.rgba(), f.width, f.height)).map(|ms| (testsrc::now_ms() as u32).wrapping_sub(ms));
        let d: Vec<u64> = now.iter().zip(was).map(|(a, b)| a - b).collect();
        println!("{s:>3} s: captured {:>3}  sent {:>3}  shown {:>3}  asked for {}  {:>5} kbps  {} ms late  encoder {}", d[0], d[1], d[2], d[3], d[4] * 8 / 1000, late.map_or("?".into(), |l| l.to_string()), p.stats.encoder.load(Relaxed));
        if let Some(n) = store.said(key) {
            println!("      it says: {}", serde_json::to_string(&n).unwrap());
        }
        was = now;
    }
}

#[cfg(not(windows))]
fn main() {
    println!("only on Windows");
}
