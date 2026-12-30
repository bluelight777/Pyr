#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! Pyr desktop app.

mod app;
mod audit;
mod appearance;
mod autostart;
mod board_art;
mod board_volume;
mod by_name;
mod calls;
mod casino;
mod chat;
mod compact;
mod connector;
mod corner_invites;
mod create;
mod cursor_sets;
mod custom_status;
#[cfg(debug_assertions)]
mod dev_film;
#[cfg(debug_assertions)]
mod dev_times;
mod dialogs;
mod draw;
mod icon_art;
mod icons;
mod links;
#[cfg(feature = "shots")]
mod shots;
mod avatar_edit;
mod emoji;
mod esc;
mod emoji_picker;
mod films;
mod songs;
mod fixes;
mod forward;
mod gallery;
mod game_notice;
#[cfg(windows)]
mod goes_on;
#[cfg(debug_assertions)]
mod heap;
mod game_bridge;
mod giphy;
mod graphics;
mod klipy;
mod glide;
mod held;
mod home;
mod soundboard;
mod sounds;
mod spell;
mod images;
mod tips;
mod titlebar;
mod instance;
mod invites;
mod join_card;
#[cfg(all(test, target_os = "linux"))]
mod kit;
mod updating;
mod looks;
mod markdown;
mod menu;
mod meter;
mod mixer;
mod moving;
mod noise_card;
mod ringtone;
mod server_card;
mod server_gifs;
mod server_menu;
mod pieces;
mod popped;
mod place;
mod play_invites;
mod plugins;
mod polls;
mod props;
mod quick_voice;
mod poker;
mod sections;
mod select;
mod settings;
mod share_note;
mod share_picker;
mod stage;
mod studio;
mod terminal;
mod textbox;
mod theme;
#[cfg(windows)]
mod tray;
#[cfg(any(windows, test))]
mod tray_fire;
mod trust;
mod tube;

/// The icon by the clock is Windows-only for now; elsewhere the close button quits as before.
#[cfg(not(windows))]
mod tray {
    pub struct Tray;
    pub fn is_active() -> bool {
        false
    }
    pub fn available() -> bool {
        false
    }
    pub fn ensure_icon() -> bool {
        false
    }
    pub fn notify(_title: &str, _text: &str) {}
    pub fn clicked_note() -> Option<(String, pyr_proto::control::ChannelId)> {
        None
    }
    pub fn hide_main() {}
    pub fn prepare_exit() {}
}
mod trail;
mod unread;
/// (eframe's schedule of the window's redraws, here for its tests: see vendor/eframe/PYR.md.)
#[cfg(test)]
#[path = "../../../vendor/eframe/src/native/redraws.rs"]
mod eframes_redraws;
/// (And when it opens the graphics card again after it went away.)
#[cfg(test)]
#[path = "../../../vendor/eframe/src/native/away.rs"]
mod eframes_away;
/// (And that egui rests while the mouse only goes over the window: see vendor/egui/PYR.md.)
#[cfg(test)]
mod eguis_rest;
mod update;
// (0.16.7) Pyr in your home folder on Linux, updating itself without a password.
#[cfg(target_os = "linux")]
mod home_install;
mod quick;
mod update_chip;
mod watchdog;
mod webview;
mod youtube;
mod whiteboard;
mod zoom;

use std::sync::Arc;

use eframe::egui;
use pyr_engine::{Engine, EngineOptions};

