//! (0.17.1) What's on the screen while a game opens: its cover comes off its card to the middle of the page, over what it's made of, dark and soft, and the game comes up out of that
//! (`veil`). Blue, Dec 26: "the whole transition is terrible and not seamless, fix it."

use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, Rect, pos2, vec2};

use super::shelf::App;
use crate::app::PyrApp;
use crate::theme;

/// A program's page while it opens.
pub struct Scene {
    pub id: String,
    /// How long it's been going, by the frames that were drawn: one that took long is no reason to skip what was to be seen meanwhile. And when the last was (egui's own clock).
    t: f32,
    last: Option<f64>,
    /// Where its cover was, on the page it was opened from.
    from: Option<Rect>,
    /// This page was photographed, for the game to come up out of: since when, and which part (pixels).
    asked: Option<(Instant, (i32, i32, i32, i32))>,
    /// It's been coming up since then.
    up: Option<Instant>,
}

impl Scene {
    fn goes_on(&mut self, now: f64) -> f32 {
        if let Some(last) = self.last.replace(now) {
            self.t += (now - last).clamp(0.0, 1.0 / 30.0) as f32;
        }
        self.t
    }
}

/// The page it was opened from is still there under it for so long, going.
const LEAVES: f32 = 0.16;
/// How long its cover takes to the middle.
const FLIES: f32 = 0.38;
/// No sooner than this does the game come up: what opens at once would only flicker.
const AT_LEAST: f32 = 0.55;
/// It's done by then, and there's nothing of it to be seen any more.
const GONE: Duration = Duration::from_millis(900);
/// A picture that hasn't come by then won't.
const NO_PICTURE: Duration = Duration::from_millis(250);

/// The part of the window a program's put in, as whole pixels: as `programs` puts it there.
fn pixels(r: Rect, zoom: f32) -> (i32, i32, i32, i32) {
    let r = r * zoom;
    (r.min.x.round() as i32, r.min.y.round() as i32, r.width().round() as i32, r.height().round() as i32)
}

