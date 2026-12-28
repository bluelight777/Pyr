//! (Pyr, 0.16.24) Painting the window again as it was last laid out, with new pictures in it.
//!
//! egui lays a whole window out again for every frame, and runs two of them each time something asks
//! for one. For the next frame of a video that's all for nothing: everything is where it was, and the
//! only thing that's new is on a texture. So what has a new picture for a texture that's on the window
//! already says so here, from any thread, and the window's painted again: the triangles it was last
//! painted with are kept, the app puts its new pictures on their textures (`App::paint_again`), and
//! that's all that's done. Whatever needs laying out goes on asking egui for it
//! (`Context::request_repaint`), and is run as ever.
//!
//! Each time the window's painted, either way, what was asked for here is done with: the app asks
//! again for the next picture that's due (a video's frames ask by themselves as they come).
//!
//! What moves all by itself and isn't a picture (a voice's meter) is a [`live`] shape: it's drawn
//! afresh each time the window's painted, either way, in its own place among the rest.

use std::any::Any;
use std::sync::Arc;
use std::time::Instant;

use egui::epaint::{ClippedPrimitive, ClippedShape, Mesh, Primitive, Vertex};
use parking_lot::Mutex;

/// The soonest that's been asked for since the event loop last looked.
static ASKED: Mutex<Option<Instant>> = Mutex::new(None);
/// Wakes the event loop, once there is one.
static WAKE: Mutex<Option<Box<dyn Fn() + Send>>> = Mutex::new(None);

/// Paints the window again as soon as it can be.
pub fn now() {
    at(Instant::now());
}

/// Paints the window again at `when`.
pub fn at(when: Instant) {
    {
        let mut asked = ASKED.lock();
        if asked.is_some_and(|a| a <= when) {
            return; // (the loop's been woken for that one, and hasn't looked yet)
        }
        *asked = Some(when);
    }
    if let Some(wake) = WAKE.lock().as_ref() {
        wake();
    }
}

/// (0.17.3) Has the event loop look at what's due, though nothing new's been asked for. (For the app, now and then
/// while Windows runs a loop of its own on the window's thread, a menu's: nothing wakes winit in there when the
/// time it sleeps till has come, and the windows stood still till the menu was closed.)
pub fn look() {
    if let Some(wake) = WAKE.lock().as_ref() {
        wake();
    }
}

struct Live(Box<dyn Fn() -> egui::Shape + Send + Sync>);

/// A shape that's whatever `draw` makes of it each time the window's painted, in `rect`. (Plain shapes:
/// it's asked between egui's passes, so it can't lay out text or use textures.)
pub fn live(rect: egui::Rect, draw: impl Fn() -> egui::Shape + Send + Sync + 'static) -> egui::Shape {
    egui::Shape::Callback(egui::PaintCallback {
        rect,
        callback: Arc::new(Live(Box::new(draw))),
    })
}

/// The live shapes in what a window's painted with, and where in it they are.
#[derive(Default)]
pub(crate) struct Lives(Vec<(usize, Arc<dyn Any + Send + Sync>)>);

impl Lives {
    /// Those of a frame just laid out (`primitives` still has them as they were put there), drawn.
    pub fn of(ctx: &egui::Context, primitives: &mut [ClippedPrimitive], pixels_per_point: f32) -> Self {
        let lives = primitives.iter().enumerate().filter_map(|(i, p)| match &p.primitive {
            Primitive::Callback(c) if c.callback.is::<Live>() => Some((i, c.callback.clone())),
            _ => None,
        });
        let lives = Self(lives.collect());
        lives.draw(ctx, primitives, pixels_per_point);
        lives
    }

    /// Draws them as they are now.
    pub fn draw(&self, ctx: &egui::Context, primitives: &mut [ClippedPrimitive], pixels_per_point: f32) {
        for (i, live) in &self.0 {
            let (Some(p), Some(Live(draw))) = (primitives.get_mut(*i), live.downcast_ref()) else {
                continue;
            };
            let shape = ClippedShape {
                clip_rect: p.clip_rect,
                shape: draw(),
            };
            let mut mesh = Mesh::default();
            for made in ctx.tessellate(vec![shape], pixels_per_point) {
                if let Primitive::Mesh(m) = made.primitive {
                    mesh.append(m);
                }
            }
            // (The renderers want something of every mesh: a speck of nothing, when there's nothing.)
            if mesh.is_empty() {
                let speck = Vertex {
                    pos: p.clip_rect.min,
                    uv: egui::epaint::WHITE_UV,
                    color: egui::Color32::TRANSPARENT,
                };
                mesh.vertices = vec![speck; 3];
                mesh.indices = vec![0, 1, 2];
            }
            p.primitive = Primitive::Mesh(mesh);
        }
    }
}

/// What's been asked for since this was last called.
pub(crate) fn take() -> Option<Instant> {
    ASKED.lock().take()
}

/// How to wake the event loop (a window opened again has another).
pub(crate) fn set_waker(wake: impl Fn() + Send + 'static) {
    *WAKE.lock() = Some(Box::new(wake));
    // (Asked for before there was one.)
    if ASKED.lock().is_some() {
        if let Some(wake) = WAKE.lock().as_ref() {
            wake();
        }
    }
}