fn main() -> eframe::Result<()> {
    // (Before there's anything in memory, or a second thread.)
    pyr_engine::rest::big_ones_alone();
    // (Development: a page of drawn pieces to check by eye, instead of Pyr.)
    if let Some(which) = std::env::var_os("PYR_DEV_GALLERY") {
        return gallery::run(which.to_string_lossy().into_owned());
    }
    let mut profile: Option<String> = None;
    let mut join: Option<String> = None;
    let mut renderer: Option<String> = pyr_proto::env_var("RENDERER");
    let mut quit = false;
    let mut autostart = false;
    let mut reopened: u32 = 0;
    // Invite links: pyr://, and the scheme from before the rename (both open Pyr).
    let link_prefixes = [format!("{}://", pyr_proto::APP_ID), pyr_proto::legacy::SCHEME.to_string()];
    let is_link = |a: &str| link_prefixes.iter().any(|p| a.get(..p.len()).is_some_and(|x| x.eq_ignore_ascii_case(p)));
    let all: Vec<String> = std::env::args().skip(1).collect();
    // Opened for an invite link (the pyr:// handler): that link is all we take, so nothing
    // smuggled into the link can pass as a command-line option.
    let all = match all.iter().find(|a| is_link(a)) {
        Some(link) => vec![link.clone()],
        None => all,
    };
    let mut args = all.into_iter();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--profile" => profile = args.next(),
            "--join" => join = args.next(),
            "--renderer" => renderer = args.next(),
            "--quit" => quit = true,
            // Started by Windows at sign-in (see autostart.rs).
            "--autostart" => autostart = true,
            // Started again after the graphics card went away under the window (how many
            // times in a row), see `relaunch`.
            "--reopened" => reopened = args.next().and_then(|n| n.parse().ok()).unwrap_or(1),
            // (0.16.7) install.sh, once Pyr is in your home folder: the apps menu's entry, its
            // icon, pyr:// invite links and `pyr` in a terminal (the updater does the same after
            // every update). Never opens a window; that it runs at all says Pyr can start here.
            #[cfg(target_os = "linux")]
            "--integrate" => {
                let Some(root) = home_install::running() else {
                    eprintln!("This Pyr isn't in your home folder (install.sh puts it there).");
                    std::process::exit(2);
                };
                for note in home_install::integrate(&root) {
                    eprintln!("Couldn't set up {note}");
                }
                return Ok(());
            }
            "--help" | "-h" => {
                println!("{} — voice, video, screen share and chat\n", pyr_proto::APP_NAME);
                println!("  --profile NAME   use a separate identity (run two copies on one PC)");
                println!("  --join LINK      join a server from an invite link on start");
                println!("  --renderer {}wgpu|glow", if cfg!(windows) { "dx12|" } else { "" });
                println!("  --quit           ask a running Pyr to quit (the installer uses this)");
                return Ok(());
            }
            other if is_link(other) => join = Some(other.to_string()),
            _ => {}
        }
    }
    // A profile is a plain name, never a path.
    let profile = profile.filter(|p| pyr_engine::config::valid_profile(p));
    // One copy per profile: a second launch (say, from clicking an invite link) passes its
    // link to the copy that's already open and quits.
    let config_dir = pyr_engine::config::config_dir(profile.as_deref());
    if quit {
        // Before replacing files, the installer asks a running copy (which may be hidden in
        // the tray) to quit, and waits for it. Never opens a window.
        #[cfg(windows)]
        tray::quit_running(&config_dir);
        return Ok(());
    }
    // The first start after the rename: the settings, identity and plugins from before come over.
    let migrated = pyr_engine::config::migrate_from_old_name();
    let came_over = migrated.iter().any(|m| m.starts_with(pyr_engine::config::COPIED_SETTINGS));
    let handoff = match instance::start(&config_dir, join.as_deref()) {
        instance::Start::First { lock, handoff } => {
            instance::hold(lock);
            handoff
        }
        instance::Start::AlreadyRunning => {
            // Bring the running copy's window back, even from the tray. It picks up our
            // invite link (if any) from the handoff file once its window is showing.
            #[cfg(windows)]
            tray::show_running(&config_dir);
            return Ok(());
        }
    };
    REOPENED.store(reopened, std::sync::atomic::Ordering::Relaxed);
    // (From here on: see `in_a_row`.)
    images::clock();
    let log_path = init_logging(profile.as_deref());
    install_crash_report(log_path.clone());
    #[cfg(windows)]
    if at_an_ordinary_priority() {
        tracing::info!("started at a low priority (by what started it): at the ordinary one now");
    }
    #[cfg(debug_assertions)]
    heap::say();
    for m in &migrated {
        tracing::info!("from before the rename: {m}");
    }
    // Claude's settings that started the connector from before the rename start Pyr's now (your own identity
    // only, never a test profile's).
    if profile.is_none()
        && !pyr_proto::env_set("HOME")
        && let Some(exe) = connector::connector()
    {
        let args = connector::args(&config_dir);
        for c in connector::claude_configs() {
            match connector::migrate_from_old_name(&c, &exe, &args) {
                Ok(true) => tracing::info!("Claude's settings ({}) start Pyr's connector now (instead of the one from before the rename)", c.display()),
                Ok(false) => {}
                Err(e) => tracing::warn!("couldn't move Claude's settings over from the connector from before the rename: {e}"),
            }
        }
    }

    let title = match &profile {
        Some(p) => format!("{} ({p})", pyr_proto::APP_NAME),
        None => pyr_proto::APP_NAME.to_string(),
    };
    // Opening with Windows follows the setting (only for your own identity, not test profiles).
    let start_settings = pyr_engine::config::load_config(&config_dir).settings;
    if profile.is_none() && !pyr_proto::env_set("HOME") {
        autostart::apply(start_settings.start_with_windows);
    }
    if autostart {
        watchdog::started_with_windows();
    }
    // Started with Windows: stay in the tray (the icon opens the window), like Discord.
    let hidden = autostart && cfg!(windows) && start_settings.start_hidden;
    // (As big as it was left: the full window, or compact mode's slim one.)
    // (0.16.29: and the full one where it was left, maximized if it was.)
    let left = place::read(&config_dir).filter(|_| !start_settings.compact);
    let viewport = place::window(compact::window(&start_settings), left)
        .with_visible(!hidden)
        .with_title(&title)
        // Windows: Pyr's own dark title strip (titlebar.rs) is the window's frame, in place of the white one.
        .with_decorations(!titlebar::is_the_frame())
        .with_app_id(pyr_proto::APP_ID)
        .with_icon(Arc::new(theme::app_icon()));

    // The graphics card, opened one way, and another if that doesn't work.
    let order = graphics::ways(renderer.as_deref());
    // What lives on if the window has to be opened again (the graphics card went away: its
    // driver restarted, or Windows took it back), so a call carries on: the engine and the
    // updater. And where repaints go: the window there is now.
    let kept: Arc<std::sync::Mutex<Option<(Arc<Engine>, update::Updater)>>> = Default::default();
    let window: Arc<std::sync::Mutex<Option<egui::Context>>> = Default::default();
    let repaint: Arc<dyn Fn() + Send + Sync> = {
        let w = window.clone();
        Arc::new(move || {
            if let Some(c) = w.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                // (Pyr's own window, by name: egui takes it for the one that's being laid out just then, and that may be a share's: popped.rs.)
                c.request_repaint_of(egui::ViewportId::ROOT);
            }
        })
    };
    let mut last_err = None;
    'renderers: for r in order {
        loop {
            let mut options = eframe::NativeOptions { viewport: viewport.clone(), renderer: r.renderer(), ..Default::default() };
            r.setup(&mut options.wgpu_options);
            options.wgpu_options.on_surface_error = std::sync::Arc::new(surface_error);
            // (Each way of drawing it is told the invite link Pyr was opened for: with no DirectX 12 card the first way
            // had taken it along, and the window that did open had never heard of it.)
            let (profile_now, join, handoff, app_title) = (profile.clone(), join.clone(), handoff.clone(), title.clone());
            let (kept_now, window_now, repaint_now) = (kept.clone(), window.clone(), repaint.clone());
            #[cfg(windows)]
            let (tray_dir, tray_tip) = (config_dir.clone(), title.clone());
            let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                eframe::run_native(
                    &title,
                    options,
                    Box::new(move |cc| {
                        theme::install(&cc.egui_ctx);
                        // Development builds: `PYR_DEV_NO_LINKS`, nothing that's clicked opens a browser (a Pyr that's clicked all over by a program).
                        #[cfg(debug_assertions)]
                        if pyr_proto::env_set("DEV_NO_LINKS") {
                            let stays = |c: &egui::OutputCommand| {
                                if let egui::OutputCommand::OpenUrl(u) = c {
                                    tracing::info!("it'd have opened {}", u.url);
                                }
                                !matches!(c, egui::OutputCommand::OpenUrl(_))
                            };
                            cc.egui_ctx.on_end_pass("no links", Arc::new(move |ctx| ctx.output_mut(|o| o.commands.retain(stays))));
                        }
                        // (0.16.18) Files dropped on the window on Wayland wake it (see
                        // images::wayland_drops).
                        #[cfg(target_os = "linux")]
                        {
                            let ctx = cc.egui_ctx.clone();
                            smithay_clipboard::dnd::set_waker(move || ctx.request_repaint());
                        }
                        // (The window's up: watched again, if it was being opened again.)
                        watchdog::reopening(false);
                        // (For `surface_error`: the graphics card's queue.)
                        if let Some(rs) = &cc.wgpu_render_state {
                            let card = rs.adapter.get_info();
                            tracing::info!("the window's drawn by {} ({:?}, {} {})", card.name, card.backend, card.driver, card.driver_info);
                            the_cards_queue(Some(rs.queue.clone()));
                        }
                        *window_now.lock().unwrap_or_else(|e| e.into_inner()) = Some(cc.egui_ctx.clone());
                        // The engine and updater: started the first time, the same ones after.
                        let mut slot = kept_now.lock().unwrap_or_else(|e| e.into_inner());
                        let (engine, updater) = match slot.as_ref() {
                            Some((e, u)) => (e.clone(), u.clone()),
                            None => {
                                let engine = Engine::start(EngineOptions { profile: profile_now, repaint: repaint_now.clone(), next_frame: Some(Arc::new(eframe::again::now)), audio: dev_voice(), ..Default::default() })
                                    .map_err(|e| -> Box<dyn std::error::Error + Send + Sync> { e.to_string().into() })?;
                                let engine = Arc::new(engine);
                                let told = engine.clone();
                                let updater = update::Updater::start(repaint_now.clone(), engine.shared.config_dir.clone(), move |version| ping_update(&told, version));
                                // (0.16.25) A server here that runs a newer Pyr: a release is out.
                                let u = updater.clone();
                                engine.on_newer_pyr(move |version| u.heard_of(version));
                                // (0.17.1) Somebody's written, and Pyr's window isn't in front.
                                let by = Arc::downgrade(&engine);
                                engine.on_note(move |note| show_note(&by, note));
                                *slot = Some((engine.clone(), updater.clone()));
                                (engine, updater)
                            }
                        };
                        drop(slot);
                        #[cfg(windows)]
                        let tray = tray::Tray::create(cc, engine.clone(), updater.clone(), &tray_dir, &tray_tip);
                        // Whether you're looking at Pyr, asked of Windows itself: frames stop
                        // while it's hidden in the tray or minimized (see Engine::set_focus_probe).
                        #[cfg(windows)]
                        engine.set_focus_probe(tray::window_in_front);
                        // (And on Linux what it last said to the window itself: on another workspace that's drawn no frame to hear of it in.)
                        #[cfg(target_os = "linux")]
                        engine.set_focus_probe(eframe::focus::is);
                        // Writes what Pyr was doing to the log if its window ever stops
                        // responding.
                        watchdog::start(engine.clone());
                        // (0.16.24) What Pyr has of the PC's memory and isn't using goes back to it now
                        // and then (once, however often the window's opened again).
                        static RESTS: std::sync::Once = std::sync::Once::new();
                        RESTS.call_once(|| {
                            let e = engine.clone();
                            pyr_engine::rest::start(move || e.in_call());
                        });
                        // A crash or a freeze the last time Pyr was open is reported by itself
                        // (once, even if a second renderer is tried).
                        static LAST_RUN: std::sync::Once = std::sync::Once::new();
                        LAST_RUN.call_once(|| engine.report_last_run_trouble());
                        // The first start after the rename says so (once).
                        static RENAMED: std::sync::Once = std::sync::Once::new();
                        if came_over {
                            RENAMED.call_once(|| {
                                engine.shared.state.write().toast(
                                    "Welcome to Pyr: the same app under its new name, with your servers, friends and identity. Its home is pyr.gg.",
                                    false,
                                )
                            });
                        }
                        // Started again after the graphics card went away: why, when the PC was
                        // nearly out of memory (bug reports 105 and 108: 98% in use).
                        static REOPENED_TOLD: std::sync::Once = std::sync::Once::new();
                        if REOPENED.load(std::sync::atomic::Ordering::Relaxed) > 0
                            && let Some(load) = watchdog::pc_memory_in_use().filter(|m| *m >= 90)
                        {
                            REOPENED_TOLD.call_once(|| {
                                engine.shared.state.write().toast(
                                    format!(
                                        "Pyr's window was started again: the graphics card ran out of memory while your PC's memory was {load}% full. Closing programs you aren't using helps."
                                    ),
                                    false,
                                )
                            });
                        }
                        #[cfg(not(windows))]
                        let tray: Option<tray::Tray> = None;
                        let plugins = plugins::Plugins::new(&engine.shared.config_dir, repaint_now.clone());
                        Ok(Box::new(app::PyrApp::new(engine, handoff, join, tray, updater, plugins, app_title)))
                    }),
                )
            }));
            match run {
                Ok(Ok(())) => return Ok(()),
                Ok(Err(e)) => {
                    tracing::warn!("the window couldn't be drawn with {r:?}: {e}");
                    last_err = Some(e);
                    continue 'renderers;
                }
                // The graphics card went away under the window (its driver restarted, or Windows
                // took it back): Pyr starts again by itself, back in the call it was in (a few
                // times in a row at most).
                Err(panic) if in_a_row() < 3 && gpu_lost(&panic_text(&*panic)) => {
                    tracing::warn!("the graphics card went away under the window ({}); starting Pyr again", panic_text(&*panic));
                    let engine = kept.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|(e, _)| e.clone());
                    if let Some(engine) = &engine {
                        let call = engine.state().call.as_ref().map(|c| (c.server_key.clone(), c.channel_id));
                        if let Some((key, channel)) = call {
                            update::save_resume(&engine.shared.config_dir, &key, Some(channel));
                        }
                        engine.settings_saved();
                    }
                    // (The new copy must find no Pyr already running.)
                    instance::release();
                    relaunch(profile.as_deref(), renderer.as_deref(), in_a_row() + 1);
                    std::process::exit(0);
                }
                Err(panic) => {
                    // (What was changed last is on the disk before it's over.)
                    if let Some((e, _)) = kept.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                        e.settings_saved();
                    }
                    std::panic::resume_unwind(panic)
                }
            }
        }
    }
    let err = last_err.expect("at least one renderer was tried");
    fatal_message(&format!(
        "{} couldn't open its window: {err}\n\nTry updating your graphics driver. Details are in {}",
        pyr_proto::APP_NAME,
        log_path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "the log".into())
    ));
    Err(err)
}