/// Fast away and softly there.
fn eases(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

fn between(a: Rect, b: Rect, k: f32) -> Rect {
    Rect::from_min_max(a.min + (b.min - a.min) * k, a.max + (b.max - a.max) * k)
}

/// How big its cover is in the middle of the page. (No bigger than the picture has pixels for, on a screen as sharp as most.)
fn poster(area: Rect) -> Rect {
    let w = (area.width() * 0.44).clamp(180.0, 520.0).min(area.width() - 32.0).min((area.height() - 150.0).max(60.0) * 1.984);
    Rect::from_center_size(area.center() - vec2(0.0, 40.0), vec2(w, w / 1.984))
}

/// A picture made soft, for behind: a few pixels of it, smoothed, that are drawn as big as the page.
fn soft(bytes: &[u8]) -> Option<egui::ColorImage> {
    use image::imageops::{FilterType, blur, resize};
    let small = image::load_from_memory(bytes).ok()?.thumbnail(256, 128).to_rgba8();
    // (Smaller first, which is most of the softening and costs nothing, and up again smoothly: drawn straight from a few pixels it's all diamonds.)
    let few = blur(&resize(&small, 48, 24, FilterType::Triangle), 1.6);
    let out = resize(&few, 384, 192, FilterType::CatmullRom);
    Some(egui::ColorImage::from_rgba_unmultiplied([384, 192], &out))
}

/// The last one's cover, made soft.
pub(super) struct Soft {
    id: String,
    made: std::sync::Arc<parking_lot::Mutex<Option<egui::ColorImage>>>,
    tex: Option<(egui::TextureHandle, Instant)>,
}

struct ForAGame;

impl PyrApp {
    /// A program's on its way: its page shows it opening.
    pub(crate) fn scene_begins(&mut self, id: &str) {
        let from = self.plugins.covers.get(id).filter(|(t, _)| t.elapsed() < Duration::from_millis(300)).map(|c| c.1);
        self.plugins.scene = Some(Scene { id: id.to_string(), t: 0.0, last: None, from, asked: None, up: None });
    }

    /// Whether the page it was opened from is still going.
    pub(crate) fn scene_leaves(&self, id: &str) -> bool {
        self.plugins.scene.as_ref().is_some_and(|s| s.id == id && s.from.is_some() && s.t < LEAVES)
    }

    /// Whether there's one to be drawn on this program's page.
    pub(super) fn scene_on(&self, id: &str) -> bool {
        self.plugins.scene.as_ref().is_some_and(|s| s.id == id)
    }

    /// Over the page it was opened from, as that goes. (`whole`: all that's between the rail and the window's edge.)
    pub(crate) fn scene_over(&mut self, ctx: &egui::Context, id: &str, whole: Rect) {
        let area = Rect::from_min_max(pos2(whole.left(), whole.top() + super::ui::PROGRAM_HEAD), whole.max);
        // (Where the game goes is known from the first: its window's put there as soon as there is one.)
        self.ui.program_area = Some(crate::titlebar::clear_of_edges(ctx, area));
        // (And the bar there will be over it, but for its name and its buttons.)
        self.notices_over_a_game(whole.left() + 220.0, whole.right() - 170.0, whole.top() + super::ui::PROGRAM_HEAD / 2.0);
        egui::Area::new(egui::Id::new("game-opens")).order(egui::Order::Foreground).fixed_pos(whole.min).show(ctx, |ui| {
            let (_, _) = ui.allocate_exact_size(whole.size(), egui::Sense::click_and_drag());
            self.scene_draws(ui, id, whole, area);
        });
        ctx.request_repaint();
    }

    /// The page itself: its cover, what it's called, and that it's on its way. `whole`: what it's drawn on; `area`: where the game goes.
    pub(super) fn scene_draws(&mut self, ui: &egui::Ui, id: &str, whole: Rect, area: Rect) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let Some((t, from, up)) = self.plugins.scene.as_mut().filter(|s| s.id == id).map(|s| (s.goes_on(now), s.from, s.up)) else { return };
        let p = ui.painter().with_clip_rect(whole);
        let app = self.plugins.library.as_ref().and_then(|l| l.find(id)).cloned().map(App::Program);
        // Behind: what it's made of, dark and soft, and darker toward the edges.
        let here = if from.is_some() { (t / LEAVES).min(1.0) } else { eases(t / 0.2) };
        p.rect_filled(whole, 0.0, theme::STAGE().gamma_multiply(here));
        if let Some((tex, since)) = self.scene_soft(&ctx, id) {
            let uv = super::ui::cover_uv(vec2(2.0, 1.0), whole.size());
            // (It drifts, as slowly as that can be seen to.)
            let uv = uv.shrink2(uv.size() * 0.04 * (1.0 - (-t * 0.25).exp()));
            p.image(tex, whole, uv, Color32::from_gray(135).gamma_multiply(here * eases(since / 0.5)));
        }
        let mut m = egui::Mesh::default();
        for (i, (y, a)) in [(0.0, 0.45), (0.35, 0.08), (0.65, 0.12), (1.0, 0.6)].into_iter().enumerate() {
            let c = Color32::from_black_alpha((255.0 * a * here) as u8);
            m.colored_vertex(pos2(whole.left(), whole.top() + y * whole.height()), c);
            m.colored_vertex(pos2(whole.right(), whole.top() + y * whole.height()), c);
            if i > 0 {
                let n = i as u32 * 2;
                m.add_triangle(n - 2, n - 1, n);
                m.add_triangle(n - 1, n, n + 1);
            }
        }
        p.add(m);
        // Its cover, from its card to the middle.
        let there = poster(area);
        let k = eases(t / FLIES);
        let r = from.map_or_else(|| Rect::from_center_size(there.center(), there.size() * (0.94 + 0.06 * k)), |f| between(f, there, k));
        let round = egui::CornerRadius::same((12.0 + 4.0 * k) as u8);
        let shadow = egui::epaint::Shadow { offset: [0, 14], blur: 44, spread: 0, color: Color32::from_black_alpha((150.0 * k) as u8) };
        p.add(shadow.as_shape(r, round));
        let seen = if from.is_some() { 1.0 } else { eases(t / 0.25) };
        match &app {
            Some(a) => self.cover_as(&p, &ctx, r, there.size(), round, a, false, seen),
            None => _ = p.rect_filled(r, round, theme::ELEV2().gamma_multiply(seen)),
        }
        p.rect_stroke(r, round, egui::Stroke::new(1.0f32, Color32::from_white_alpha((22.0 * k) as u8)), egui::StrokeKind::Inside);
        // What it's called, and that it's on its way.
        let words = eases((t - 0.16) / 0.3);
        if words > 0.0 {
            let name = self.plugins.installed.get(id).map(|i| i.name.clone()).unwrap_or_default();
            let y = there.bottom() + 40.0 + 8.0 * (1.0 - words);
            p.text(pos2(there.center().x, y), Align2::CENTER_CENTER, name, theme::bold_font(25.0), Color32::WHITE.gamma_multiply(words));
            let bar = Rect::from_center_size(pos2(there.center().x, y + 34.0), vec2(190.0, 3.0));
            p.rect_filled(bar, 2.0, Color32::from_white_alpha((36.0 * words) as u8));
            // (There's no telling how far it is: a light goes along it, round and round.)
            let at = (t * 0.85).fract() * 1.5 - 0.25;
            let w = bar.width() * 0.34;
            let lit = Rect::from_center_size(pos2(bar.left() + at * bar.width(), bar.center().y), vec2(w, 3.0));
            p.with_clip_rect(bar.intersect(whole)).rect_filled(lit, 2.0, theme::EMBER().gamma_multiply(words));
            if t > 20.0 && up.is_none() {
                p.text(pos2(there.center().x, y + 62.0), Align2::CENTER_CENTER, "This is taking a while. If it opened in a window of its own, it'll stay there.", theme::font(13.5), Color32::from_gray(190));
            }
        }
    }

    /// Its cover, soft, and how long that's been there: made once, off the window's thread.
    fn scene_soft(&mut self, ctx: &egui::Context, id: &str) -> Option<(egui::TextureId, f32)> {
        if self.plugins.soft.as_ref().is_none_or(|s| s.id != id) {
            let s = Soft { id: id.to_string(), made: Default::default(), tex: None };
            if let Some(bytes) = super::shelf::cover_of(id) {
                let (made, ctx) = (s.made.clone(), ctx.clone());
                let _ = std::thread::Builder::new().name("pyr-soft".into()).spawn(move || {
                    *made.lock() = soft(bytes);
                    ctx.request_repaint();
                });
            }
            self.plugins.soft = Some(s);
        }
        let s = self.plugins.soft.as_mut()?;
        if let Some(i) = s.made.lock().take() {
            s.tex = Some((ctx.load_texture(format!("game-soft:{id}"), i, egui::TextureOptions::LINEAR), Instant::now()));
        }
        s.tex.as_ref().map(|(t, since)| (t.id(), since.elapsed().as_secs_f32()))
    }

    /// The game comes up out of this page once it has something to show. `placed`: the part of the window it's in.
    pub(super) fn scene_gives_way(&mut self, ctx: &egui::Context, id: &str, placed: Rect) {
        let Some(s) = self.plugins.scene.as_mut().filter(|s| s.id == id) else {
            // (It was opened with its page elsewhere: there's nothing for it to come out of.)
            if let Some(p) = self.plugins.programs.get_mut(id).filter(|p| p.drawn()) {
                p.comes_up(None);
            }
            return;
        };
        ctx.request_repaint();
        if let Some(up) = s.up {
            if up.elapsed() > GONE {
                self.plugins.scene = None;
            }
            return;
        }
        let Some(p) = self.plugins.programs.get_mut(id) else { return };
        if p.popped {
            self.plugins.scene = None;
            return;
        }
        // (It's up already: it came back while it was being looked at elsewhere.)
        if p.ready() {
            s.up = Some(Instant::now());
            return;
        }
        if !p.drawn() || s.t < AT_LEAST {
            s.asked = None;
            return;
        }
        let at = pixels(placed, ctx.pixels_per_point());
        let taken = ctx.input(|i| i.events.iter().find_map(|e| match e {
            egui::Event::Screenshot { user_data, image, .. } if user_data.data.as_ref().is_some_and(|d| d.is::<ForAGame>()) => Some(image.clone()),
            _ => None,
        }));
        match (s.asked, taken) {
            (Some((_, was)), Some(whole)) if was == at => {
                p.comes_up(super::veil::Picture::of(&whole, at));
                s.up = Some(Instant::now());
            }
            (Some((t, was)), _) if was == at && t.elapsed() < NO_PICTURE => {}
            (Some((_, was)), _) if was == at => {
                p.comes_up(None);
                s.up = Some(Instant::now());
            }
            _ => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(ForAGame)));
                s.asked = Some((Instant::now(), at));
            }
        }
    }
}

