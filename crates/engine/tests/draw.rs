//! Drawing on a screen share, end to end (0.16.22, Blue: "Allow people to draw on someone's screen
//! in Pyr", then "Make it so that someone has to allow someone to write on their screen" and
//! "everyone has to give permission in a given session"): a real server and headless clients in
//! a call. Nobody draws until the sharer says yes to them: someone watching asks, the sharer
//! gets it, says no (they can't ask again at once, and twice told no not at all) or yes; what
//! they then draw lands on the same spot of the picture for the sharer and everyone else
//! watching, encrypted on the way, not for someone who isn't watching. A yes is for that person
//! and that call: taken back, what they drew goes; back in the call, they ask again. Not from
//! someone a moderator muted or I've blocked; and it all goes by itself a few seconds after they
//! stop.

use std::time::{Duration, Instant};

use pyr_engine::audio::{AudioInput, AudioOutput};
use pyr_engine::config::Settings;
use pyr_engine::ink::{COLORS, GOES, Line, Nib, STAYS, thick};
use pyr_engine::state::{ConnStatus, VideoKey};
use pyr_engine::{Engine, EngineOptions};
use pyr_proto::control::{SCREEN_DRAW_FEATURE, SessionId};
use pyr_proto::media::track;

fn temp_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("pyr-draw-{}-{}", name, pyr_proto::now_ms()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A client with no sound of its own.
fn person(name: &str) -> Engine {
    let dir = temp_dir(name);
    let cfg = pyr_engine::config::Config { display_name: name.to_string(), ..Default::default() };
    pyr_engine::config::save_config(&dir, &cfg).unwrap();
    let factory = |_s: &Settings| {
        let input = AudioInput::Synthetic(Box::new(|buf: &mut [f32]| buf.fill(0.0)));
        let output = AudioOutput::Synthetic(Box::new(|_: &[f32]| {}));
        (input, output)
    };
    Engine::start(EngineOptions { config_dir: Some(dir), audio: Some(Box::new(factory)), push_to_talk: false, ..Default::default() }).unwrap()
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

/// The lines on `on`'s share, as `e` has them.
fn lines(e: &Engine, on: SessionId) -> Vec<Line> {
    let mut v = Vec::new();
    e.each_line(on, |l, _| v.push(l.clone()));
    v
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn people_watching_draw_on_a_share() {
    let server = pyr_server::start(pyr_server::ServerConfig {
        data_dir: temp_dir("server"),
        bind: "127.0.0.1:0".parse().unwrap(),
        public_host: Some("127.0.0.1".into()),
        name: Some("Studio".into()),
    })
    .await
    .unwrap();
    let (host, artist, viewer, bystander) = (person("Host"), person("Artist"), person("Viewer"), person("Bystander"));
    let everyone = [&host, &artist, &viewer, &bystander];
    host.add_server(&server.owner_link().unwrap()).unwrap();
    wait_for("the host connected", 10, || host.state().servers.first().is_some_and(|s| s.status == ConnStatus::Connected)).await;
    for e in &everyone[1..] {
        e.add_server(&server.invite_link()).unwrap();
        wait_for("connected", 10, || e.state().servers.first().is_some_and(|s| s.status == ConnStatus::Connected)).await;
    }
    let key = host.state().servers[0].key.clone();
    assert!(host.state().servers[0].has(SCREEN_DRAW_FEATURE), "the server passes drawings on");
    let lounge = host.state().servers[0].channels.iter().find(|c| c.name == "Lounge").unwrap().id;
    for e in everyone {
        e.join_voice(&key, lounge);
        wait_for("in the call", 10, || e.state().call.is_some()).await;
    }
    wait_for("everyone keyed", 10, || everyone.iter().all(|e| e.state().call.as_ref().is_some_and(|c| c.e2ee_ready)) && host.state().servers[0].voice.len() == 4).await;
    let session = |e: &Engine| e.state().call.as_ref().unwrap().session;
    let (on, by) = (session(&host), session(&artist));

    host.start_screen("test:pattern");
    let share = VideoKey { session: on, track: track::SCREEN };
    let said_draw = |e: &Engine| e.state().servers[0].voice.get(&on).and_then(|p| p.tracks.iter().find(|t| t.id == track::SCREEN).map(|t| t.draw));
    wait_for("the share says people may draw on it", 10, || everyone.iter().all(|e| said_draw(e) == Some(true))).await;
    for e in [&artist, &viewer] {
        e.watch(on, track::SCREEN, true);
        wait_for("watching", 15, || e.video_frame(share).is_some()).await;
    }

    // ---- nobody draws unasked
    let allowed = |e: &Engine, who: SessionId| {
        e.state().servers[0].voice.get(&on).is_some_and(|p| p.tracks.iter().any(|t| t.id == track::SCREEN && t.draw_by.contains(&who)))
    };
    artist.draw_start(on, Nib::of(0, 0), (0.1, 0.1));
    artist.draw_to((0.9, 0.9));
    artist.draw_end();
    assert!(lines(&artist, on).is_empty(), "my own Pyr doesn't even start one");
    // (A Pyr that sent it all the same: the server refuses it.)
    let raw = |e: &Engine| e.dev_send_raw(&key, format!(r#"{{"op":"draw","on":{on},"epoch":1,"seq":1,"data":"AQID"}}"#));
    raw(&artist);
    wait_for("refused by the server", 5, || toasts(&artist).contains("Ask them to let you draw")).await;
    assert!(lines(&host, on).is_empty() && lines(&viewer, on).is_empty(), "nothing drawn without a yes");

    // ---- asking: the sharer hears it, and says no
    let asked = |who: SessionId| host.state().servers[0].draw_asks.iter().any(|a| a.0 == who);
    artist.ask_draw(on);
    wait_for("the host asked", 5, || asked(by)).await;
    host.answer_draw(by, false);
    wait_for("the artist told no", 5, || toasts(&artist).contains("said not now")).await;
    assert!(!asked(by) && !allowed(&artist, by));
    let told_no = |e: &Engine| e.state().servers[0].draw_no.filter(|n| n.0 == on).map(|n| n.1);
    let first = told_no(&artist).expect("the artist isn't waiting for a yes any more");
    // (Asking again at once gets nowhere: nobody's nagged.)
    artist.ask_draw(on);
    wait_for("told to wait", 5, || toasts(&artist).contains("You just asked")).await;
    assert!(!asked(by) && told_no(&artist).is_some_and(|t| t > first), "refused by the server: not waiting either");
    // (Someone not watching can't ask.)
    bystander.ask_draw(on);
    wait_for("the bystander refused", 5, || toasts(&bystander).contains("Watch their stream")).await;

    // ---- a yes: said to everyone, and only this one may draw
    host.answer_draw(by, true);
    wait_for("the artist let draw", 5, || allowed(&artist, by) && allowed(&host, by) && toasts(&artist).contains("lets you draw")).await;
    raw(&viewer);
    wait_for("a yes to one isn't one to everyone", 5, || toasts(&viewer).contains("Ask them to let you draw")).await;

    // ---- a wave across the picture, in the third colour, the thickest pen
    let wave = |i: i32| (0.2 + i as f32 * 0.006, 0.5 + (i as f32 * 0.12).sin() * 0.2);
    artist.draw_start(on, Nib::of(2, 2), wave(0));
    for i in 1..=100 {
        artist.draw_to(wave(i));
        tokio::time::sleep(Duration::from_millis(4)).await;
    }
    let mine = lines(&artist, on);
    assert!(mine.len() == 1 && mine[0].points.len() > 90 && !mine[0].done, "what I draw shows here at once");
    artist.draw_end();
    for (who, e) in [("host", &host), ("viewer", &viewer)] {
        wait_for(&format!("the {who} has the whole line"), 5, || lines(e, on).iter().any(|l| l.done && l.points.len() == mine[0].points.len())).await;
        let l = &lines(e, on)[0];
        assert_eq!((l.from, l.color, l.thick), (by, COLORS[2].0, thick(Nib::of(2, 2).size)), "whose it is, and its pen");
        for (a, b) in l.points.iter().zip(&mine[0].points) {
            assert!((a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3, "{who}: {a:?} was drawn at {b:?}");
        }
    }
    assert!(lines(&bystander, on).is_empty(), "someone not watching gets none of it");

    // ---- a shape pulled into place, words typed, both in a colour and size of my own (0.17.3): seen as
    // they change, then as they were left; and taken back one by one
    let nib = Nib { rgb: [12, 140, 90], size: 222 };
    let has = |e: &Engine, f: &dyn Fn(&Line) -> bool| lines(e, on).iter().any(|l| l.from == by && l.color == nib.rgb && l.thick == thick(nib.size) && f(l));
    let to = |x: f32, done| artist.draw_whole(on, nib, vec![(0.1, 0.1), (x, 0.5)], None, done);
    to(0.3, false);
    wait_for("the shape's seen while it's pulled", 5, || has(&host, &|l| !l.done && l.points.len() == 2)).await;
    to(0.5, false);
    to(0.75, true);
    for e in [&host, &viewer] {
        wait_for("the shape as it was left", 5, || has(e, &|l| l.done && l.points.len() == 2 && (l.points[1].0 - 0.75).abs() < 1e-3)).await;
    }
    for (said, done) in [("Loo", false), ("Look here", true)] {
        artist.draw_whole(on, nib, vec![(0.4, 0.2)], Some(said.into()), done);
        for e in [&host, &viewer] {
            wait_for(said, 5, || has(e, &|l| l.text.as_deref() == Some(said) && l.done == done)).await;
        }
    }
    artist.draw_whole(on, nib, vec![(0.4, 0.2)], Some("never mind".into()), false);
    wait_for("typed", 5, || has(&host, &|l| l.text.as_deref() == Some("never mind"))).await;
    artist.draw_drop();
    wait_for("let go of", 5, || lines(&host, on).len() == 3 && lines(&artist, on).len() == 3).await;
    artist.draw_undo(on, false);
    wait_for("the words taken back", 5, || lines(&host, on).len() == 2 && !has(&host, &|l| l.text.is_some())).await;
    artist.draw_undo(on, false);
    wait_for("and the shape", 5, || [&host, &viewer, &artist].iter().all(|e| lines(e, on).len() == 1)).await;

    // ---- a line from someone the viewer blocked isn't shown to them, though the host has it
    let artist_uid = artist.state().my_uid.clone();
    viewer.block(&artist_uid);
    wait_for("blocked", 5, || viewer.state().blocked.contains(&artist_uid)).await;
    artist.draw_start(on, Nib::of(4, 0), (0.5, 0.9));
    artist.draw_to((0.6, 0.95));
    artist.draw_end();
    wait_for("the host has the second line", 5, || lines(&host, on).len() == 2).await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(lines(&viewer, on).len(), 1, "nothing new from someone I've blocked");

    // ---- it all goes by itself once nobody's drawing
    let quiet = Instant::now();
    wait_for("the drawings go", STAYS.as_secs() + 4, || lines(&host, on).is_empty() && lines(&viewer, on).is_empty() && lines(&artist, on).is_empty()).await;
    assert!(quiet.elapsed() > STAYS - Duration::from_secs(1) && quiet.elapsed() < STAYS + GOES + Duration::from_secs(1), "{:?}", quiet.elapsed());

    // ---- a moderator's mute stops drawing too
    host.server_mute(&key, &artist_uid, true);
    wait_for("the artist muted", 5, || artist.state().servers[0].voice.get(&by).is_some_and(|p| p.server_mute)).await;
    artist.draw_start(on, Nib::of(0, 1), (0.3, 0.3));
    artist.draw_to((0.4, 0.4));
    artist.draw_end();
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(lines(&host, on).is_empty(), "someone a moderator muted can't draw");
    host.server_mute(&key, &artist_uid, false);
    wait_for("the artist unmuted", 5, || artist.state().servers[0].voice.get(&by).is_some_and(|p| !p.server_mute)).await;

    // ---- taken back: what they drew goes at once, and no more comes
    let draw = |c: u8| {
        artist.draw_start(on, Nib::of(c, 1), (0.3, 0.3));
        artist.draw_to((0.4, 0.4));
        artist.draw_end();
    };
    draw(0);
    wait_for("drawn again", 5, || lines(&host, on).len() == 1).await;
    // (The viewer sees the artist's lines again: nothing on their board but what's drawn now.)
    viewer.unblock(&artist_uid);
    wait_for("unblocked", 5, || !viewer.state().blocked.contains(&artist_uid)).await;
    draw(0);
    wait_for("the viewer has it", 5, || lines(&viewer, on).len() == 1).await;
    // (...and the artist's pen is down, mid-line.)
    artist.draw_start(on, Nib::of(0, 1), (0.6, 0.6));
    host.answer_draw(by, false);
    assert!(lines(&host, on).is_empty(), "gone here at once");
    wait_for("the artist told", 5, || toasts(&artist).contains("turned off your drawing") && !allowed(&artist, by)).await;
    artist.draw_to((0.7, 0.7));
    wait_for("gone for the one who drew it, and the pen with it", 2, || lines(&artist, on).is_empty()).await;
    wait_for("gone for the others watching", 2, || lines(&viewer, on).is_empty()).await;
    artist.draw_to((0.8, 0.8));
    artist.draw_end();
    assert!(lines(&artist, on).is_empty(), "the pen's up");
    draw(1);
    raw(&artist);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(lines(&host, on).is_empty() && lines(&artist, on).iter().all(|l| l.color != COLORS[1].0), "nothing comes once it's taken back");

    // ---- a yes lasts for that call: the artist out of it and back in asks again
    host.answer_draw(by, true);
    wait_for("let draw again", 5, || allowed(&host, by)).await;
    artist.leave_voice();
    wait_for("the artist left", 5, || host.state().servers[0].voice.len() == 3 && !allowed(&host, by)).await;
    artist.join_voice(&key, lounge);
    wait_for("the artist back, keyed", 10, || artist.state().call.as_ref().is_some_and(|c| c.e2ee_ready) && host.state().servers[0].voice.len() == 4).await;
    let by = session(&artist);
    artist.watch(on, track::SCREEN, true);
    wait_for("watching again", 15, || artist.video_frame(share).is_some()).await;
    draw(2);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(lines(&host, on).is_empty() && !allowed(&host, by), "a yes from before isn't one now");
    artist.ask_draw(on);
    wait_for("asked anew", 5, || asked(by)).await;
    host.answer_draw(by, true);
    wait_for("let draw", 5, || allowed(&artist, by)).await;
    draw(3);
    wait_for("drawn", 5, || lines(&host, on).iter().any(|l| l.from == by && l.color == COLORS[3].0)).await;

    // ---- switched off: nobody can ask, those let no longer may, and what's drawn goes
    let mut s = host.state().settings.clone();
    s.share_draw = false;
    host.update_settings(s);
    assert!(lines(&host, on).is_empty(), "gone here at once");
    wait_for("told everyone", 5, || everyone.iter().all(|e| said_draw(e) == Some(false)) && !allowed(&artist, by)).await;
    viewer.ask_draw(on);
    wait_for("asking refused", 5, || toasts(&viewer).contains("don't take requests")).await;

    // ---- sharing again: as the sharer left it (off), and on again from the setting, for asking
    // alone (nobody's let draw)
    host.stop_screen();
    wait_for("not sharing", 5, || said_draw(&artist).is_none()).await;
    host.start_screen("test:pattern");
    wait_for("sharing again, with asking off", 10, || said_draw(&artist) == Some(false)).await;
    let mut s = host.state().settings.clone();
    s.share_draw = true;
    host.update_settings(s);
    wait_for("on again", 5, || said_draw(&artist) == Some(true)).await;
    assert!(!allowed(&host, by), "asking's on, nobody's let draw");
}

fn toasts(e: &Engine) -> String {
    e.state().toasts.iter().map(|t| t.text.clone()).collect::<Vec<_>>().join(" | ")
}