/// Development builds only: `PYR_DEV_VOICE` puts a made-up voice in place of the
/// microphone (`speech`: words and pauses, deep and bright sounds; a WAV file, 48 kHz mono of 16
/// bits: that, over and over; anything else: silence), and plays nothing, to see voice meters and
/// speaking rings on a PC without sound (what would have been heard can be measured: `dev_ears`). Never in release builds.
#[cfg(debug_assertions)]
fn dev_voice() -> Option<pyr_engine::AudioIoFactory> {
    use pyr_engine::audio::AudioInput;
    let v = pyr_proto::env_var("DEV_VOICE").filter(|v| !v.is_empty())?;
    let speech = v == "speech";
    // (The sound's from the 45th byte on, in a file with nothing else in it.)
    let file: std::sync::Arc<Vec<f32>> = std::sync::Arc::new(if v.ends_with(".wav") {
        std::fs::read(&v).unwrap_or_default().get(44..).unwrap_or_default().chunks_exact(2).map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0).collect()
    } else {
        Vec::new()
    });
    Some(Box::new(move |_settings| {
        let mut voice = DevVoice::default();
        let (file, mut at) = (file.clone(), 0);
        let input: Box<dyn FnMut(&mut [f32]) + Send> = Box::new(move |out| {
            if speech {
                voice.fill(out)
            } else if file.is_empty() {
                out.fill(0.0)
            } else {
                for o in out.iter_mut() {
                    *o = file[at];
                    at = (at + 1) % file.len();
                }
            }
        });
        (AudioInput::Synthetic(input), dev_ears())
    }))
}

