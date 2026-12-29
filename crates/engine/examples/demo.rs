//! A demo community, for screenshots (the README's): a server with channels, roles, an icon
//! and its own emoji, and four friends with profile pictures who've been chatting, reacting,
//! sending a picture, adding you as a friend and messaging you. Then, with `live`, they stay
//! online and sit in voice: one with a camera, one sharing a screen, one talking.
//!
//!   pyr-server --data /tmp/demo-server --name "Firelit Friends" --public-host 127.0.0.1 \
//!       --bind 127.0.0.1:7791 run
//!   cargo run -p pyr-engine --example demo -- setup --owner "<owner link>" \
//!       --invite "<invite link>" --me <app profile config folder> --assets <folder>
//!   cargo run -p pyr-engine --example demo -- live --invite "<invite link>" --assets <folder>
//!   cargo run -p pyr-engine --example demo -- call --invite "<invite link>" --to Friend \
//!       [--from Mara] [--with Theo,Rae] [--video] [--seconds 120]
//!
//!   cargo run -p pyr-engine --example demo -- pickup --invite "<invite link>" --who Theo,Rae \
//!       [--decline Rae] [--after 4] [--seconds 120]
//!   cargo run -p pyr-engine --example demo -- say --invite "<invite link>" --to Friend \
//!       [--from Mara] [--with Theo,Rae] --text "<message>"
//!   cargo run -p pyr-engine --example demo -- ears --invite "<invite link>" --of Friend --out <file> \
//!       [--seconds 600]
//!
//! `call`: one of the friends calls someone in a direct message (with `--with`, the group of
//! them all, made if there isn't one), and stays in the call for a while. `pickup`: some of the friends come online and
//! answer calls ringing for them (or, the ones in `--decline`, say no), a few seconds after
//! they start ringing (`--after`, and two more for each one after the first). `ears`: one more sits in the
//! Lounge and writes down how loud they hear one of the others, ten times a second (for trials of push to talk).
//!
//! `setup` also has Sam join once (so someone's offline).
//!
//! `--me` is the config folder of the app profile the screenshots are taken with: `setup`
//! uses its identity to make the server as its owner ("Friend"), so run it before opening
//! that profile. `--assets` holds friend.png, mara.png, theo.png, rae.png, kai.png (profile
//! pictures), icon.png (the server's icon), campfire.png (an emoji) and lake.jpg (a photo).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use pyr_engine::audio::{AudioInput, AudioOutput};
use pyr_engine::config::{Config, NoiseSuppression, Settings};
use pyr_engine::state::ConnStatus;
use pyr_engine::{Engine, EngineOptions};
use pyr_proto::control::{ChannelId, ChannelKind, MessageId, perm};

const FRIENDS: [&str; 4] = ["Mara", "Theo", "Rae", "Kai"];

fn arg(name: &str) -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == name).and_then(|i| a.get(i + 1).cloned())
}

