//! A whole Pyr to try pages on, for tests (0.18.1): a real server on this PC, its owner connected to it by a real engine, each in a folder of its own, and the app, drawn by egui with no window. What a page
//! shows is what its server said, and what's asked for on it goes there.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Rect, Shape, Vec2};
use pyr_engine::audio::{AudioInput, AudioOutput};
use pyr_engine::state::{ConnStatus, ServerView};
use pyr_engine::{Engine, EngineOptions};
use pyr_poker::net::ToServer;

use crate::app::PyrApp;

/// How long anything's waited for: longer than it takes on the busiest PC, as what never comes never does.
pub const PATIENCE: Duration = Duration::from_secs(60);

pub struct Kit {
    pub app: PyrApp,
    pub ctx: egui::Context,
    /// The server, as the app knows it.
    pub key: String,
    /// What's clicked and typed in the next frame.
    pub events: Vec<egui::Event>,
    pub server: pyr_server::RunningServer,
    at: f64,
    dirs: [std::path::PathBuf; 2],
    _rt: tokio::runtime::Runtime,
}

/// What was on a page: all that's written there, and the pictures it asked for ("cast-fox", "tile-ronin").
#[derive(Default, Debug)]
pub struct Seen {
    pub words: Vec<String>,
    pub pictures: BTreeSet<String>,
    /// Where they are, those that are drawn as text and are in sight.
    pub at: Vec<(String, Rect)>,
}

impl Seen {
    /// Whether it says so anywhere, in capitals or not.
    pub fn says(&self, words: &str) -> bool {
        let words = words.to_lowercase();
        self.words.iter().any(|w| w.to_lowercase().contains(&words))
    }
}

/// All that's written in a shape, and where, as far as it's seen.
fn words_of(shape: &Shape, seen: Rect, into: &mut Vec<String>, at: &mut Vec<(String, Rect)>) {
    match shape {
        Shape::Vec(all) => all.iter().for_each(|s| words_of(s, seen, into, at)),
        Shape::Text(t) if !t.galley.text().trim().is_empty() => {
            into.push(t.galley.text().to_string());
            let r = t.visual_bounding_rect().intersect(seen);
            if r.is_positive() {
                at.push((t.galley.text().to_string(), r));
            }
        }
        _ => {}
    }
}

impl Kit {
    /// A server that's the casino's home, and its owner connected to it.
    pub fn new(name: &str) -> Kit {
        let dirs = ["server", "app"].map(|what| {
            let d = std::env::temp_dir().join(format!("pyr-kit-{name}-{what}-{}-{}", std::process::id(), pyr_proto::now_ms()));
            std::fs::create_dir_all(&d).unwrap();
            d
        });
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let config = pyr_server::ServerConfig { data_dir: dirs[0].clone(), bind: "127.0.0.1:0".parse().unwrap(), public_host: Some("127.0.0.1".into()), name: Some("Campfire".into()) };
        let server = rt.block_on(pyr_server::start(config)).unwrap();
        pyr_server::poker::Poker::home_for_tests(&server.hub);

        pyr_engine::config::save_config(&dirs[1], &pyr_engine::config::Config { display_name: "Mara".into(), ..Default::default() }).unwrap();
        let quiet = |_: &pyr_engine::config::Settings| (AudioInput::Synthetic(Box::new(|b: &mut [f32]| b.fill(0.0))), AudioOutput::Synthetic(Box::new(|_: &[f32]| {})));
        let engine = Arc::new(Engine::start(EngineOptions { config_dir: Some(dirs[1].clone()), audio: Some(Box::new(quiet)), push_to_talk: false, ..Default::default() }).unwrap());
        engine.add_server(&server.owner_link().unwrap()).unwrap();

        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let crate::instance::Start::First { handoff, .. } = crate::instance::start(&dirs[1], None) else { panic!("somebody else has that folder") };
        let plugins = crate::plugins::Plugins::new(&dirs[1], Arc::new(|| {}));
        let mut app = PyrApp::new(engine, handoff, None, None, crate::update::Updater::at_rest(dirs[1].clone()), plugins, "Pyr".into());
        app.ui.anim_on = true;
        let mut kit = Kit { app, ctx, key: String::new(), events: Vec::new(), server, at: 0.0, dirs, _rt: rt };
        kit.until_any("connected", |s| s.status == ConnStatus::Connected && s.me.is_some());
        kit.key = kit.app.engine.state().servers[0].key.clone();
        let key = kit.key.clone();
        kit.app.open_poker(&key);
        kit.until("the casino's lobby", |s| s.poker.lobby.is_some() && s.poker.me.is_some());
        kit
    }