/// Development builds only: with `PYR_DEV_HEARS` (a file), what would have come out of the speakers goes into it as one
/// line for every half second: when, and how loud (dBFS). Nothing's played, as without it.
#[cfg(debug_assertions)]
fn dev_ears() -> pyr_engine::audio::AudioOutput {
    use pyr_engine::audio::AudioOutput;
    let Some(to) = pyr_proto::env_var("DEV_HEARS").filter(|v| !v.is_empty()) else { return AudioOutput::None };
    let (mut sum, mut n, begun) = (0.0f64, 0usize, std::time::Instant::now());
    AudioOutput::Synthetic(Box::new(move |x| {
        sum += x.iter().map(|v| f64::from(*v) * f64::from(*v)).sum::<f64>();
        n += x.len();
        if n >= 48_000 {
            use std::io::Write;
            let db = 10.0 * (sum / n as f64).max(1e-12).log10();
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&to) {
                let _ = writeln!(f, "{:.1} {db:.1}", begun.elapsed().as_secs_f32());
            }
            (sum, n) = (0.0, 0);
        }
    }))
}

/// (0.16.25, Blue: "I want you to ping people's Pyr with the update once it lands"; "make sure the update
/// show's on Windows too") A new Pyr is out, and this is the first this PC hears of it: Pyr's own ping,
/// and, if its window isn't in front (minimized, by the clock, behind a game), a notice from the system.
/// The Update button and a note in Pyr are there either way (`App::update_step`). In Do Not Disturb those
/// alone.
fn ping_update(engine: &Engine, version: &str) {
    if engine.state().settings.dnd {
        return;
    }
    engine.shared.play(pyr_engine::sfx::Sound::Message);
    if engine.shared.window_in_front() {
        return;
    }
    #[cfg(windows)]
    tray::tell_update(version);
    #[cfg(target_os = "linux")]
    engine.desktop_note(&format!("Pyr {version} is out"), "Click Update at the top of Pyr's window. Pyr restarts and puts you back where you were.");
    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = version;
}