/// How much of the page's own top bar there is, `t` after it was opened from a card: it comes as the page it was opened from goes.
pub(super) fn head_seen(s: Option<&Scene>, id: &str) -> f32 {
    s.filter(|s| s.id == id && s.from.is_some()).map_or(1.0, |s| eases((s.t - LEAVES) / 0.22))
}

/// Where a cover's drawn on this frame: that's where it comes from if it's opened.
pub(super) type Covers = std::collections::HashMap<String, (Instant, Rect)>;

#[cfg(test)]
mod tests {
    use super::*;

    /// Its cover goes from its card to the middle of the page, and is never bigger than it has pixels for; in the smallest window there's room under it for its name.
    #[test]
    fn its_cover_goes_to_the_middle() {
        let card = Rect::from_min_size(pos2(100.0, 400.0), vec2(265.0, 124.0));
        for area in [Rect::from_min_max(pos2(72.0, 60.0), pos2(1600.0, 1000.0)), Rect::from_min_max(pos2(72.0, 60.0), pos2(420.0, 360.0)), Rect::from_min_max(pos2(72.0, 60.0), pos2(2560.0, 1392.0))] {
            let r = poster(area);
            assert!(area.contains_rect(r) && r.width() <= 520.0 && area.bottom() - r.bottom() > 74.0, "{r:?} in {area:?}");
            let near = |a: Rect, b: Rect| (a.min - b.min).length() < 0.01 && (a.max - b.max).length() < 0.01;
            assert!(near(between(card, r, 0.0), card) && near(between(card, r, 1.0), r));
        }
        assert_eq!((eases(-1.0), eases(0.0), eases(1.0), eases(2.0)), (0.0, 0.0, 1.0, 1.0));
    }

