//! A page of the casino's comes in whole (0.16.29). Come to for the first time, its pictures are still being made: a table's felt came a moment after its
//! lettering, the VIP Club's medals one after another. Till they're there it's dark, half a second at the most, and that goes in a moment. A page whose
//! pictures are all there is there at once, as it always was.

use std::hash::Hash;

use eframe::egui::{self, CornerRadius, Id, Rect};

use super::{col, pics, size};

/// How long a page's pictures are waited for, and how long its dark takes to go (seconds).
const MOST: f64 = 0.5;
const GOES: f64 = 0.16;

#[derive(Clone, Copy)]
struct Kept {
    page: Id,
    /// The pass it was last drawn in.
    seen: u64,
    since: f64,
    /// When its dark began to go.
    went: Option<f64>,
}

/// Before a page is drawn: what isn't there yet is counted from here.
pub fn begin() {
    pics::were_not_yet();
}

/// And after it (`page`: which it is): the dark over `r`, if anything on it wasn't there.
pub fn end(ui: &egui::Ui, r: Rect, page: impl Hash) {
    let k = dark(ui.ctx(), Id::new(page), pics::were_not_yet());
    if k > 0.0 {
        ui.painter().rect_filled(r, CornerRadius::ZERO, col::NIGHT.gamma_multiply(k));
        ui.ctx().request_repaint();
    }
}

/// How dark it is over a page (1: altogether), so many of its pictures still to come.
fn dark(ctx: &egui::Context, page: Id, to_come: u32) -> f32 {
    let (now, pass) = (ctx.input(|i| i.time), size::pass(ctx));
    ctx.data_mut(|d| {
        let kept = d.get_temp_mut_or_insert_with(Id::new("the casino's curtain"), || Kept { page: Id::NULL, seen: 0, since: now, went: None });
        if kept.page != page || kept.seen + 1 < pass {
            *kept = Kept { page, seen: pass, since: now, went: (to_come == 0).then_some(f64::NEG_INFINITY) };
        }
        kept.seen = pass;
        if kept.went.is_none() && (to_come == 0 || now - kept.since >= MOST) {
            kept.went = Some(now);
        }
        kept.went.map_or(1.0, |t| 1.0 - ((now - t) / GOES).min(1.0) as f32)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page is shown from `at` on, with so many of its pictures still to come in each frame: how dark each is.
    fn shown(ctx: &egui::Context, t: &mut f64, page: &str, to_come: impl Fn(usize) -> u32, frames: usize) -> Vec<f32> {
        (0..frames)
            .map(|i| {
                *t += 1.0 / 60.0;
                let mut k = 0.0;
                let _ = ctx.run(egui::RawInput { time: Some(*t), ..Default::default() }, |ctx| k = dark(ctx, Id::new(page), to_come(i)));
                k
            })
            .collect()
    }

    #[test]
    fn a_page_comes_in_whole() {
        let ctx = egui::Context::default();
        let t = &mut 1.0;
        // All there: never dark. What it asks for later (a card that's turned over) makes nothing dark.
        assert!(shown(&ctx, t, "lobby", |i| u32::from(i > 20), 60).iter().all(|k| *k == 0.0));
        // Its pictures come in the ninth frame.
        let k = shown(&ctx, t, "vip", |i| if i < 8 { 3 } else { 0 }, 40);
        assert!(k[..9].iter().all(|k| *k == 1.0) && k[8..].windows(2).all(|w| w[1] <= w[0]) && k[19] == 0.0, "{k:?}");
        // One that never comes isn't waited for long.
        let k = shown(&ctx, t, "roulette", |_| 1, 60);
        assert!(k[28] == 1.0 && k[42] == 0.0, "{k:?}");
        // Come back to, it's waited for again if there's anything to wait for.
        assert_eq!(shown(&ctx, t, "vip", |_| 0, 1), [0.0]);
        assert_eq!(shown(&ctx, t, "roulette", |_| 2, 2), [1.0, 1.0]);
    }
}