/// (0.17.1) What the engine has to say on the desktop (see its `notes`), by the system's own notices.
fn show_note(engine: &std::sync::Weak<Engine>, note: pyr_engine::notes::Note) {
    #[cfg(debug_assertions)]
    tracing::info!("on the desktop: {} | {}", note.title, note.text);
    #[cfg(windows)]
    {
        let _ = engine;
        tray::tell_note(note);
    }
    #[cfg(target_os = "linux")]
    if let Some(e) = engine.upgrade() {
        e.desktop_note(&note.title, &note.text);
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = (engine, note);
}

#[cfg(not(debug_assertions))]
fn dev_voice() -> Option<pyr_engine::AudioIoFactory> {
    None
}

/// A made-up voice (development builds): a buzz at a voice's pitch shaped by the resonances
/// of vowels that change each syllable, a hiss now and then (an "s"), in words and pauses.
#[cfg(debug_assertions)]
#[derive(Default)]
struct DevVoice {
    /// Samples made so far (48 kHz).
    n: u64,
    phase: f64,
    noise: u32,
}

#[cfg(debug_assertions)]
impl DevVoice {
    fn fill(&mut self, out: &mut [f32]) {
        use std::f64::consts::TAU;
        const RATE: f64 = 48_000.0;
        // Vowels' first two resonances (Hz): a, e, i, o, u, and the "uh" in between.
        const VOWELS: [(f64, f64); 6] = [(730.0, 1090.0), (530.0, 1840.0), (270.0, 2290.0), (570.0, 840.0), (300.0, 870.0), (520.0, 1190.0)];
        let t = self.n as f64 / RATE;
        // Words for 2.6 s, then a pause of 0.9 s.
        let phrase = t % 3.5;
        let talking = phrase < 2.6;
        let syllable = (t * 4.2).floor() as usize;
        let within = (t * 4.2).fract();
        let (f1, f2) = VOWELS[(syllable * 7 + syllable / 3) % VOWELS.len()];
        let pitch = 125.0 + 30.0 * (t * 0.9).sin() + 12.0 * (t * 5.0).sin();
        // Each syllable swells and fades; louder at the start of a phrase.
        let env = if talking { (within * std::f64::consts::PI).sin().powf(0.7) * (0.75 + 0.25 * (1.0 - phrase / 2.6)) } else { 0.0 };
        let hiss = talking && syllable % 5 == 3 && within > 0.55;
        let weight = |f: f64| {
            let g = |c: f64, w: f64| (-((f - c) / w).powi(2)).exp();
            g(f1, 110.0) + 0.7 * g(f2, 160.0) + 0.35 * g(2600.0, 250.0) + 0.04
        };
        let harmonics: Vec<(f64, f64)> = (1..=36).map(|k| k as f64 * pitch).filter(|f| *f < 9000.0).map(|f| (f / pitch, weight(f) / (f / pitch).sqrt())).collect();
        for o in out.iter_mut() {
            self.phase = (self.phase + TAU * pitch / RATE) % (TAU * 1000.0);
            let mut v: f64 = harmonics.iter().map(|(k, a)| a * (self.phase * k).sin()).sum();
            v *= 0.055 * env;
            if hiss {
                // xorshift noise, mostly bright
                self.noise ^= self.noise << 13;
                self.noise ^= self.noise >> 17;
                self.noise ^= self.noise << 5;
                if self.noise == 0 {
                    self.noise = 0x9e37_79b9;
                }
                v += (self.noise as f64 / u32::MAX as f64 - 0.5) * 0.09;
            }
            *o = v as f32;
            self.n += 1;
        }
    }
}

/// Log to `pyr.log` in the config folder (the Windows app has no console), and also to
/// the terminal in debug builds. Returns the log file's path.
fn init_logging(profile: Option<&str>) -> Option<std::path::PathBuf> {
    use tracing_subscriber::fmt::writer::MakeWriterExt;
    // (pulseaudio=off, 0.16.19: the client that asks the sound server for its devices says
    // "Reactor error: disconnected" each time Pyr closes it, which it does as soon as it has its
    // answer: see pyr_engine's audio/server_devices.rs.)
    let filter = || {
        tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn,pyr=info,pyr_engine=info,pulseaudio=off".into())
    };
    let dir = pyr_engine::config::config_dir(profile);
    let path = dir.join("pyr.log");
    // Keep the last run's log: after a freeze or a crash it's the one that says what happened
    // (and it goes along with bug reports).
    let _ = std::fs::rename(&path, dir.join("pyr.previous.log"));
    let file = std::fs::create_dir_all(&dir).ok().and_then(|_| std::fs::File::create(&path).ok());
    match file {
        Some(f) => {
            // (Linux, 0.16.7) What ends Pyr from under it goes in this log too: a signal, or a
            // library's `exit` (see `pyr_engine::last_words`). Its own descriptor, kept open.
            #[cfg(target_os = "linux")]
            if let Ok(dup) = f.try_clone() {
                use std::os::fd::IntoRawFd;
                pyr_engine::last_words::install(dup.into_raw_fd());
            }
            let writer = std::sync::Mutex::new(f).and(std::io::stderr);
            tracing_subscriber::fmt().with_env_filter(filter()).with_ansi(false).with_writer(writer).init();
            Some(path)
        }
        None => {
            tracing_subscriber::fmt().with_env_filter(filter()).init();
            None
        }
    }
}

/// The graphics card's queue (wgpu), for `surface_error`.
static GPU_QUEUE: std::sync::Mutex<Option<eframe::wgpu::Queue>> = std::sync::Mutex::new(None);

/// (Let go of when the card goes away, and the new one's kept once it's back: `PyrApp::card_gone`.)
pub(crate) fn the_cards_queue(q: Option<eframe::wgpu::Queue>) {
    let old = std::mem::replace(&mut *GPU_QUEUE.lock().unwrap_or_else(|e| e.into_inner()), q);
    drop(old);
}

/// A frame that couldn't be shown: the window minimized, the screen off or locked, the
/// graphics card busy. egui has handed the frame's pictures and shapes to the graphics card's
/// queue by then, and there they waited for the next frame that could be shown: at a casino
/// game, which redraws 60 times a second, Pyr minimized for a minute or two piled up 10 to 17
/// GB of them, and the window crashed (bug report 35). Sent on now, they're done with at once.
fn surface_error(err: eframe::wgpu::SurfaceError) -> eframe::egui_wgpu::SurfaceErrorAction {
    if let Some(q) = GPU_QUEUE.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        q.submit(std::iter::empty());
    }
    // (Minimized on Windows, every frame is "outdated": not worth a line each.)
    if err != eframe::wgpu::SurfaceError::Outdated {
        static LAST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if last.is_none_or(|t| t.elapsed() >= std::time::Duration::from_secs(10)) {
            *last = Some(std::time::Instant::now());
            tracing::warn!("a frame couldn't be shown: {err}");
        }
    }
    eframe::egui_wgpu::SurfaceErrorAction::SkipFrame
}

