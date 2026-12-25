//! The lobby's moving pictures (0.16.29): the Bonfire burning and the Phoenix beating its wings, each a few seconds of film
//! going round and round. Its still picture's always under it: that's there at once, and it's all there is where films
//! can't be played, where moving pictures are turned off, or while Pyr's behind another window.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, CornerRadius, Painter, Rect};
use pyr_engine::clip::Scene;

use super::{pics, sharp};
use crate::app::PyrApp;

fn film(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "hero-bonfire" => include_bytes!("../../assets/casino/loop-bonfire.mp4"),
        "hero-phoenix" => include_bytes!("../../assets/casino/loop-phoenix.mp4"),
        "store-hero" => include_bytes!("../../assets/casino/store-hero.mp4"),
        _ => return None,
    })
}

/// Those that are going round.
#[derive(Default)]
pub struct Scenes {
    open: HashMap<&'static str, Open>,
}

struct Open {
    /// (None: it can't be played here.)
    scene: Option<Scene>,
    drawn: Instant,
}

impl PyrApp {
    /// A picture of the casino's filling `r` (cut about `focus`, its corners rounded), moving if it has a film.
    pub(super) fn scene(&mut self, p: &Painter, name: &'static str, r: Rect, round: f32, focus: (f32, f32)) {
        let ctx = p.ctx().clone();
        sharp::draw(p, name, (0, 1), r, focus, round, Color32::WHITE);
        let moves = self.ui.anim_on
            && match self.ui.play_gifs.as_str() {
                "never" => false,
                "hover" => ctx.pointer_hover_pos().is_some_and(|at| r.contains(at)),
                _ => true,
            };
        if !moves || !p.clip_rect().intersects(r) {
            return;
        }
        let Some(film) = film(name) else { return };
        let engine = &self.engine;
        let open = self.poker.casino.scenes.open.entry(name).or_insert_with(|| {
            let scene = engine.play_scene(film).inspect_err(|e| tracing::info!("{name} doesn't move here: {}", e.words())).ok();
            Open { scene, drawn: Instant::now() }
        });
        open.drawn = Instant::now();
        let Some(scene) = &open.scene else { return };
        let (up, key) = (scene.look(), scene.key);
        if !up {
            // (Let go of while nobody was looking: it's opened again. One that can't be played isn't.)
            if scene.gone() {
                self.poker.casino.scenes.open.remove(name);
                ctx.request_repaint();
            }
            return;
        }
        if let Some((tex, size)) = self.texture(key) {
            let uv = pics::cover_uv([size.x as usize, size.y as usize], r, focus);
            p.add(egui::epaint::RectShape::filled(r, CornerRadius::same(round as u8), Color32::WHITE).with_texture(tex, uv));
        }
        // (As often as the lobby's own light moves: its next picture's there by then. And so it knows it's being looked at.)
        ctx.request_repaint_after(super::pace::PACE);
    }

    /// Those that aren't on the screen any more are let go.
    pub(crate) fn scenes_keep(&mut self) {
        self.poker.casino.scenes.open.retain(|_, o| o.scene.is_none() || o.drawn.elapsed() < Duration::from_secs(4));
    }
}