    /// What's to be seen isn't skipped where a picture took long; and several passes over one picture are one.
    #[test]
    fn it_goes_by_the_pictures_there_were() {
        let mut s = Scene { id: "x".into(), t: 0.0, last: None, from: None, asked: None, up: None };
        assert_eq!((s.goes_on(10.0), s.goes_on(10.0)), (0.0, 0.0));
        assert!((s.goes_on(10.016) - 0.016).abs() < 1e-4);
        assert!((s.goes_on(10.516) - 0.0493).abs() < 1e-3, "half a second went by, and it's one step further");
    }

    /// What's photographed is what the program's window is put over, pixel for pixel (`programs` rounds it in the same way).
    #[test]
    fn its_the_same_part_of_the_window() {
        assert_eq!(pixels(Rect::from_min_max(pos2(72.0, 80.0), pos2(1600.0, 1000.0)), 1.5), (108, 120, 2292, 1380));
        assert_eq!(pixels(Rect::from_min_max(pos2(72.3, 80.0), pos2(1000.0, 700.4)), 1.25), (90, 100, 1160, 776));
    }

    /// Every cover of ours can be made soft, and it's dark where the cover's dark.
    #[test]
    fn a_cover_made_soft() {
        for id in ["hearthbound", "prop-bets", "torch-and-conquer", "pyropoly"] {
            let i = soft(super::super::shelf::cover_of(id).unwrap()).unwrap();
            assert_eq!(i.size, [384, 192]);
            // (No step from one pixel to the next that anybody'd see.)
            let step = i.pixels.windows(2).enumerate().filter(|(n, _)| (n + 1) % 384 != 0).map(|(_, w)| w[0].r().abs_diff(w[1].r())).max().unwrap();
            assert!(step <= 12, "{id}: {step}");
        }
    }
}