/// On a crash, write what happened to the log and tell the person where it is.
fn install_crash_report(log_path: Option<std::path::PathBuf>) {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current().name().unwrap_or("unnamed").to_string();
        let what = info.to_string();
        // (0.16.24) The graphics card went away in the middle of a frame: that's caught, and it's opened
        // again on the same window (see `PyrApp::card_gone`).
        if eframe::egui_wgpu::winit::painting() {
            tracing::warn!("the graphics card stopped in the middle of a frame: {what}");
            return;
        }
        // (0.16.27) Somebody's sound file that can't be read: that's caught too, and it's the file's fault.
        if pyr_engine::songs::read::reading() {
            tracing::info!("a sound file came to nothing: {what}");
            return;
        }
        let main = thread == "main";
        // (The graphics card going away for good, or with a window that isn't wgpu's: Pyr starts again,
        // see `main`.)
        let recovered = main && gpu_lost(&what) && in_a_row() < 3;
        if recovered {
            watchdog::reopening(true);
            let memory = watchdog::pc_memory_in_use().map(|m| format!(" (the PC's memory {m}% in use)")).unwrap_or_default();
            tracing::error!("the window crashed (the graphics card went away{memory}), starting Pyr again: {info}");
        } else {
            tracing::error!("crash in thread {thread}: {info}");
        }
        default(info);
        // Pyr carries on: reported by itself, now. (A crash that ends Pyr is reported the
        // next time it starts, from the log.) The graphics card going away isn't reported:
        // Pyr starts again by itself, and it's the card or the PC (bug report 105: the PC's
        // memory 98% in use), not something Pyr can fix.
        if !main {
            pyr_engine::bugs::report_crash(&thread, &what);
        }
        // Only the UI thread's crash ends the app; others are logged and the app carries on.
        if main && !recovered {
            fatal_message(&format!(
                "{} ran into a problem and has to close.\n\n{info}\n\nDetails are in {}",
                pyr_proto::APP_NAME,
                log_path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "the log".into())
            ));
        }
    }));
}

