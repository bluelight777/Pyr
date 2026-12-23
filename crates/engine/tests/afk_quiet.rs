//! The AFK channel is quiet, as Discord's is (0.16.23, Blue: "make it so the AFK channel in Pyr
//! functions just like it does in Discord. I don't want people to be able to talk in the AFK
//! channel"), end to end: a real server and two headless Pyrs talking (each "microphone" a tone of
//! its own). In the AFK channel nobody is heard, the owner neither, and no camera, screen or
//! soundboard sound goes out; out of it they're heard as they were, a moderator's mute still
//! theirs; and a channel people are talking in goes quiet as it's made the AFK channel.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use pyr_engine::audio::{AudioInput, AudioOutput};
use pyr_engine::config::{NoiseSuppression, Settings};
use pyr_engine::state::ConnStatus;
use pyr_engine::{AFK_NOTHING, AFK_QUIET, Engine, EngineOptions, soundboard};
use pyr_proto::control::{AFK_DOES_FEATURE, AFK_QUIET_FEATURE, AfkDoes, ChannelId, ChannelKind, VoiceParticipant};

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pyr-afkquiet-{}-{}", name, pyr_proto::now_ms()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A copy of Pyr with a tone for a microphone, recording what it hears, and a made-up camera.
fn bot(dir: &Path, name: &str, tone_hz: f32, heard: Arc<Mutex<Vec<f32>>>) -> Engine {
    let cfg = pyr_engine::config::Config { display_name: name.to_string(), ..Default::default() };
    pyr_engine::config::save_config(dir, &cfg).unwrap();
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
    let engine = Engine::start(EngineOptions { config_dir: Some(dir.to_path_buf()), audio: Some(Box::new(factory)), push_to_talk: false, ..Default::default() }).unwrap();
    let mut s = engine.state().settings.clone();
    s.noise_suppression = NoiseSuppression::Off;
    s.vad_auto = false;
    s.vad_threshold_db = -40.0;
    s.echo_cancellation = false;
    s.auto_gain = false;
    s.sounds = false;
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

fn loud(v: &[f32]) -> bool {
    v.iter().map(|x| x.abs()).fold(0.0, f32::max) > 0.05
}

fn toasts(e: &Engine) -> String {
    e.state().toasts.iter().map(|t| t.text.clone()).collect::<Vec<_>>().join(" | ")
}

/// How `seer` sees `uid` in voice.
fn seen(seer: &Engine, uid: &str) -> Option<VoiceParticipant> {
    seer.state().servers[0].voice.values().find(|p| p.user_id == uid).cloned()
}

/// Nothing comes through for a while (after what was already on its way has played).
async fn silent_for(heard: &Arc<Mutex<Vec<f32>>>, what: &str) {
    tokio::time::sleep(Duration::from_millis(400)).await;
    heard.lock().clear();
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let h = heard.lock();
    assert!(h.len() > 48_000, "{what}: the speaker should be running ({} samples)", h.len());
    assert!(!loud(&h), "{what}: should hear nothing");
}

/// Something comes through (from now on).
async fn hears(heard: &Arc<Mutex<Vec<f32>>>, what: &str) {
    heard.lock().clear();
    wait_for(what, 10, || loud(&heard.lock())).await;
}

async fn connected(e: &Engine, what: &str) {
    wait_for(what, 15, || e.state().servers.first().map(|s| s.status == ConnStatus::Connected).unwrap_or(false)).await;
}

/// `e` goes to `ch`, and both see it there, in the AFK channel or not.
async fn goes(e: &Engine, seer: &Engine, uid: &str, key: &str, ch: ChannelId, afk: bool) {
    e.join_voice(key, ch);
    for (who, by) in [("itself", e), ("the other", seer)] {
        wait_for(&format!("{uid} in {ch} (afk {afk}) for {who}"), 15, || seen(by, uid).is_some_and(|p| p.channel_id == ch && p.afk == afk)).await;
    }
    wait_for("its call", 15, || e.state().call.as_ref().is_some_and(|c| c.channel_id == ch)).await;
    assert_eq!(e.state().in_afk_channel(), afk);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn nobody_talks_in_the_afk_channel() {
    let server = pyr_server::start(pyr_server::ServerConfig {
        data_dir: temp_dir("server"),
        bind: "127.0.0.1:0".parse().unwrap(),
        public_host: Some("127.0.0.1".into()),
        name: Some("Quiet Camp".into()),
    })
    .await
    .unwrap();
    let (ha, hb) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
    let a = bot(&temp_dir("alice"), "Alice", 440.0, ha.clone());
    let b = bot(&temp_dir("bob"), "Bob", 660.0, hb.clone());
    a.add_server(&server.owner_link().unwrap()).unwrap();
    connected(&a, "alice connected").await;
    b.add_server(&server.invite_link()).unwrap();
    connected(&b, "bob connected").await;
    let key = a.state().servers[0].key.clone();
    assert!(a.state().servers[0].has(AFK_QUIET_FEATURE), "the server says its AFK channel is quiet");
    let (alice, bob) = (a.state().my_uid.clone(), b.state().my_uid.clone());
    let lounge = a.state().servers[0].channels.iter().find(|c| c.kind == ChannelKind::Voice).unwrap().id;
    a.create_channel(&key, "AFK", ChannelKind::Voice);
    let find = |e: &Engine| e.state().servers[0].channels.iter().find(|c| c.kind == ChannelKind::Voice && c.id != lounge).map(|c| c.id);
    wait_for("the channel made", 10, || find(&a).is_some() && find(&b).is_some()).await;
    let quiet = find(&a).unwrap();
    a.set_afk(&key, Some(quiet), 15, AfkDoes::Mutes);
    wait_for("the AFK channel set", 10, || [&a, &b].iter().all(|e| e.state().servers[0].info.afk_channel == Some(quiet))).await;

    // ---- In the lounge, they talk.
    goes(&a, &b, &alice, &key, lounge, false).await;
    goes(&b, &a, &bob, &key, lounge, false).await;
    hears(&hb, "bob hears alice").await;
    hears(&ha, "alice hears bob").await;

    // ---- In the AFK channel, nobody hears anybody: not the owner either.
    goes(&a, &b, &alice, &key, quiet, true).await;
    goes(&b, &a, &bob, &key, quiet, true).await;
    for (seer, uid) in [(&a, &bob), (&b, &alice)] {
        assert!(seen(seer, uid).is_some_and(|p| p.server_mute && !p.self_mute), "an app from before it sees them muted too");
    }
    silent_for(&ha, "alice, in the AFK channel").await;
    silent_for(&hb, "bob, in the AFK channel").await;
    // Nor does a sound, a camera or a screen go out, and Pyr says why.
    b.play_soundboard(soundboard::builtin("ding").unwrap().sound_ref());
    b.start_camera();
    b.start_screen("test:pattern");
    wait_for("told why", 10, || toasts(&b).contains(AFK_NOTHING)).await;
    silent_for(&ha, "alice, bob's sound in the AFK channel").await;
    assert!(seen(&a, &bob).is_some_and(|p| p.tracks.is_empty()), "nothing of bob's shows");
    assert!(b.state().call.as_ref().is_some_and(|c| !c.camera_on && !c.screen_on));

    // ---- Out of it, they're heard again, with nothing to undo.
    goes(&b, &a, &bob, &key, lounge, false).await;
    goes(&a, &b, &alice, &key, lounge, false).await;
    assert!(seen(&a, &bob).is_some_and(|p| !p.server_mute));
    hears(&ha, "alice hears bob again").await;
    hears(&hb, "bob hears alice again").await;

    // ---- A moderator's mute is still theirs, through the AFK channel and out of it, whether it
    // was put on before or while they were there.
    a.server_mute(&key, &bob, true);
    wait_for("bob server muted", 10, || seen(&b, &bob).is_some_and(|p| p.server_mute)).await;
    goes(&b, &a, &bob, &key, quiet, true).await;
    goes(&b, &a, &bob, &key, lounge, false).await;
    assert!(seen(&b, &bob).is_some_and(|p| p.server_mute), "still server muted after the AFK channel");
    silent_for(&ha, "alice, bob still server muted").await;
    goes(&b, &a, &bob, &key, quiet, true).await;
    a.server_mute(&key, &bob, false);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(seen(&b, &bob).is_some_and(|p| p.server_mute && p.afk), "unmuted by a moderator, he's in the AFK channel all the same");
    goes(&b, &a, &bob, &key, lounge, false).await;
    assert!(seen(&b, &bob).is_some_and(|p| !p.server_mute), "and out of it, unmuted");
    hears(&ha, "alice hears bob, unmuted").await;

    // ---- The channel they're talking in is made the AFK channel: quiet at once, their cameras and
    // shares over; and as it was once it isn't any more.
    b.start_screen("test:pattern");
    wait_for("bob shares", 20, || seen(&a, &bob).is_some_and(|p| !p.tracks.is_empty()) && b.state().call.as_ref().is_some_and(|c| c.screen_on)).await;
    a.set_afk(&key, Some(lounge), 15, AfkDoes::Mutes);
    wait_for("the lounge is quiet", 10, || [(&a, &bob), (&b, &alice), (&a, &alice), (&b, &bob)].iter().all(|(e, u)| seen(e, u).is_some_and(|p| p.afk && p.tracks.is_empty()))).await;
    wait_for("bob's own share ends too", 10, || b.state().call.as_ref().is_some_and(|c| !c.screen_on)).await;
    silent_for(&ha, "alice, the lounge made the AFK channel").await;
    silent_for(&hb, "bob, the lounge made the AFK channel").await;
    a.set_afk(&key, None, 15, AfkDoes::Mutes);
    wait_for("no AFK channel", 10, || [(&a, &bob), (&b, &alice), (&a, &alice), (&b, &bob)].iter().all(|(e, u)| seen(e, u).is_some_and(|p| !p.afk && !p.server_mute))).await;
    hears(&ha, "alice hears bob, no AFK channel").await;
    hears(&hb, "bob hears alice, no AFK channel").await;
    // (What the microphone button says there.)
    assert!(AFK_QUIET.contains("AFK channel"));

    // ---- (0.16.24) What it does is its owner's pick, changed with people in it. Deafened too:
    // everyone sees it so, and what a server from before knows of (`afk`, muted) is as it was.
    assert!(a.state().servers[0].has(AFK_DOES_FEATURE));
    let all = [(&a, &bob), (&b, &alice), (&a, &alice), (&b, &bob)];
    a.set_afk(&key, Some(lounge), 15, AfkDoes::Deafens);
    wait_for("muted and deafened there", 10, || all.iter().all(|(e, u)| seen(e, u).is_some_and(|p| p.afk && p.afk_deaf && p.server_mute && !p.server_deaf && !p.self_deaf))).await;
    wait_for("the window's told", 10, || a.state().deafened_in_afk() && b.state().deafened_in_afk() && a.state().servers[0].info.afk_does == AfkDoes::Deafens).await;
    silent_for(&ha, "alice, deafened there").await;
    // Muted only: they hear again (there's nobody to hear).
    a.set_afk(&key, Some(lounge), 15, AfkDoes::Mutes);
    wait_for("muted there", 10, || all.iter().all(|(e, u)| seen(e, u).is_some_and(|p| p.afk && !p.afk_deaf && p.server_mute))).await;
    assert!(!b.state().deafened_in_afk() && b.state().in_afk_channel());
    // Neither: a voice channel like any other, that's still where people away are moved.
    a.set_afk(&key, Some(lounge), 15, AfkDoes::Nothing);
    wait_for("free to talk there", 10, || all.iter().all(|(e, u)| seen(e, u).is_some_and(|p| !p.afk && !p.afk_deaf && !p.server_mute))).await;
    assert_eq!((a.state().servers[0].info.afk_channel, a.state().servers[0].info.afk_does), (Some(lounge), AfkDoes::Nothing));
    hears(&ha, "alice hears bob in an AFK channel that does nothing").await;
    hears(&hb, "bob hears alice there").await;
    // Someone coming into it is as everyone there is.
    goes(&b, &a, &bob, &key, quiet, false).await;
    goes(&b, &a, &bob, &key, lounge, false).await;
    a.set_afk(&key, Some(quiet), 15, AfkDoes::Deafens);
    goes(&b, &a, &bob, &key, quiet, true).await;
    assert!(seen(&a, &bob).is_some_and(|p| p.afk_deaf), "deafened as he comes in");
}
