//! A server as one is after some months, to measure Pyr in (0.16.24): a dozen members with profile
//! pictures, a soundboard full of long sounds, the server's own emoji (some of them moving), and
//! channels of photos, GIFs and talk. An empty server says little: Blue's Pyr was twice the size of one.
//!
//!   full_house --owner "<owner link>" --invite "<invite link>" --assets <folder> --dir <folder>
//!
//! `--assets`: face*.png, emoji*.png, moving*.gif (emoji that move), photo*.jpg, gif*.gif.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow, bail};
use pyr_engine::audio::{AudioInput, AudioOutput};
use pyr_engine::config::Settings;
use pyr_engine::state::ConnStatus;
use pyr_engine::{Engine, EngineOptions, soundboard};
use pyr_proto::control::ChannelId;

fn arg(name: &str) -> Result<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == name).and_then(|i| a.get(i + 1).cloned()).ok_or_else(|| anyhow!("{name} <...>"))
}

fn wait<T>(what: &str, secs: u64, mut f: impl FnMut() -> Option<T>) -> Result<T> {
    let until = Instant::now() + Duration::from_secs(secs);
    loop {
        if let Some(v) = f() {
            return Ok(v);
        }
        if Instant::now() > until {
            bail!("timed out waiting for {what}");
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn person(dir: &Path, name: &str, link: &str) -> Result<(Engine, String)> {
    let dir = dir.join(name);
    std::fs::create_dir_all(&dir)?;
    let mut cfg = pyr_engine::config::load_config(&dir);
    cfg.display_name = name.to_string();
    cfg.settings.sounds = false;
    pyr_engine::config::save_config(&dir, &cfg)?;
    let e = Engine::start(EngineOptions {
        config_dir: Some(dir),
        push_to_talk: false,
        audio: Some(Box::new(|_: &Settings| (AudioInput::Synthetic(Box::new(|b: &mut [f32]| b.fill(0.0))), AudioOutput::None))),
        ..Default::default()
    })?;
    let key = e.add_server(link).map_err(|e| anyhow!("{e}"))?;
    wait("connecting", 30, || e.state().server(&key).filter(|s| matches!(s.status, ConnStatus::Connected)).map(|_| ()))?;
    Ok((e, key))
}

/// (A server takes only so many changes a second from one person.)
fn slowly() {
    std::thread::sleep(Duration::from_millis(900));
}

/// The files in `dir` whose names start with `with`, in order.
fn files(dir: &Path, with: &str) -> Result<Vec<(String, Vec<u8>)>> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)?.flatten().map(|f| f.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(with))).collect();
    v.sort();
    v.iter().map(|p| Ok((p.file_name().unwrap().to_string_lossy().to_string(), std::fs::read(p)?))).collect()
}

fn channel(e: &Engine, key: &str, name: &str) -> Option<ChannelId> {
    e.state().server(key)?.channels.iter().find(|c| c.name.eq_ignore_ascii_case(name)).map(|c| c.id)
}

fn main() -> Result<()> {
    let (owner, invite, assets, dir) = (arg("--owner")?, arg("--invite")?, PathBuf::from(arg("--assets")?), PathBuf::from(arg("--dir")?));
    let (me, key) = person(&dir, "Rae", &owner)?;
    // A board of ten second sounds, each its own tune.
    for i in 0..24usize {
        let pcm: Vec<f32> = (0..480_000)
            .flat_map(|n| {
                let t = n as f32 / 48_000.0;
                let note = [1.0, 1.25, 1.5, 2.0][(t * 4.0) as usize % 4] * (180.0 + 20.0 * i as f32);
                let v = (t * note * std::f32::consts::TAU).sin() * 0.3 * (1.0 - (t * 4.0).fract() * 0.8);
                [v, v * 0.8]
            })
            .collect();
        me.add_sound(&key, &format!("Tune {i}"), "🎵", 0.8, soundboard::encode(&pcm)?);
        wait("a sound", 20, || me.state().server(&key).filter(|s| s.info.sounds.len() > i).map(|_| ()))?;
        slowly();
    }
    let (still, moving) = (files(&assets, "emoji")?, files(&assets, "moving")?);
    for (i, (_, b)) in still.iter().chain(&moving).enumerate() {
        me.add_emoji(&key, &format!("emoji{i}"), b.clone(), i >= still.len());
        wait("an emoji", 20, || me.state().server(&key).filter(|s| s.info.emojis.len() > i).map(|_| ()))?;
        slowly();
    }
    let emoji: Vec<String> = me.state().server(&key).map(|s| s.info.emojis.iter().map(|e| format!("<{}:{}:{}>", if e.animated { "a" } else { "" }, e.name, e.id)).collect()).unwrap_or_default();
    println!("{} sounds, {} emoji", 24, emoji.len());

    let mut all = Vec::new();
    for (i, (_, face)) in files(&assets, "face")?.into_iter().enumerate() {
        let (e, k) = person(&dir, &format!("Friend {}", i + 1), &invite)?;
        e.set_avatar(Some(face));
        all.push((e, k));
    }
    let (general, clips) = wait("the channels", 20, || channel(&me, &key, "General").zip(channel(&me, &key, "Links and clips")))?;
    let (photos, gifs) = (files(&assets, "photo")?, files(&assets, "gif")?);
    let talk = ["did you see that last round?", "brb, dinner", "ok who's on tonight", "that one's going on the board", "**huge**", "lol no way", "I can't believe that worked", "same time tomorrow?"];
    let (mut photo, mut gif) = (photos.into_iter(), gifs.into_iter());
    for n in 0..160usize {
        let (e, k) = &all[n % all.len()];
        let ch = if n % 4 == 3 { clips } else { general };
        let text = format!("{} {} {}", talk[n % talk.len()], emoji[n % emoji.len()], if n % 3 == 0 { "🔥🎉" } else { "" });
        let with = match n % 4 {
            1 => photo.next(),
            3 => gif.next(),
            _ => None,
        };
        let had = with.is_some();
        e.send_message_with(k, ch, &text, None, with.into_iter().collect(), None);
        std::thread::sleep(Duration::from_millis(if had { 400 } else { 130 }));
    }
    std::thread::sleep(Duration::from_secs(5));
    let there = |ch| me.state().server(&key).and_then(|s| s.logs.get(&ch).map(|l| (l.messages.len(), l.messages.iter().map(|m| m.attachments.len()).sum::<usize>())));
    println!("General {:?}, clips {:?} (messages, pictures)", there(general), there(clips));
    // (They stay for the rest of the evening: their names in the list, and their pictures.)
    if std::env::args().any(|a| a == "--stay") {
        loop {
            std::thread::sleep(Duration::from_secs(60));
        }
    }
    Ok(())
}