    fn until_any(&self, what: &str, is: impl Fn(&ServerView) -> bool) {
        let end = Instant::now() + PATIENCE;
        while !self.app.engine.state().servers.first().is_some_and(&is) {
            assert!(Instant::now() < end, "it never came to this: {what}");
            std::thread::sleep(Duration::from_millis(3));
        }
    }

    /// Waits till the server's said something.
    pub fn until(&self, what: &str, is: impl Fn(&ServerView) -> bool) {
        self.until_any(what, is);
    }

    pub fn asks(&self, m: ToServer) {
        self.app.engine.poker(&self.key, m);
    }

    /// Asks for something till it's so. (The server says no to anybody who asks for too much in too short a time, and going through every page there is does.)
    pub fn asks_till(&self, what: &str, m: ToServer, is: impl Fn(&ServerView) -> bool) {
        let end = Instant::now() + PATIENCE;
        loop {
            self.asks(m.clone());
            let again = Instant::now() + Duration::from_millis(400);
            while Instant::now() < again {
                if self.app.engine.state().servers.first().is_some_and(&is) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(3));
            }
            assert!(Instant::now() < end, "it never came to this: {what}");
        }
    }

    /// What I see of the server now.
    pub fn view<R>(&self, f: impl FnOnce(&ServerView) -> R) -> R {
        f(&self.app.engine.state().servers[0])
    }

    /// One frame of the casino, on a page this big.
    pub fn casino(&mut self, size: Vec2) -> Seen {
        let engine = self.app.engine.clone();
        let (mut acts, app, key) = (Vec::new(), &mut self.app, &self.key);
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
            max_texture_side: Some(8192),
            time: Some(self.at),
            events: std::mem::take(&mut self.events),
            ..Default::default()
        };
        self.at += 1.0 / 60.0;
        crate::casino::pics::asked::take();
        crate::casino::pics::asked::said();
        let out = self.ctx.run(input, |ctx| {
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
                let st = engine.state();
                if let Some(s) = st.servers.iter().find(|s| s.key == *key) {
                    app.casino_page(ui, &st, s, &mut acts);
                }
            });
        });
        for a in acts {
            self.app.apply(a, &self.ctx);
        }
        let mut words = crate::casino::pics::asked::said();
        let mut at = Vec::new();
        out.shapes.iter().for_each(|c| words_of(&c.shape, c.clip_rect, &mut words, &mut at));
        Seen { words, pictures: crate::casino::pics::asked::take(), at }
    }

    /// A click on what's written there (the last of those that say just that: the one on top), and the page after it.
    pub fn click(&mut self, size: Vec2, words: &str) -> Seen {
        let seen = self.casino(size);
        let at = seen.at.iter().rev().find(|(w, _)| w == words).unwrap_or_else(|| panic!("there's no {words:?} on the page: {:?}", seen.words)).1.center();
        let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        for e in [egui::Event::PointerMoved(at), button(true), button(false)] {
            self.events.push(e);
            self.casino(size);
        }
        self.casino(size)
    }
}

impl Drop for Kit {
    fn drop(&mut self) {
        self.dirs.iter().for_each(|d| drop(std::fs::remove_dir_all(d)));
    }
}
