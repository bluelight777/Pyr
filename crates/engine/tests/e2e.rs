//! End-to-end: a real server and two headless clients exchange chat, end-to-end encrypted
//! voice, webcam video and a screen share over QUIC on localhost.

use std::sync::Arc;
use std::time::{Duration, Instant};

use pyr_engine::audio::{AudioInput, AudioOutput};
use pyr_engine::config::{NoiseSuppression, Settings};
use pyr_engine::state::{AppState, ConnStatus, VideoKey};
use pyr_engine::{Engine, EngineOptions};
use pyr_proto::control::ChannelKind;
use pyr_proto::media::track;
use parking_lot::Mutex;

fn temp_dir(name: &str) -> std::path::PathBuf {
    // (A number of its own: two tests that begin in the same millisecond had the same folder.)
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("pyr-e2e-{}-{}-{n}", name, pyr_proto::now_ms()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A client whose "microphone" plays a sine tone and whose "speakers" record.
fn bot(name: &str, tone_hz: f32, heard: Arc<Mutex<Vec<f32>>>) -> Engine {
    let dir = temp_dir(name);
    let cfg = pyr_engine::config::Config { display_name: name.to_string(), ..Default::default() };
    pyr_engine::config::save_config(&dir, &cfg).unwrap();
    let factory = move |_s: &Settings| {
        let mut phase = 0u64;
        let heard = heard.clone();
        let input = AudioInput::Synthetic(Box::new(move |buf: &mut [f32]| {
            for v in buf.iter_mut() {
                *v = (phase as f32 / 48_000.0 * tone_hz * std::f32::consts::TAU).sin() * 0.3;
                phase += 1;
            }
        }));
        let output = AudioOutput::Synthetic(Box::new(move |stereo: &[f32]| {
            let mut h = heard.lock();
            for i in 0..480 {
                h.push(stereo[2 * i]);
            }
        }));
        (input, output)
    };
    let engine = Engine::start(EngineOptions {
        config_dir: Some(dir),
        audio: Some(Box::new(factory)),
        push_to_talk: false,
        ..Default::default()
    })
    .unwrap();
    let mut s = engine.state().settings.clone();
    // A pure tone isn't speech, so gate on level instead of RNNoise's voice detector.
    s.noise_suppression = NoiseSuppression::Off;
    s.vad_auto = false;
    s.vad_threshold_db = -40.0;
    s.echo_cancellation = false;
    s.auto_gain = false;
    s.camera_device = Some("test:camera".into());
    engine.update_settings(s);
    engine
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

/// Energy of `freq` in `x` (Goertzel), normalised by total energy.
fn tone_ratio(x: &[f32], freq: f32) -> f32 {
    let w = 2.0 * std::f32::consts::PI * freq / 48_000.0;
    let coeff = 2.0 * w.cos();
    let (mut s1, mut s2) = (0f32, 0f32);
    for v in x {
        let s0 = v + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    let power = s1 * s1 + s2 * s2 - coeff * s1 * s2;
    let total: f32 = x.iter().map(|v| v * v).sum::<f32>() * x.len() as f32 / 2.0;
    if total <= 0.0 { 0.0 } else { power / total }
}

fn server_key(st: &AppState) -> String {
    st.servers[0].key.clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chat_voice_video_end_to_end() {
    let _ = tracing_subscriber_init();
    let server = pyr_server::start(pyr_server::ServerConfig {
        data_dir: temp_dir("server"),
        bind: "127.0.0.1:0".parse().unwrap(),
        public_host: Some("127.0.0.1".into()),
        name: Some("Test Camp".into()),
    })
    .await
    .unwrap();

    let heard_a = Arc::new(Mutex::new(Vec::new()));
    let heard_b = Arc::new(Mutex::new(Vec::new()));
    let a = bot("Alice", 440.0, heard_a.clone());
    let b = bot("Bob", 660.0, heard_b.clone());

    // ---- join: owner link for Alice, normal invite for Bob
    a.add_server(&server.owner_link().unwrap()).unwrap();
    wait_for("alice connected", 10, || a.state().servers[0].status == ConnStatus::Connected).await;
    b.add_server(&server.invite_link()).unwrap();
    wait_for("bob connected", 10, || b.state().servers[0].status == ConnStatus::Connected).await;
    let key = server_key(&a.state());
    assert_eq!(a.state().servers[0].name, "Test Camp");
    assert!(a.state().servers[0].is_admin(), "owner link makes Alice the owner");
    assert!(!b.state().servers[0].is_admin());
    wait_for("alice sees bob online", 5, || {
        a.state().servers[0].members.values().any(|m| m.name == "Bob" && m.online)
    })
    .await;

    // ---- a stranger without an invite is refused
    {
        let stranger = bot("Mallory", 100.0, Arc::default());
        let mut link = pyr_proto::invite::InviteLink::parse(&server.invite_link()).unwrap();
        link.code = Some("not-a-real-code".into());
        stranger.add_server(&link.to_url()).unwrap();
        wait_for("stranger refused", 10, || matches!(stranger.state().servers[0].status, ConnStatus::Failed(_))).await;
    }

    // ---- text chat
    let general = a.state().servers[0].channels.iter().find(|c| c.name == "General").unwrap().id;
    b.load_history(&key, general, false);
    a.send_message(&key, general, "hello from **Alice**", None);
    wait_for("bob gets message", 5, || {
        b.state().servers[0].logs.get(&general).map(|l| l.messages.iter().any(|m| m.content.contains("Alice"))).unwrap_or(false)
    })
    .await;
    assert!(b.state().servers[0].unread.contains(&general), "bob isn't viewing general, so it's unread");
    let first_id = b.state().servers[0].logs[&general].messages.last().unwrap().id;
    b.send_message(&key, general, "hi @Alice!", Some(first_id));
    wait_for("alice gets reply + mention", 5, || {
        let st = a.state();
        let s = &st.servers[0];
        s.logs.get(&general).map(|l| l.messages.iter().any(|m| m.reply_to == Some(first_id))).unwrap_or(false)
            && s.mentions.get(&general).copied().unwrap_or(0) >= 1
    })
    .await;
    b.react(&key, first_id, "🔥", true);
    wait_for("reaction reaches alice", 5, || {
        a.state().servers[0].logs[&general].find(first_id).map(|m| m.reactions.iter().any(|r| r.emoji == "🔥")).unwrap_or(false)
    })
    .await;
    a.edit_message(&key, first_id, "hello (edited)", None);
    wait_for("edit reaches bob", 5, || {
        b.state().servers[0].logs[&general].find(first_id).map(|m| m.edited_at.is_some()).unwrap_or(false)
    })
    .await;
    // history survives: a fresh fetch returns both messages in order
    let reply_ok = {
        a.load_history(&key, general, false);
        tokio::time::sleep(Duration::from_millis(400)).await;
        let st = a.state();
        let msgs = &st.servers[0].logs[&general].messages;
        msgs.len() == 2 && msgs[0].id < msgs[1].id
    };
    assert!(reply_ok, "history reload");

    // ---- admin: create a channel (its name as typed: spaces and capitals, no dashes)
    a.create_channel(&key, "Clips And Links 2", ChannelKind::Text);
    wait_for("bob sees new channel", 5, || b.state().servers[0].channels.iter().any(|c| c.name == "Clips And Links 2")).await;

    // ---- voice: both join Lounge
    let lounge = a.state().servers[0].channels.iter().find(|c| c.name == "Lounge").unwrap().id;
    a.join_voice(&key, lounge);
    wait_for("alice in call", 10, || a.state().call.is_some()).await;
    b.join_voice(&key, lounge);
    wait_for("bob in call", 10, || b.state().call.is_some()).await;
    wait_for("e2ee keys exchanged", 10, || {
        a.state().call.as_ref().map(|c| c.e2ee_ready).unwrap_or(false)
            && b.state().call.as_ref().map(|c| c.e2ee_ready).unwrap_or(false)
    })
    .await;
    let (code_a, code_b) =
        (a.state().call.as_ref().unwrap().call_code.clone(), b.state().call.as_ref().unwrap().call_code.clone());
    assert_eq!(code_a, code_b, "both sides compute the same call code");

    heard_a.lock().clear();
    heard_b.lock().clear();
    tokio::time::sleep(Duration::from_millis(2500)).await;
    let (ha, hb) = (heard_a.lock().clone(), heard_b.lock().clone());
    assert!(ha.len() > 48_000, "alice's speaker ran ({} samples)", ha.len());
    let tail_a = &ha[ha.len() - 48_000..];
    let tail_b = &hb[hb.len() - 48_000..];
    let (a660, a440) = (tone_ratio(tail_a, 660.0), tone_ratio(tail_a, 440.0));
    let (b440, b660) = (tone_ratio(tail_b, 440.0), tone_ratio(tail_b, 660.0));
    println!("alice hears 660Hz ratio {a660:.3} (440: {a440:.3}); bob hears 440Hz ratio {b440:.3} (660: {b660:.3})");
    assert!(a660 > 0.5 && a440 < 0.05, "Alice should hear Bob's 660 Hz tone, not herself");
    assert!(b440 > 0.5 && b660 < 0.05, "Bob should hear Alice's 440 Hz tone, not himself");
    {
        let st = a.state();
        let call = st.call.as_ref().unwrap();
        let bob_session = st.servers[0].voice.values().find(|p| p.user_id != st.my_uid).unwrap().session;
        assert!(call.speaking.contains(&bob_session), "Bob shows as speaking");
        // Alice was already in the call: everything Bob sent was decryptable.
        assert_eq!(call.stats.undecryptable, 0);
        println!("alice stats: {:?}", call.stats);
        // Bob joined second: he may miss Alice's last ~300 ms on the key she used before he came.
        let bob_lost = b.state().call.as_ref().unwrap().stats.undecryptable;
        println!("bob undecryptable at join: {bob_lost}");
        assert!(bob_lost < 40);
    }

    // ---- mute: Bob mutes, Alice stops hearing him
    b.set_mute(true);
    tokio::time::sleep(Duration::from_millis(600)).await;
    heard_a.lock().clear();
    tokio::time::sleep(Duration::from_millis(800)).await;
    let quiet: f32 = heard_a.lock().iter().map(|v| v * v).sum();
    assert!(quiet < 1.0, "muted audio still audible ({quiet})");
    b.set_mute(false);

    // ---- webcam: Alice turns on her (test pattern) camera; Bob sees it automatically
    a.start_camera();
    let a_session = a.state().call.as_ref().unwrap().session;
    let cam = VideoKey { session: a_session, track: track::CAMERA };
    wait_for("bob decodes alice's camera", 15, || b.video_frame(cam).is_some()).await;
    tokio::time::sleep(Duration::from_millis(800)).await;
    let f = b.video_frame(cam).unwrap();
    assert_eq!((f.width, f.height), (1280, 720));
    let rgba = f.rgba();
    let px = |x: usize, y: usize| {
        let o = (y * f.width as usize + x) * 4;
        (rgba[o] as i32, rgba[o + 1] as i32, rgba[o + 2] as i32)
    };
    let (r, g, bl) = px(40, 700);
    println!("camera pixel {r},{g},{bl} (expected ~255,122,40)");
    assert!((r - 255).abs() < 30 && (g - 122).abs() < 30 && (bl - 40).abs() < 30);
    assert!(a.video_frame(cam).is_some(), "alice has a self-view");

    // ---- screen share: not received until Bob chooses to watch
    a.start_screen("test:pattern");
    wait_for("screen track published", 10, || {
        b.state().servers[0].voice.get(&a_session).map(|p| p.tracks.iter().any(|t| t.id == track::SCREEN)).unwrap_or(false)
    })
    .await;
    let scr = VideoKey { session: a_session, track: track::SCREEN };
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(b.video_frame(scr).is_none(), "screen share is opt-in");
    b.watch(a_session, track::SCREEN, true);
    wait_for("bob decodes the screen share", 15, || b.video_frame(scr).is_some()).await;
    // Everyone sees who's watching (for the "tuned in" sound and the viewer count).
    let b_session = b.state().call.as_ref().unwrap().session;
    wait_for("alice sees bob watching", 5, || {
        a.state().servers[0].voice.get(&a_session).map(|p| p.tracks.iter().any(|t| t.id == track::SCREEN && t.viewers == vec![b_session])).unwrap_or(false)
    })
    .await;
    let g0 = b.video_frame(scr).unwrap().generation;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let s = b.video_frame(scr).unwrap();
    assert_eq!((s.width, s.height), (1920, 1080));
    let frames_in_window = (s.generation - g0) as f32;
    println!("screen share: {}x{}, ~{} frame updates in 1.5 s across tiles", s.width, s.height, frames_in_window);
    {
        let st = a.state();
        println!("alice sending video at {} kbps", st.call.as_ref().unwrap().stats.video_send_kbps);
    }
    // The server tells Alice how Bob is getting on with her share (twice a second), and on a
    // clear road it goes out as she set it: 1080p, not lowered.
    wait_for("feedback on bob", 5, || a.call_counters().video_feedback.load(std::sync::atomic::Ordering::Relaxed) >= 2).await;
    wait_for("alice's share shows what it sends", 5, || a.state().call.as_ref().is_some_and(|c| c.stats.sending.is_some())).await;
    let sending = a.state().call.as_ref().unwrap().stats.sending.unwrap();
    assert_eq!(sending.height, 1080, "{sending:?}");
    assert!(!sending.lowered, "{sending:?}");

    // ---- Bob leaves; Alice is alone and the call stays healthy
    b.leave_voice();
    wait_for("bob gone from alice's view", 5, || a.state().servers[0].voice.len() == 1).await;
    assert!(b.state().call.is_none());

    // ---- moderation: Alice kicks Bob
    let bob_uid = b.state().my_uid.clone();
    a.kick(&key, &bob_uid, false);
    wait_for("bob kicked", 5, || matches!(b.state().servers[0].status, ConnStatus::Failed(_))).await;
    wait_for("bob removed from member list", 5, || !a.state().servers[0].members.contains_key(&bob_uid)).await;

    a.shutdown();
    b.shutdown();
    server.shutdown().await;
}

/// Quiet by default. PYR_TEST_LOG=FILE writes the media log there (RUST_LOG picks what goes
/// in it; "pyr_media=debug,warn" if unset): what the rate control and the ladder decided.
/// Every file under `dir`, whole (the server's database, its log, its files).
fn all_bytes(dir: &std::path::Path) -> Vec<u8> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if let Ok(b) = std::fs::read(&p) {
                out.extend(b);
            }
        }
    }
    out
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// A 1×1 PNG, with something to look for after its end.
fn marked_png() -> Vec<u8> {
    let mut b = vec![
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00,
        0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4, 0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0x64, 0xf8,
        0xcf, 0x50, 0x0f, 0x00, 0x03, 0x86, 0x01, 0x80, 0x5a, 0x34, 0x7d, 0x6b, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60,
        0x82,
    ];
    b.extend_from_slice(b"PICTURE-MARKER-8812");
    b
}

/// Messages and pictures are end-to-end encrypted: the server keeps only ciphertext, whoever
/// can read there opens them (someone who joins later too, once a Pyr that has the keys gives
/// them), and someone who's removed doesn't get the keys for what's written after.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn messages_are_end_to_end_encrypted() {
    let data = temp_dir("sealed-server");
    let server = pyr_server::start(pyr_server::ServerConfig {
        data_dir: data.clone(),
        bind: "127.0.0.1:0".parse().unwrap(),
        public_host: Some("127.0.0.1".into()),
        name: Some("Sealed Camp".into()),
    })
    .await
    .unwrap();
    let a = bot("Alice", 440.0, Arc::default());
    let b = bot("Bob", 660.0, Arc::default());
    a.add_server(&server.owner_link().unwrap()).unwrap();
    wait_for("alice connected", 10, || a.state().servers.first().is_some_and(|s| s.status == ConnStatus::Connected)).await;
    b.add_server(&server.invite_link()).unwrap();
    wait_for("bob connected", 10, || b.state().servers.first().is_some_and(|s| s.status == ConnStatus::Connected)).await;
    let key = server_key(&a.state());
    assert!(a.state().servers[0].has(pyr_proto::control::SEALED_FEATURE));
    // (0.18) It says how many of the slots made anew it plays: an app from after it offers no others.
    assert!(a.state().servers[0].has(&format!("{}{}", pyr_proto::control::SHOW_FEATURE, pyr_poker::casino::show::MACHINES.len())));
    let general = a.state().servers[0].channels.iter().find(|c| c.name == "General").unwrap().id;
    let opened = |e: &Engine, text: &str| {
        e.state().servers[0].logs.get(&general).is_some_and(|l| l.messages.iter().any(|m| m.content == text && m.lock == pyr_proto::control::Lock::Open))
    };

    // Text and a picture: Bob opens both.
    b.load_history(&key, general, false);
    a.send_message_with(&key, general, "secret-zebra-7731", None, vec![("dot.png".into(), marked_png())], None);
    wait_for("bob opens the message", 10, || opened(&b, "secret-zebra-7731")).await;
    let att = b.state().servers[0].logs[&general].messages.iter().find(|m| m.content == "secret-zebra-7731").unwrap().attachments.clone();
    assert_eq!(att.len(), 1);
    assert_eq!((att[0].name.as_str(), att[0].mime.as_str(), att[0].width), ("dot.png", "image/png", 1));
    let mut got = None;
    for _ in 0..100 {
        if let pyr_engine::files::FileState::Ready(bytes) = b.file(&key, &att[0].id) {
            got = bytes.bytes();
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(got.as_deref().map(|v| v.as_slice()), Some(marked_png().as_slice()), "Bob's Pyr downloads and opens the picture");
    // An edit, encrypted too.
    let first = b.state().servers[0].logs[&general].messages.iter().find(|m| m.content == "secret-zebra-7731").unwrap().id;
    a.edit_message(&key, first, "secret-giraffe-4410", None);
    wait_for("bob opens the edit", 10, || opened(&b, "secret-giraffe-4410")).await;
    assert_eq!(b.state().servers[0].logs[&general].find(first).unwrap().attachments.len(), 1, "its picture stays");

    // Carol joins later: her Pyr is given the keys of what came before (by Alice's or Bob's).
    let c = bot("Carol", 550.0, Arc::default());
    c.add_server(&server.invite_link()).unwrap();
    wait_for("carol connected", 10, || c.state().servers.first().is_some_and(|s| s.status == ConnStatus::Connected)).await;
    c.load_history(&key, general, false);
    wait_for("carol opens the history", 15, || opened(&c, "secret-giraffe-4410")).await;
    // Its picture too, though the message came before its key (0.13.4: it lost its picture).
    let carols = c.state().servers[0].logs[&general].messages.iter().find(|m| m.content == "secret-giraffe-4410").cloned().unwrap();
    assert_eq!((carols.attachments.len(), carols.lost), (1, 0), "the picture waits with the message for its key");
    let (page, _) = tokio::task::block_in_place(|| c.history_wait(&key, general, None, 50, Duration::from_secs(10))).unwrap();
    assert!(page.iter().any(|m| m.content == "secret-giraffe-4410"), "and so does the connector's way of reading");

    // Bob's removed: what Alice writes next is under a new key he was never given.
    let key_of = |e: &Engine, text: &str| {
        e.state().servers[0].logs[&general].messages.iter().find(|m| m.content == text).and_then(|m| m.sealed.as_ref().map(|s| s.key.clone()))
    };
    let old_key = key_of(&a, "secret-giraffe-4410").or_else(|| key_of(&c, "secret-giraffe-4410")).unwrap();
    let bob_id = b.state().my_uid.clone();
    a.kick(&key, &bob_id, false);
    wait_for("bob's gone", 10, || !a.state().servers[0].members.contains_key(&bob_id)).await;
    a.send_message(&key, general, "after-bob-5150", None);
    wait_for("carol opens the new one", 10, || opened(&c, "after-bob-5150")).await;
    let new_key = key_of(&c, "after-bob-5150").unwrap();
    assert_ne!(new_key, old_key, "a new key once someone can't read here anymore");
    assert_eq!(new_key.owner, a.state().my_uid);
    assert!(server.hub.db.shares_for(general, &bob_id, std::slice::from_ref(&new_key)).is_empty(), "Bob was never given it");

    // A direct message: only its two people are given its key.
    let carol_id = c.state().my_uid.clone();
    a.open_dm(&key, &carol_id);
    wait_for("the dm's open", 10, || a.state().servers[0].dm_with(&carol_id).is_some()).await;
    let dm = a.state().servers[0].dm_with(&carol_id).unwrap().id;
    c.load_history(&key, dm, false);
    a.send_message(&key, dm, "just-us-9090", None);
    wait_for("carol opens the dm", 10, || {
        c.state().servers[0].logs.get(&dm).is_some_and(|l| l.messages.iter().any(|m| m.content == "just-us-9090" && m.lock == pyr_proto::control::Lock::Open))
    })
    .await;

    // The server has none of it in the clear: not in its database, its log, or its files.
    tokio::time::sleep(Duration::from_millis(300)).await;
    let everything = all_bytes(&data);
    // (What isn't secret is there: the search looks in the right place.)
    assert!(contains(&everything, b"Sealed Camp"));
    for secret in [&b"secret-zebra-7731"[..], b"secret-giraffe-4410", b"after-bob-5150", b"just-us-9090", b"PICTURE-MARKER-8812", b"dot.png"] {
        assert!(!contains(&everything, secret), "the server has {:?} in the clear", String::from_utf8_lossy(secret));
    }
    a.shutdown();
    b.shutdown();
    c.shutdown();
    server.shutdown().await;
}

fn tracing_subscriber_init() -> Option<()> {
    let path = pyr_proto::env_var("TEST_LOG")?;
    let file = std::fs::File::create(path).ok()?;
    let filter = std::env::var("RUST_LOG").unwrap_or_else(|_| "pyr_media=debug,warn".into());
    tracing_subscriber::fmt()
        .with_writer(std::sync::Mutex::new(file))
        .with_ansi(false)
        .with_env_filter(tracing_subscriber::EnvFilter::new(filter))
        .try_init()
        .ok()
}

/// Someone joining a call that's already running must get everyone's keys right away
/// (regression test: keys sent in reaction to our join used to be dropped).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn late_joiner_gets_keys_audio_and_video() {
    let server = pyr_server::start(pyr_server::ServerConfig {
        data_dir: temp_dir("server2"),
        bind: "127.0.0.1:0".parse().unwrap(),
        public_host: Some("127.0.0.1".into()),
        name: None,
    })
    .await
    .unwrap();
    let heard_c = Arc::new(Mutex::new(Vec::new()));
    let a = bot("Ann", 440.0, Arc::default());
    let b = bot("Ben", 660.0, Arc::default());
    let c = bot("Cat", 550.0, heard_c.clone());
    for (e, link) in [(&a, server.owner_link().unwrap()), (&b, server.invite_link()), (&c, server.invite_link())] {
        e.add_server(&link).unwrap();
    }
    for e in [&a, &b, &c] {
        wait_for("connected", 10, || e.state().servers.first().map(|s| s.status == ConnStatus::Connected).unwrap_or(false)).await;
    }
    let key = server_key(&a.state());
    let lounge = a.state().servers[0].channels.iter().find(|ch| ch.name == "Lounge").unwrap().id;
    a.join_voice(&key, lounge);
    b.join_voice(&key, lounge);
    wait_for("a+b keyed", 10, || {
        [&a, &b].iter().all(|e| e.state().call.as_ref().map(|c| c.e2ee_ready).unwrap_or(false))
            && a.state().servers[0].voice.len() == 2
    })
    .await;
    a.start_camera();
    tokio::time::sleep(Duration::from_millis(800)).await;

    // Cat arrives late.
    c.join_voice(&key, lounge);
    let t0 = Instant::now();
    wait_for("late joiner keyed", 5, || c.state().call.as_ref().map(|x| x.e2ee_ready).unwrap_or(false)).await;
    println!("late joiner had all keys after {:?}", t0.elapsed());
    let a_session = a.state().call.as_ref().unwrap().session;
    wait_for("late joiner sees camera", 10, || c.video_frame(VideoKey { session: a_session, track: track::CAMERA }).is_some()).await;
    heard_c.lock().clear();
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let h = heard_c.lock().clone();
    let tail = &h[h.len().saturating_sub(48_000)..];
    let (r440, r660) = (tone_ratio(tail, 440.0), tone_ratio(tail, 660.0));
    println!("late joiner hears 440: {r440:.3}, 660: {r660:.3}");
    assert!(r440 > 0.2 && r660 > 0.2, "should hear both earlier participants");
    let all_three = c.state().call.as_ref().unwrap().call_code.clone();
    wait_for("call codes agree", 5, || {
        a.state().call.as_ref().unwrap().call_code == all_three && b.state().call.as_ref().unwrap().call_code == all_three
    })
    .await;
    for e in [&a, &b, &c] {
        e.shutdown();
    }
    server.shutdown().await;
}

/// Someone's volume is heard the moment it's moved, for them alone; and it's theirs still after they've been gone, after
/// my sound's started again, and after I have been gone myself.
/// (Blue, Dec 27: "when Prog tries to adjust Chimbita's volume it's not working".)
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_persons_volume_is_heard_at_once_and_stays_theirs() {
    let server = pyr_server::start(pyr_server::ServerConfig {
        data_dir: temp_dir("server4"),
        bind: "127.0.0.1:0".parse().unwrap(),
        public_host: Some("127.0.0.1".into()),
        name: None,
    })
    .await
    .unwrap();
    let heard = Arc::new(Mutex::new(Vec::new()));
    let me = bot("Ann", 550.0, heard.clone());
    let loud = bot("Ben", 440.0, Arc::default());
    let other = bot("Cat", 660.0, Arc::default());
    for (e, link) in [(&me, server.owner_link().unwrap()), (&loud, server.invite_link()), (&other, server.invite_link())] {
        e.add_server(&link).unwrap();
    }
    for e in [&me, &loud, &other] {
        wait_for("connected", 10, || e.state().servers.first().map(|s| s.status == ConnStatus::Connected).unwrap_or(false)).await;
    }
    let key = server_key(&me.state());
    let lounge = me.state().servers[0].channels.iter().find(|ch| ch.name == "Lounge").unwrap().id;
    let everyone = |n: usize| {
        let all = [&me, &loud, &other].iter().filter(|e| e.state().call.as_ref().is_some_and(|c| c.e2ee_ready)).count();
        all == n && me.state().servers[0].voice.len() == n
    };
    for e in [&me, &loud, &other] {
        e.join_voice(&key, lounge);
    }
    wait_for("everyone's in the call", 10, || everyone(3)).await;
    let uid = loud.state().my_uid.clone();
    // How loud each of them is to me, over half a second from now on (dB).
    let hear = async || {
        tokio::time::sleep(Duration::from_millis(500)).await;
        heard.lock().clear();
        tokio::time::sleep(Duration::from_millis(700)).await;
        let h = heard.lock().clone();
        let x = &h[h.len().saturating_sub(24_000)..];
        let all: f32 = x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32;
        let db = |hz: f32| 10.0 * (tone_ratio(x, hz) * all).max(1e-9).log10();
        (db(440.0), db(660.0))
    };
    let (ben, cat) = hear().await;
    println!("to begin with: {ben:.1} and {cat:.1} dB");
    assert!(ben > -20.0 && cat > -20.0, "both are heard: {ben} {cat}");
    let is = |what: &str, got: (f32, f32), volume: f32| {
        println!("{what}: {:.1} and {:.1} dB", got.0, got.1);
        let want = ben + 20.0 * volume.log10();
        assert!((got.0 - want).abs() < 1.5, "{what}: {:.1} dB where {want:.1} was asked for", got.0);
        assert!((got.1 - cat).abs() < 1.5, "{what}: the other's voice moved from {cat:.1} to {:.1} dB", got.1);
    };
    // As the menus do it, a little at a time, and as the mixer does, kept once it's let go of.
    for v in [0.9, 0.6, 0.25] {
        me.set_user_volume(&uid, v);
    }
    is("turned down", hear().await, 0.25);
    me.person_volume(&uid, 1.6, false, false);
    is("turned up", hear().await, 1.6);
    me.person_volume(&uid, 0.5, false, true);
    is("half", hear().await, 0.5);
    // They go, and come back.
    loud.leave_voice();
    wait_for("Ben's gone", 10, || everyone(2)).await;
    loud.join_voice(&key, lounge);
    wait_for("Ben's back", 10, || everyone(3)).await;
    is("they came back", hear().await, 0.5);
    // My sound starts again (another device chosen, say).
    let mut s = me.state().settings.clone();
    s.output_device = Some("another".into());
    me.update_settings(s);
    is("my sound began again", hear().await, 0.5);
    me.set_user_volume(&uid, 0.25);
    is("and it's still moved", hear().await, 0.25);
    // I go, and come back.
    me.leave_voice();
    wait_for("I'm gone", 10, || me.state().call.is_none() && me.state().servers[0].voice.len() == 2).await;
    me.join_voice(&key, lounge);
    wait_for("I'm back", 10, || everyone(3)).await;
    is("I came back", hear().await, 0.25);
    // All the way down is nothing at all.
    me.set_user_volume(&uid, 0.0);
    let (ben, now) = hear().await;
    assert!(ben < -60.0 && (now - cat).abs() < 1.5, "all the way down: {ben} {now}");
    for e in [&me, &loud, &other] {
        e.shutdown();
    }
    server.shutdown().await;
}

/// A client with a silent microphone whose "speakers" record both channels.
fn listener(name: &str, heard: Arc<Mutex<(Vec<f32>, Vec<f32>)>>) -> Engine {
    let dir = temp_dir(name);
    let cfg = pyr_engine::config::Config { display_name: name.to_string(), ..Default::default() };
    pyr_engine::config::save_config(&dir, &cfg).unwrap();
    let factory = move |_s: &Settings| {
        let heard = heard.clone();
        let input = AudioInput::Synthetic(Box::new(|buf: &mut [f32]| buf.fill(0.0)));
        let output = AudioOutput::Synthetic(Box::new(move |stereo: &[f32]| {
            let mut h = heard.lock();
            for i in 0..480 {
                h.0.push(stereo[2 * i]);
                h.1.push(stereo[2 * i + 1]);
            }
        }));
        (input, output)
    };
    Engine::start(EngineOptions { config_dir: Some(dir), audio: Some(Box::new(factory)), push_to_talk: false, ..Default::default() })
        .unwrap()
}

/// Screen-share sound reaches people watching the stream (in stereo), and nobody else.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn screen_share_sound_goes_to_viewers_only() {
    use pyr_engine::audio::stream::{SYNTH_LEFT_HZ, SYNTH_RIGHT_HZ};
    let server = pyr_server::start(pyr_server::ServerConfig {
        data_dir: temp_dir("server3"),
        bind: "127.0.0.1:0".parse().unwrap(),
        public_host: Some("127.0.0.1".into()),
        name: None,
    })
    .await
    .unwrap();
    let viewer_heard: Arc<Mutex<(Vec<f32>, Vec<f32>)>> = Arc::default();
    let other_heard: Arc<Mutex<(Vec<f32>, Vec<f32>)>> = Arc::default();
    let host = listener("Host", Arc::default());
    let viewer = listener("Viewer", viewer_heard.clone());
    let other = listener("Other", other_heard.clone());
    for (e, link) in [(&host, server.owner_link().unwrap()), (&viewer, server.invite_link()), (&other, server.invite_link())] {
        e.add_server(&link).unwrap();
    }
    for e in [&host, &viewer, &other] {
        wait_for("connected", 10, || e.state().servers.first().map(|s| s.status == ConnStatus::Connected).unwrap_or(false)).await;
    }
    let key = server_key(&host.state());
    let lounge = host.state().servers[0].channels.iter().find(|ch| ch.name == "Lounge").unwrap().id;
    for e in [&host, &viewer, &other] {
        e.join_voice(&key, lounge);
    }
    wait_for("everyone keyed", 10, || {
        [&host, &viewer, &other].iter().all(|e| e.state().call.as_ref().map(|c| c.e2ee_ready).unwrap_or(false))
            && host.state().servers[0].voice.len() == 3
    })
    .await;

    host.start_screen("test:pattern");
    let host_session = host.state().call.as_ref().unwrap().session;
    wait_for("stream audio running", 10, || host.state().call.as_ref().map(|c| c.stream_audio_on).unwrap_or(false)).await;
    wait_for("others see a stream with sound", 10, || {
        viewer.state().servers[0]
            .voice
            .get(&host_session)
            .map(|p| p.tracks.iter().any(|t| t.id == track::SCREEN) && p.tracks.iter().any(|t| t.id == track::SCREEN_AUDIO))
            .unwrap_or(false)
    })
    .await;
    viewer.watch(host_session, track::SCREEN, true);
    wait_for("viewer decodes the screen", 15, || viewer.video_frame(VideoKey { session: host_session, track: track::SCREEN }).is_some())
        .await;

    let listen = |h: &Arc<Mutex<(Vec<f32>, Vec<f32>)>>| {
        let g = h.lock();
        let n = g.0.len();
        (g.0[n.saturating_sub(48_000)..].to_vec(), g.1[n.saturating_sub(48_000)..].to_vec())
    };
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let (l, r) = listen(&viewer_heard);
    let (ll, lr, rr, rl) =
        (tone_ratio(&l, SYNTH_LEFT_HZ), tone_ratio(&l, SYNTH_RIGHT_HZ), tone_ratio(&r, SYNTH_RIGHT_HZ), tone_ratio(&r, SYNTH_LEFT_HZ));
    println!("viewer: left {ll:.3} (other ch {lr:.3}), right {rr:.3} (other ch {rl:.3})");
    assert!(ll > 0.5 && rr > 0.5, "the viewer hears the stream");
    assert!(lr < 0.05 && rl < 0.05, "left and right stay separate");
    let (ol, or) = listen(&other_heard);
    let energy: f32 = ol.iter().chain(or.iter()).map(|v| v * v).sum();
    println!("non-viewer energy {energy:.4}");
    assert!(energy < 0.01, "someone not watching hears nothing");

    // Turning the stream down silences it without touching anything else.
    let host_uid = host.state().my_uid.clone();
    viewer.set_stream_volume(&host_uid, 0.0);
    tokio::time::sleep(Duration::from_millis(300)).await;
    viewer_heard.lock().0.clear();
    viewer_heard.lock().1.clear();
    tokio::time::sleep(Duration::from_millis(600)).await;
    let (l, _) = listen(&viewer_heard);
    assert!(l.iter().map(|v| v * v).sum::<f32>() < 0.01, "stream volume 0 is silent");
    viewer.set_stream_volume(&host_uid, 1.0);

    // Stopping the share removes the sound track and the sound.
    host.stop_screen();
    wait_for("stream audio track gone", 5, || {
        viewer.state().servers[0].voice.get(&host_session).map(|p| p.tracks.iter().all(|t| t.id != track::SCREEN_AUDIO)).unwrap_or(false)
    })
    .await;
    assert!(!host.state().call.as_ref().unwrap().stream_audio_on);
    tokio::time::sleep(Duration::from_millis(400)).await;
    viewer_heard.lock().0.clear();
    tokio::time::sleep(Duration::from_millis(600)).await;
    let (l, _) = listen(&viewer_heard);
    assert!(l.iter().map(|v| v * v).sum::<f32>() < 0.01, "no sound after the share stops");

    for e in [&host, &viewer, &other] {
        e.shutdown();
    }
    server.shutdown().await;
}