/// Waits for `f` to give something.
fn wait<T>(what: &str, secs: u64, mut f: impl FnMut() -> Option<T>) -> Result<T> {
    let until = Instant::now() + Duration::from_secs(secs);
    loop {
        if let Some(v) = f() {
            return Ok(v);
        }
        if Instant::now() > until {
            bail!("timed out waiting for {what}");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Someone, in `dir`; `voice`: their "microphone" talks with a tone now and then.
fn person(dir: &Path, name: &str, voice: Option<f32>) -> Result<Engine> {
    person_with_ears(dir, name, voice, None)
}

/// The time of day (UTC, as Pyr's own log has it).
fn clock() -> String {
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() % 86_400_000);
    format!("{:02}:{:02}:{:02}.{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

/// The same; `hears`: how loud what they hear is goes into that file, ten times a second.
fn person_with_ears(dir: &Path, name: &str, voice: Option<f32>, hears: Option<PathBuf>) -> Result<Engine> {
    std::fs::create_dir_all(dir)?;
    let mut cfg = pyr_engine::config::load_config(dir);
    cfg.display_name = name.to_string();
    cfg.settings = Settings {
        noise_suppression: NoiseSuppression::Off,
        vad_auto: false,
        vad_threshold_db: -45.0,
        echo_cancellation: false,
        auto_gain: false,
        camera_device: Some("test:camera".into()),
        sounds: false,
        ..cfg.settings
    };
    pyr_engine::config::save_config(dir, &Config { ..cfg })?;
    let tone = voice.unwrap_or(0.0);
    Engine::start(EngineOptions {
        config_dir: Some(dir.to_path_buf()),
        push_to_talk: false,
        audio: Some(Box::new(move |_s: &Settings| {
            let mut n = 0u64;
            let input = AudioInput::Synthetic(Box::new(move |buf: &mut [f32]| {
                for v in buf.iter_mut() {
                    let t = n as f32 / 48_000.0;
                    let on = tone > 0.0 && (t % 4.0) < 2.2;
                    let f = tone * (1.0 + 0.03 * (t * 5.0).sin());
                    *v = if on { (t * f * std::f32::consts::TAU).sin() * 0.15 } else { 0.0 };
                    n += 1;
                }
            }));
            let Some(to) = hears.clone() else { return (input, AudioOutput::None) };
            let (mut sum, mut n) = (0.0f64, 0usize);
            let ears = AudioOutput::Synthetic(Box::new(move |x| {
                sum += x.iter().map(|v| f64::from(*v) * f64::from(*v)).sum::<f64>();
                n += x.len();
                // (Two channels, 48,000 a second.)
                if n >= 9_600 {
                    use std::io::Write;
                    let db = 10.0 * (sum / n as f64).max(1e-9).log10();
                    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&to) {
                        let _ = writeln!(f, "{} {db:.1}", clock());
                    }
                    (sum, n) = (0.0, 0);
                }
            }));
            (input, ears)
        })),
        ..Default::default()
    })
}

/// Joins the server in `link` (or finds it, if already joined) and waits until connected.
fn join(e: &Engine, link: &str) -> Result<String> {
    let key = match e.add_server(link) {
        Ok(k) => k,
        Err(_) => e.state().servers.first().map(|s| s.key.clone()).ok_or_else(|| anyhow!("couldn't join"))?,
    };
    wait("connecting", 30, || e.state().server(&key).filter(|s| matches!(s.status, ConnStatus::Connected)).map(|_| ()))?;
    Ok(key)
}

fn channel(e: &Engine, key: &str, name: &str) -> Option<ChannelId> {
    e.state().server(key)?.channels.iter().find(|c| c.name.eq_ignore_ascii_case(name)).map(|c| c.id)
}

fn uid_of(e: &Engine, key: &str, name: &str) -> Option<String> {
    e.state().server(key)?.members.values().find(|m| m.name == name).map(|m| m.user_id.clone())
}

/// Says something in `ch` and returns the message once it's there.
fn say(e: &Engine, key: &str, ch: ChannelId, text: &str, reply_to: Option<MessageId>) -> Result<MessageId> {
    let me = e.state().my_uid.clone();
    let before = e.state().server(key).and_then(|s| s.logs.get(&ch)).map(|l| l.messages.len()).unwrap_or(0);
    e.send_message(key, ch, text, reply_to);
    let id = wait("the message", 15, || {
        let st = e.state();
        let log = st.server(key)?.logs.get(&ch)?;
        (log.messages.len() > before).then(|| log.messages.iter().rev().find(|m| m.author == me && m.content == text).map(|m| m.id)).flatten()
    })?;
    // (Servers limit how fast one person posts.)
    std::thread::sleep(Duration::from_millis(1300));
    Ok(id)
}

fn png(assets: &Path, name: &str) -> Result<Vec<u8>> {
    std::fs::read(assets.join(name)).with_context(|| format!("{}", assets.join(name).display()))
}

fn dir_of(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("pyr-demo-{}", name.to_lowercase()))
}

fn setup() -> Result<()> {
    let owner = arg("--owner").ok_or_else(|| anyhow!("--owner <owner link>"))?;
    let invite = arg("--invite").ok_or_else(|| anyhow!("--invite <invite link>"))?;
    let me_dir = PathBuf::from(arg("--me").ok_or_else(|| anyhow!("--me <app profile config folder>"))?);
    let assets = PathBuf::from(arg("--assets").ok_or_else(|| anyhow!("--assets <folder>"))?);

    // You ("Friend"), the owner: the server's look, channels, roles and emoji.
    let me = person(&me_dir, "Friend", None)?;
    me.set_avatar(Some(png(&assets, "friend.png")?));
    let key = join(&me, &owner)?;
    me.set_server_icon(&key, Some(png(&assets, "icon.png")?));
    me.add_emoji(&key, "campfire", png(&assets, "campfire.png")?, false);
    me.create_channel(&key, "📜 Patch notes", ChannelKind::Text);
    if channel(&me, &key, "Gaming").is_none() {
        me.create_channel(&key, "Gaming", ChannelKind::Voice);
    }
    wait("channels", 10, || channel(&me, &key, "📜 Patch notes").and(channel(&me, &key, "Gaming")))?;
    let general = channel(&me, &key, "General").ok_or_else(|| anyhow!("no #General"))?;
    me.update_channel(&key, general, None, Some("Say hi! Game night is Fridays at 8.".into()));
    me.create_role(&key, "Moderators", 0x6cc070, perm::MANAGE_MESSAGES | perm::KICK | perm::MANAGE_EMOJI, true);
    me.create_role(&key, "Crew", 0xffa94d, 0, false);
    let role = |name: &str| me.state().server(&key).and_then(|s| s.roles.iter().find(|r| r.name == name).map(|r| r.id));
    let (mods, crew) = wait("roles", 10, || role("Moderators").zip(role("Crew")))?;
    let campfire = wait("the emoji", 10, || {
        me.state().server(&key).and_then(|s| s.info.emojis.iter().find(|e| e.name == "campfire").map(|e| format!("<:campfire:{}>", e.id)))
    })?;

    // The friends, with their pictures.
    let mut friends = Vec::new();
    for name in FRIENDS {
        let e = person(&dir_of(name), name, None)?;
        e.set_avatar(Some(png(&assets, &format!("{}.png", name.to_lowercase()))?));
        let k = join(&e, &invite)?;
        friends.push((name, e, k));
    }
    let f = |n: &str| &friends.iter().find(|x| x.0 == n).expect("a friend").1;
    for n in FRIENDS {
        wait("everyone", 15, || uid_of(&me, &key, n))?;
    }
    // Sam joined once and is offline (no picture).
    let sam = person(&dir_of("Sam"), "Sam", None)?;
    join(&sam, &invite)?;
    wait("Sam", 15, || uid_of(&me, &key, "Sam"))?;
    sam.shutdown();
    me.set_member_roles(&key, &uid_of(&me, &key, "Mara").unwrap(), vec![mods]);
    for n in ["Theo", "Rae"] {
        me.set_member_roles(&key, &uid_of(&me, &key, n).unwrap(), vec![crew]);
    }
    let me_uid = me.state().my_uid.clone();
    let (mara, theo, rae, kai) = (f("Mara"), f("Theo"), f("Rae"), f("Kai"));

    // An evening in #General.
    say(mara, &key, general, "Game night Friday? I set up the **Gaming** voice channel 🎉", None)?;
    say(mara, &key, general, "Bracket is in #Links and clips, sign up by Thursday", None)?;
    let sharp = say(theo, &key, general, "The screen share in here is *so* much sharper than Discord's free tier", None)?;
    for e in [mara, rae, &me] {
        e.react(&key, sharp, "🔥", true);
    }
    kai.react(&key, sharp, "💯", true);
    say(theo, &key, general, "Hosting is one command: `pyr-server --public-host play.example.com`", None)?;
    let before = rae.state().server(&key).and_then(|s| s.logs.get(&general)).map(|l| l.messages.len()).unwrap_or(0);
    rae.send_message_with(&key, general, "Sunset at the lake last weekend 🌅", None, vec![("lake.jpg".into(), png(&assets, "lake.jpg")?)], None);
    let photo = wait("the photo", 30, || {
        let st = rae.state();
        let log = st.server(&key)?.logs.get(&general)?;
        (log.messages.len() > before).then(|| log.messages.iter().rev().find(|m| !m.attachments.is_empty()).map(|m| m.id)).flatten()
    })?;
    std::thread::sleep(Duration::from_millis(1300));
    me.react(&key, photo, &campfire, true);
    kai.react(&key, photo, &campfire, true);
    mara.react(&key, photo, "😍", true);
    say(kai, &key, general, "that sky though 😍 wallpaper material", Some(photo))?;
    let omw = say(rae, &key, general, "@Friend joining Lounge in 5, grabbing headphones", None)?;
    say(&me, &key, general, "On my way! Hosting tips are in the README :)", Some(omw))?;

    // Elsewhere, unread.
    if let Some(links) = channel(mara, &key, "Links and clips") {
        say(mara, &key, links, "Friday bracket: reply here to sign up 👇", None)?;
    }
    if let Some(notes) = channel(theo, &key, "📜 Patch notes") {
        say(theo, &key, notes, "@Friend 0.8.0 is out: we're Pyr now, and invites are short pyr.gg links", None)?;
    }

    // Friends: Rae and Kai (accepted), Theo (waiting for you), and Mara messages you.
    for e in [rae, kai, theo] {
        e.add_friend(&me_uid);
    }
    for n in ["Rae", "Kai"] {
        let uid = uid_of(&me, &key, n).unwrap();
        wait("a friend request", 10, || me.state().relation(&uid).map(|_| ()))?;
        me.accept_friend(&uid);
    }
    mara.open_dm(&key, &me_uid);
    let (_, dm) = wait("a conversation", 10, || mara.take_opened_dm())?;
    say(mara, &key, dm, "you still up for game night? 🎮", None)?;
    say(mara, &key, dm, "I'll bring the snacks this time", None)?;
    wait("Friend sees it", 10, || me.state().server(&key).and_then(|s| s.dm(dm)).map(|_| ()))?;
    say(&me, &key, dm, "yes! count me in 🍿", None)?;
    say(mara, &key, dm, "perfect, see you Friday", None)?;

    std::thread::sleep(Duration::from_secs(2));
    println!("demo: set up {key}");
    for (_, e, _) in &friends {
        e.shutdown();
    }
    me.shutdown();
    Ok(())
}

/// The friends online: Theo sharing his screen, Mara (with her camera on, given `--camera`)
/// and Rae talking, in Lounge; Kai just online.
fn live() -> Result<()> {
    let invite = arg("--invite").ok_or_else(|| anyhow!("--invite <invite link>"))?;
    let secs: u64 = arg("--seconds").and_then(|s| s.parse().ok()).unwrap_or(600);
    let mut people = Vec::new();
    for (name, tone) in [("Mara", None), ("Theo", None), ("Rae", Some(300.0)), ("Kai", None)] {
        let e = person(&dir_of(name), name, tone)?;
        let key = join(&e, &invite)?;
        // (What they say they're up to.)
        match name {
            "Mara" => e.say_custom_status(Some("Best soup of my life this week 🍜"), None),
            "Theo" => e.say_custom_status(Some("building a boat in the garage, send help and also a longer garage"), None),
            _ => {}
        }
        people.push((name, e, key));
    }
    for (name, e, key) in &people {
        if *name == "Kai" {
            continue;
        }
        let lounge = channel(e, key, "Lounge").ok_or_else(|| anyhow!("no Lounge"))?;
        e.join_voice(key, lounge);
        wait("voice", 15, || e.state().call.as_ref().map(|_| ()))?;
        match *name {
            "Mara" if std::env::args().any(|a| a == "--camera") => e.start_camera(),
            "Theo" => {
                e.set_mute(true);
                // (720p30: what a small test machine keeps up with while it also draws the app.)
                let mut s = e.state().settings.clone();
                s.screen_preset = pyr_engine::config::ScreenPreset::Saver;
                e.update_settings(s);
                e.start_screen("test:pattern")
            }
            _ => {}
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    if std::env::args().any(|a| a == "--boards") {
        let of = |n: &str| people.iter().find(|p| p.0 == n).map(|p| &p.1).unwrap();
        plan_on_a_board(of("Mara"), of("Rae"), arg("--picture").and_then(|p| std::fs::read(p).ok()))?;
    }
    println!("demo: live for {secs} s");
    // (Whoever asks to draw on their screen may.)
    let until = std::time::Instant::now() + Duration::from_secs(secs);
    while std::time::Instant::now() < until {
        for (_, e, _) in &people {
            let asks: Vec<_> = e.state().servers.iter().flat_map(|s| s.draw_asks.iter().map(|a| a.0)).collect();
            asks.into_iter().for_each(|who| e.answer_draw(who, true));
        }
        if std::env::args().any(|a| a == "--boards") {
            scribble(&people[2].1, until);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Ok(())
}

/// Something on Mara's whiteboard: a plan for the weekend, `picture` on it.
fn plan_on_a_board(mara: &Engine, rae: &Engine, picture: Option<Vec<u8>>) -> Result<()> {
    use pyr_engine::ink::Shape;
    use pyr_engine::whiteboard::Do;
    use pyr_proto::whiteboard::{ASPECT, Body};
    let me = |e: &Engine| e.state().call.as_ref().map(|c| c.session).unwrap();
    let on = me(mara);
    let put = |e: &Engine, at, body| e.board_do(on, vec![Do::Step, Do::Put { id: e.board_id(me(e)), at, k: 1.0, body }]);
    let (ink, red, green, blue) = ([0x1c, 0x19, 0x21], [0xf0, 0x2d, 0x4b], [0x17, 0xb3, 0x5a], [0x2f, 0x7b, 0xff]);
    let shape = |e: &Engine, s: Shape, a, b, rgb| put(e, (0.0, 0.0), Body::Line { rgb, size: 70, points: s.points(a, b, ASPECT, pyr_engine::ink::thick(70), false) });
    let words = |e: &Engine, at, rgb, size, text: &str| put(e, at, Body::Words { rgb, size, text: text.into() });
    std::thread::sleep(Duration::from_secs(1));
    words(mara, (0.05, 0.06), ink, 125, "Boat day!");
    for (x, c, t) in [(0.05, blue, "Garage\n9:00"), (0.31, green, "Lake\n10:30"), (0.57, red, "Soup\n13:00")] {
        shape(mara, Shape::Box, (x, 0.3), (x + 0.17, 0.52), c);
        words(mara, (x + 0.022, 0.335), c, 75, t);
    }
    shape(mara, Shape::Arrow, (0.23, 0.41), (0.3, 0.41), ink);
    shape(mara, Shape::Arrow, (0.49, 0.41), (0.56, 0.41), ink);
    shape(rae, Shape::Ring, (0.29, 0.25), (0.5, 0.57), red);
    words(rae, (0.33, 0.64), red, 75, "who brings\nthe paddles??");
    if let Some(bytes) = picture {
        mara.board_do(on, vec![Do::Step, Do::Picture { id: mara.board_id(on), bytes: Arc::new(bytes), at: (0.66, 0.62), wide: 0.28, aspect: 16.0 / 9.0 }]);
    }
    Ok(())
}

/// `e` draws a wave on the board of whoever came last, over and over.
fn scribble(e: &Engine, until: std::time::Instant) {
    use pyr_engine::whiteboard::Do;
    use pyr_proto::whiteboard::Body;
    let (me, to) = {
        let st = e.state();
        let Some(me) = st.call.as_ref().map(|c| c.session) else { return };
        let Some(to) = st.servers.iter().flat_map(|s| s.voice.iter().map(|v| *v.0)).max().filter(|s| *s > me) else { return };
        (me, to)
    };
    let left = until.saturating_duration_since(std::time::Instant::now()).as_secs_f32();
    let id = e.board_id(me);
    let y = 0.78 + (left * 0.37).fract() * 0.12;
    let point = |i: u32| (0.55 + i as f32 * 0.004, y + (i as f32 * 0.35).sin() * 0.03);
    e.board_do(to, vec![Do::Step, Do::Put { id, at: (0.0, 0.0), k: 1.0, body: Body::Line { rgb: [0xa2, 0x4b, 0xff], size: 90, points: vec![point(0)] } }]);
    for i in 1..90 {
        e.board_do(to, vec![Do::More { id, points: vec![point(i)] }]);
        std::thread::sleep(Duration::from_millis(33));
    }
    std::thread::sleep(Duration::from_secs(2));
    e.board_do(to, vec![Do::Undo]);
}

/// One of the friends calls someone (a direct message, or a group with `--with`).
fn call() -> Result<()> {
    let invite = arg("--invite").ok_or_else(|| anyhow!("--invite <invite link>"))?;
    let to = arg("--to").ok_or_else(|| anyhow!("--to <name>"))?;
    let from = arg("--from").unwrap_or_else(|| "Mara".into());
    let secs: u64 = arg("--seconds").and_then(|s| s.parse().ok()).unwrap_or(120);
    let video = std::env::args().any(|a| a == "--video");
    let e = person(&dir_of(&from), &from, Some(330.0))?;
    let key = join(&e, &invite)?;
    let them = uid_of(&e, &key, &to).ok_or_else(|| anyhow!("nobody called {to}"))?;
    let place = match arg("--with") {
        Some(more) => {
            let mut members = vec![them];
            for n in more.split(',') {
                members.push(uid_of(&e, &key, n.trim()).ok_or_else(|| anyhow!("nobody called {n}"))?);
            }
            // The group of just them (and us) if there's one already, else a new one.
            let me = e.state().my_uid.clone();
            let same = |g: &pyr_proto::control::Group| g.members.len() == members.len() + 1 && g.members.iter().all(|m| *m == me || members.contains(m));
            let found = e.state().server(&key).and_then(|s| s.groups.iter().find(|g| same(g)).map(|g| g.id));
            match found {
                Some(id) => id,
                None => {
                    e.create_group(&key, members, None, None);
                    wait("the group", 15, || e.take_opened_dm())?.1
                }
            }
        }
        None => {
            e.open_dm(&key, &them);
            wait("the conversation", 15, || e.take_opened_dm())?.1
        }
    };
    e.start_dm_call(&key, place, video);
    wait("in the call", 15, || e.state().call.as_ref().map(|_| ()))?;
    println!("demo: {from} is calling {to} for {secs} s");
    std::thread::sleep(Duration::from_secs(secs));
    e.leave_voice();
    std::thread::sleep(Duration::from_millis(500));
    Ok(())
}

/// One of the friends sends someone a direct message (`--text`), or (`--with`) a message to the
/// group of them all.
fn say_dm() -> Result<()> {
    let invite = arg("--invite").ok_or_else(|| anyhow!("--invite <invite link>"))?;
    let to = arg("--to").ok_or_else(|| anyhow!("--to <name>"))?;
    let from = arg("--from").unwrap_or_else(|| "Mara".into());
    let text = arg("--text").ok_or_else(|| anyhow!("--text <message>"))?;
    let e = person(&dir_of(&from), &from, None)?;
    let key = join(&e, &invite)?;
    let them = uid_of(&e, &key, &to).ok_or_else(|| anyhow!("nobody called {to}"))?;
    let dm = match arg("--with") {
        // The group of them all (and us), which must be there already.
        Some(more) => {
            let mut members = vec![them];
            for n in more.split(',') {
                members.push(uid_of(&e, &key, n.trim()).ok_or_else(|| anyhow!("nobody called {n}"))?);
            }
            let me = e.state().my_uid.clone();
            let same = |g: &pyr_proto::control::Group| g.members.len() == members.len() + 1 && g.members.iter().all(|m| *m == me || members.contains(m));
            e.state().server(&key).and_then(|s| s.groups.iter().find(|g| same(g)).map(|g| g.id)).ok_or_else(|| anyhow!("no such group"))?
        }
        None => {
            e.open_dm(&key, &them);
            wait("the conversation", 15, || e.take_opened_dm())?.1
        }
    };
    e.send_message(&key, dm, &text, None);
    std::thread::sleep(Duration::from_secs(2));
    println!("demo: {from} told {to}: {text}");
    e.shutdown();
    Ok(())
}

/// Some of the friends answer calls ringing for them (or say no).
fn pickup() -> Result<()> {
    let invite = arg("--invite").ok_or_else(|| anyhow!("--invite <invite link>"))?;
    let who = arg("--who").ok_or_else(|| anyhow!("--who <names>"))?;
    let decline: Vec<String> = arg("--decline").map(|d| d.split(',').map(|n| n.trim().to_string()).collect()).unwrap_or_default();
    let after: u64 = arg("--after").and_then(|s| s.parse().ok()).unwrap_or(4);
    let secs: u64 = arg("--seconds").and_then(|s| s.parse().ok()).unwrap_or(120);
    let mut people = Vec::new();
    for (i, name) in who.split(',').map(str::trim).enumerate() {
        let e = person(&dir_of(name), name, Some(260.0 + 45.0 * i as f32))?;
        join(&e, &invite)?;
        people.push((name.to_string(), e));
    }
    println!("demo: {who} picking up calls for {secs} s");
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        for (i, (name, e)) in people.iter().enumerate() {
            let ringing = e.state().incoming_calls.first().cloned();
            if let Some(c) = ringing.filter(|c| c.since.elapsed() >= Duration::from_secs(after + 2 * i as u64)) {
                if decline.contains(name) {
                    e.decline_call(&c.server_key, c.channel_id);
                    println!("demo: {name} said no");
                } else {
                    e.answer_call(&c.server_key, c.channel_id, false);
                    println!("demo: {name} answered");
                }
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    for (_, e) in &people {
        e.leave_voice();
    }
    std::thread::sleep(Duration::from_millis(500));
    Ok(())
}

/// One more in the Lounge, who hears one of the others and nobody else, and writes down how loud.
fn ears() -> Result<()> {
    let invite = arg("--invite").ok_or_else(|| anyhow!("--invite <invite link>"))?;
    let of = arg("--of").ok_or_else(|| anyhow!("--of <name>"))?;
    let out = arg("--out").ok_or_else(|| anyhow!("--out <file>"))?;
    let secs: u64 = arg("--seconds").and_then(|s| s.parse().ok()).unwrap_or(600);
    let e = person_with_ears(&dir_of("Ears"), "Ears", None, Some(out.into()))?;
    let key = join(&e, &invite)?;
    let lounge = channel(&e, &key, "Lounge").ok_or_else(|| anyhow!("no Lounge"))?;
    e.join_voice(&key, lounge);
    wait("voice", 15, || e.state().call.as_ref().map(|_| ()))?;
    println!("demo: listening to {of} for {secs} s");
    let until = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < until {
        let others: Vec<String> = e.state().server(&key).map(|s| s.members.values().filter(|m| m.name != of).map(|m| m.user_id.clone()).collect()).unwrap_or_default();
        others.iter().for_each(|who| e.set_user_volume(who, 0.0));
        std::thread::sleep(Duration::from_secs(1));
    }
    Ok(())
}

fn main() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("setup") => setup(),
        Some("live") => live(),
        Some("call") => call(),
        Some("pickup") => pickup(),
        Some("say") => say_dm(),
        Some("ears") => ears(),
        _ => bail!("usage: demo setup|live|call|pickup|say|ears …"),
    }
}