/// How many times in a row Pyr was started again after the graphics card went away.
static REOPENED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The same now: none, once it's been open for ten minutes. (Until 0.16.24 they added up however far
/// apart they were, and the fourth of an evening closed Pyr for good.)
fn in_a_row() -> u32 {
    if images::clock() > 600.0 { 0 } else { REOPENED.load(std::sync::atomic::Ordering::Relaxed) }
}

/// Whether a crash is the graphics card going away under the window (its driver restarted, or
/// Windows took it back): drawing or showing a frame failed for that.
fn gpu_lost(what: &str) -> bool {
    const SIGNS: [&str; 15] = [
        // egui's renderer, when the graphics card can't give it memory any more (after "Acquiring
        // a texture failed": the card was out of memory, or resetting).
        "Failed to create staging buffer",
        // A picture's texture the card couldn't make (it was out of memory: the PC's memory 99%
        // in use), used anyway (bug report 108).
        "Texture::create_view",
        "Out of Memory",
        "out of memory",
        "OutOfMemory",
        "Surface::present",
        "Surface::get_current_texture",
        "Surface::configure",
        "Device is lost",
        "device lost",
        "DeviceLost",
        "Parent device is lost",
        "has been suspended",
        "0x887A0005",
        "DXGI_ERROR_DEVICE",
    ];
    SIGNS.iter().any(|s| what.contains(s))
}

/// (0.16.25, gorpnostic's find) A program started by one that runs at a low priority runs at it too, and so does
/// what it starts: a Pyr that ever was goes on being, update after update, its window and its screen shares
/// behind everything else on a busy PC. So Pyr starts at the ordinary one. (One set while it's open stays.)
#[cfg(windows)]
fn at_an_ordinary_priority() -> bool {
    use windows::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess, GetPriorityClass, IDLE_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, SetPriorityClass};
    unsafe {
        let me = GetCurrentProcess();
        let low = [BELOW_NORMAL_PRIORITY_CLASS.0, IDLE_PRIORITY_CLASS.0].contains(&GetPriorityClass(me));
        low && SetPriorityClass(me, NORMAL_PRIORITY_CLASS).is_ok()
    }
}

/// Starts Pyr again (after the graphics card went away under its window): the same profile
/// and renderer, and how many times in a row it's been started again.
fn relaunch(profile: Option<&str>, renderer: Option<&str>, reopened: u32) {
    let Ok(exe) = std::env::current_exe() else { return };
    let mut cmd = std::process::Command::new(exe);
    if let Some(p) = profile {
        cmd.args(["--profile", p]);
    }
    if let Some(r) = renderer {
        cmd.args(["--renderer", r]);
    }
    cmd.args(["--reopened", &reopened.to_string()]);
    if let Err(e) = cmd.spawn() {
        tracing::warn!("couldn't start Pyr again: {e}");
    }
}

/// What a caught crash said.
fn panic_text(panic: &(dyn std::any::Any + Send)) -> String {
    panic.downcast_ref::<String>().cloned().or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()
}

#[cfg(windows)]
fn fatal_message(text: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    use windows::core::HSTRING;
    unsafe {
        MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(pyr_proto::APP_NAME), MB_OK | MB_ICONERROR);
    }
}

#[cfg(not(windows))]
fn fatal_message(text: &str) {
    eprintln!("{text}");
}

#[cfg(test)]
mod tests {
    use super::gpu_lost;

    /// The invite link Pyr was opened for goes to every way of drawing its window that's tried, not along with the first
    /// (which fails on a PC with no DirectX 12 card).
    #[test]
    fn a_link_is_kept_till_a_window_opens() {
        let (_, ways) = include_str!("main.rs").split_once("'renderers: for r in order {").unwrap();
        let (ways, _) = ways.split_once("let err = last_err").unwrap();
        let told = ways.split_once("let (profile_now, join, handoff, app_title) = (").unwrap().1.split_once(");").unwrap().0;
        assert_eq!(told, "profile.clone(), join.clone(), handoff.clone(), title.clone()");
        assert!(ways.contains("PyrApp::new(engine, handoff, join, tray, updater, plugins, app_title)") && !ways.contains(".take()"));
    }

    /// (0.16.25) A low priority it was started at isn't Pyr's, nor passed on; one that's higher is left.
    #[cfg(windows)]
    #[test]
    fn a_low_priority_isnt_carried_on() {
        use windows::Win32::System::Threading::{ABOVE_NORMAL_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess, GetPriorityClass, IDLE_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, SetPriorityClass};
        let normal = NORMAL_PRIORITY_CLASS;
        for (at, then) in [(BELOW_NORMAL_PRIORITY_CLASS, normal), (IDLE_PRIORITY_CLASS, normal), (ABOVE_NORMAL_PRIORITY_CLASS, ABOVE_NORMAL_PRIORITY_CLASS), (normal, normal)] {
            unsafe { SetPriorityClass(GetCurrentProcess(), at).unwrap() };
            assert_eq!(super::at_an_ordinary_priority(), at != then);
            assert_eq!(unsafe { GetPriorityClass(GetCurrentProcess()) }, then.0);
        }
    }

    /// The crashes in bug reports 8, 13 and 14 were the graphics card going away (Pyr starts
    /// again, back where it was); a bug in Pyr isn't.
    #[test]
    fn graphics_card_crashes_are_told_apart() {
        assert!(gpu_lost(
            "panicked at egui-wgpu-0.33.3/src/renderer.rs:958:17:\nFailed to create staging buffer for index data. Index count: 44526. Required index buffer size: 178104. Actual size 570912 and capacity: 570912 (bytes)"
        ));
        assert!(gpu_lost("panicked at wgpu-27.0.1/src/backend/wgpu_core.rs:3858:38:\nError in Surface::present: Validation Error\n\nCaused by:\n  Parent device is lost"));
        // Bug report 108: a picture's texture the card had no memory for.
        assert!(gpu_lost(
            "panicked at wgpu-27.0.1/src/backend/wgpu_core.rs:2218:18:\nwgpu error: Validation Error\n\nCaused by:\n  In Texture::create_view\n    Texture with 'egui_texid_Managed(9)' label is invalid"
        ));
        assert!(!gpu_lost("panicked at crates/app/src/chat.rs:10:5:\nindex out of bounds: the len is 3 but the index is 7"));
    }
}
