//! The soundboard's volume and mute, wherever they show (0.16.23, Blue: "allow people to mute, turn
//! up or turn down the soundboard, make it easy to find and easy to use and make it look
//! amazing"): at the top of the soundboard, first thing there (0.16.24, Blue: "When I click the
//! soundboard button I want to be able to adjust the global volume", "one bar that sets the volume of
//! the soundboard no matter who's playing sounds", "but only on my end"), on a strip of the mixer's
//! desk, and on the buttons that open it (right-click one, or turn the wheel over it). One look
//! everywhere: a speaker that mutes, and a fader that lights up as it goes, hot past 100%. It's heard
//! as it moves, sounds already playing too, anyone's; and it's for me only: what I play, the others
//! still hear.

use std::time::Duration;

use eframe::egui::{self, Align2, Color32, Rect, RichText, Sense, Stroke, StrokeKind, pos2, vec2};
use pyr_engine::state::AppState;

use crate::app::Act;
use crate::{icons, theme};

/// How loud it goes, as the mixer's faders do.
const MAX: f32 = 2.0;
/// A notch of the mouse wheel.
const NOTCH: f32 = 0.05;
/// What it's for, said wherever it's pointed at.
const FOR_ME: &str = "For you only: what you play, the others still hear.";
/// How high `board` is.
pub(crate) const BOARD_H: f32 = 80.0;

/// What was done with it this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Turned {
    /// Being turned (heard, not kept yet).
    To(f32),
    /// Let go of there (kept).
    Set(f32),
    Muted(bool),
}

impl Turned {
    pub(crate) fn act(self) -> Act {
        match self {
            Turned::To(volume) => Act::BoardVolume { volume, save: false },
            Turned::Set(volume) => Act::BoardVolume { volume, save: true },
            Turned::Muted(off) => Act::BoardMuted(off),
        }
    }
}

/// The volume at `x` along a fader from `left` to `right`: 100% clicks into place.
pub(crate) fn value_at(x: f32, left: f32, right: f32) -> f32 {
    let v = ((x - left) / (right - left).max(1.0) * MAX).clamp(0.0, MAX);
    if (v - 1.0).abs() < 0.04 { 1.0 } else { (v * 100.0).round() / 100.0 }
}

/// A notch up or down from `v`, on the twentieths.
fn notch(v: f32, up: bool) -> f32 {
    let k = (v / NOTCH).round() + if up { 1.0 } else { -1.0 };
    ((k * NOTCH).clamp(0.0, MAX) * 100.0).round() / 100.0
}

/// The mouse wheel turned with the pointer `over` it: a notch (nothing else scrolls with it).
fn wheel(ui: &egui::Ui, over: bool, v: f32) -> Option<Turned> {
    if !over {
        return None;
    }
    let turned = ui.input(|i| i.raw_scroll_delta.y);
    if turned == 0.0 {
        return None;
    }
    ui.input_mut(|i| {
        i.raw_scroll_delta = egui::Vec2::ZERO;
        i.smooth_scroll_delta = egui::Vec2::ZERO;
    });
    Some(Turned::Set(notch(v, turned > 0.0)))
}

/// What a volume glows in: embers low, bright at 100%, white hot past it.
fn heat(v: f32) -> Color32 {
    if v <= 1.0 {
        theme::mix(theme::mix(theme::EMBER(), Color32::BLACK, 0.35), theme::EMBER2(), v)
    } else {
        theme::mix(theme::EMBER2(), Color32::from_rgb(0xff, 0xf2, 0xdc), (v - 1.0) * 0.8)
    }
}

/// The speaker: its waves light one after another as it gets louder; crossed out, muted.
fn speaker(p: &egui::Painter, r: Rect, v: f32, off: bool, c: Color32) {
    if off {
        icons::speaker_off(p, r, theme::LIVE());
        return;
    }
    let s = r.width();
    let at = |x: f32, y: f32| pos2(r.left() + s * x, r.top() + s * y);
    p.add(egui::Shape::convex_polygon(vec![at(0.06, 0.38), at(0.24, 0.38), at(0.44, 0.18), at(0.44, 0.82), at(0.24, 0.62), at(0.06, 0.62)], c, Stroke::NONE));
    let from = pos2(r.left() + s * 0.44, r.center().y);
    for (rad, least) in [(0.17f32, 0.0f32), (0.31, 0.6), (0.45, 1.2)] {
        let on = ((v - least) / 0.35).clamp(0.0, 1.0);
        let wave: Vec<_> = (0..=12)
            .map(|k| {
                let a = -0.9 + 1.8 * k as f32 / 12.0;
                from + s * rad * vec2(a.cos(), a.sin())
            })
            .collect();
        p.add(egui::Shape::line(wave, Stroke::new(s * 0.085, theme::mix(c.gamma_multiply(0.22), c, on))));
    }
}

/// (0.16.24) The one volume of everything anyone plays, in `r` at the top of the soundboard
/// (`BOARD_H` high): what it is and how loud in words, and its fader all the way across.
pub(crate) fn board(ui: &mut egui::Ui, r: Rect, volume: f32, off: bool, playing: bool) -> Option<Turned> {
    ui.painter().rect_filled(r, crate::theme::r(10), theme::ELEV());
    let line = Rect::from_min_max(pos2(r.left() + 6.0, r.top() + 27.0), pos2(r.right() - 6.0, r.top() + 59.0));
    let did = fader(ui, egui::Id::new("soundboard-volume"), line, volume, off, playing, false);
    // (What it's just been turned to, not what it was.)
    let (v, off) = match did {
        Some(Turned::To(v) | Turned::Set(v)) => (v, false),
        Some(Turned::Muted(m)) => (volume, m),
        None => (volume, off),
    };
    let p = ui.painter();
    p.text(pos2(r.left() + 14.0, r.top() + 17.0), Align2::LEFT_CENTER, "Soundboard volume", theme::bold_font(14.0), theme::TEXT());
    let (says, c) = if off { ("Muted".to_string(), theme::LIVE()) } else { (crate::mixer::percent(v), if (v - 1.0).abs() < 0.001 { theme::TEXT() } else { theme::EMBER2() }) };
    p.text(pos2(r.right() - 14.0, r.top() + 17.0), Align2::RIGHT_CENTER, says, theme::bold_font(14.0), c);
    let whose = if off { "Muted for you, whoever plays. The others still hear the sounds you play." } else { "Every sound, whoever plays it. Only you hear the difference." };
    p.text(pos2(r.left() + 14.0, r.bottom() - 13.0), Align2::LEFT_CENTER, whose, theme::font(11.5), theme::MUTED());
    did
}

/// The volume and its mute in `r` (about 30 high): the speaker at the left, with room for it the
/// fader beside it, and past 200 wide its percentage too. `playing`: a sound is, and it shimmers.
/// Returns what was done with it.
pub(crate) fn bar(ui: &mut egui::Ui, id: egui::Id, r: Rect, volume: f32, off: bool, playing: bool) -> Option<Turned> {
    fader(ui, id, r, volume, off, playing, r.width() > 200.0)
}

/// `bar`, its percentage beside it if `readout`.
fn fader(ui: &mut egui::Ui, id: egui::Id, r: Rect, volume: f32, off: bool, playing: bool, readout: bool) -> Option<Turned> {
    let mut did = None;
    let side = r.height().min(34.0);
    let now = ui.input(|i| i.time) as f32;

    // ---- the speaker: click for mute
    let sr = Rect::from_center_size(pos2(r.left() + side / 2.0, r.center().y), vec2(side, side));
    let sp = ui.interact(sr, id.with("mute"), Sense::click());
    if sp.hovered() {
        ui.painter().rect_filled(sr.shrink(1.0), crate::theme::r(8), theme::ELEV2());
    }
    let c = if sp.hovered() { theme::TEXT() } else { theme::mix(theme::TEXT(), heat(volume), 0.45) };
    speaker(ui.painter(), Rect::from_center_size(sr.center(), vec2(side * 0.58, side * 0.58)), volume, off, c);
    did = did.or(wheel(ui, sp.hovered(), volume));
    if sp.clicked() {
        did = Some(Turned::Muted(!off));
    }
    let what = if off { "The soundboard is muted. Click to hear it again." } else { "Mute the soundboard" };
    let more = if r.width() < 80.0 { format!("\nTurn the mouse wheel over it for its volume ({}).", crate::mixer::percent(volume)) } else { String::new() };
    sp.on_hover_text(format!("{what}{more}\n{FOR_ME}"));

    // ---- the fader
    let left = sr.right() + 12.0;
    let right = r.right() - if readout { 56.0 } else { 12.0 };
    if right - left < 40.0 {
        return did;
    }
    let y = r.center().y;
    let grab = Rect::from_min_max(pos2(left - 9.0, r.top()), pos2(right + 9.0, r.bottom()));
    let fr = ui.interact(grab, id.with("fader"), Sense::click_and_drag());
    let pointed = || fr.interact_pointer_pos().map(|q| value_at(q.x, left, right));
    if fr.double_clicked() {
        did = Some(Turned::Set(1.0));
    } else if fr.drag_stopped() {
        did = Some(Turned::Set(pointed().unwrap_or(volume)));
    } else if fr.dragged() || fr.drag_started() {
        did = pointed().map(Turned::To);
    } else if fr.clicked() {
        did = pointed().map(Turned::Set);
    } else {
        did = did.or(wheel(ui, fr.hovered(), volume));
    }
    let (v, off) = match did {
        Some(Turned::To(v) | Turned::Set(v)) => (v, false),
        Some(Turned::Muted(m)) => (volume, m),
        None => (volume, off),
    };
    let x_of = |v: f32| left + (v / MAX).clamp(0.0, 1.0) * (right - left);
    let x = x_of(v);
    let held = fr.dragged();
    let near = held || fr.hovered();
    let p = ui.painter();
    // The groove, sunk in, with a notch at 100%.
    let groove = Rect::from_min_max(pos2(left - 3.0, y - 3.5), pos2(right + 3.0, y + 3.5));
    p.rect_filled(groove, crate::theme::r(4), Color32::from_black_alpha(170));
    p.rect_stroke(groove, crate::theme::r(4), Stroke::new(1.0f32, Color32::from_white_alpha(12)), StrokeKind::Outside);
    let one = x_of(1.0);
    let notch_c = if off { theme::DIM().gamma_multiply(0.5) } else { theme::EMBER2().gamma_multiply(if near { 1.0 } else { 0.6 }) };
    for dy in [-9.0f32, 6.0] {
        p.line_segment([pos2(one, y + dy), pos2(one, y + dy + 3.0)], Stroke::new(1.5f32, notch_c));
    }
    // Lit up to the cap: embers to white hot, and while a sound plays a shimmer runs along it.
    if x > left + 0.5 {
        let n = 28u32;
        // (`grow`: how far from its end it comes up to full, so that the glow has no straight edge.)
        let band = |half: f32, alpha: f32, edge: f32, grow: f32| {
            let mut m = egui::Mesh::default();
            for k in 0..=n {
                let t = k as f32 / n as f32;
                let px = left + (x - left) * t;
                let wave = if playing && !off { 0.78 + 0.32 * (now * 10.0 - px * 0.11).sin() } else { 1.0 };
                let c = if off { theme::DIM().gamma_multiply(0.55) } else { heat(v * t) };
                let up = if grow > 0.0 { ((px - left) / grow).clamp(0.0, 1.0) } else { 1.0 };
                let c = theme::mix(c, Color32::WHITE, ((wave - 1.0) * 1.4).clamp(0.0, 0.4)).gamma_multiply((alpha * up * wave.min(1.0)).clamp(0.0, 1.0));
                m.colored_vertex(pos2(px, y - half), c.gamma_multiply(edge));
                m.colored_vertex(pos2(px, y), c);
                m.colored_vertex(pos2(px, y + half), c.gamma_multiply(edge));
            }
            for k in 0..n {
                let (a, b) = (3 * k, 3 * (k + 1));
                for t in [[a, a + 1, b + 1], [a, b, b + 1], [a + 1, a + 2, b + 2], [a + 1, b + 1, b + 2]] {
                    m.add_triangle(t[0], t[1], t[2]);
                }
            }
            p.add(egui::Shape::mesh(m));
        };
        if !off {
            band(if near || playing { 11.0 } else { 8.5 }, if near || playing { 0.42 } else { 0.28 }, 0.0, 22.0);
        }
        p.circle_filled(pos2(left, y), 2.5, if off { theme::DIM().gamma_multiply(0.55) } else { heat(0.0) });
        band(2.5, 1.0, 0.9, 0.0);
    }
    // The cap: the desk's own little block of metal, a line across it, lit while it's held.
    let cap = Rect::from_center_size(pos2(x, y), vec2(13.0, 22.0));
    p.rect_filled(cap.translate(vec2(0.0, 2.5)).expand(1.0), crate::theme::r(5), Color32::from_black_alpha(120));
    let (top, low) = if off {
        (Color32::from_rgb(0x8d, 0x87, 0x82), Color32::from_rgb(0x55, 0x50, 0x4c))
    } else {
        (Color32::from_rgb(0xf6, 0xf0, 0xea), Color32::from_rgb(0x9c, 0x93, 0x8b))
    };
    crate::mixer::gradient_rect(p, cap, 4.0, top, low);
    p.rect_stroke(cap, crate::theme::r(4), Stroke::new(1.0f32, Color32::from_black_alpha(140)), StrokeKind::Inside);
    let line = if near && !off { heat(v.max(0.5)) } else { Color32::from_rgb(0x3a, 0x33, 0x2e) };
    p.line_segment([pos2(x, cap.top() + 4.0), pos2(x, cap.bottom() - 4.0)], Stroke::new(2.0f32, line));
    if held {
        p.rect_stroke(cap.expand(2.5), crate::theme::r(6), Stroke::new(1.5f32, heat(v).gamma_multiply(0.8)), StrokeKind::Outside);
    }
    if readout {
        let (text, font, c) = if off {
            ("Muted".to_string(), theme::bold_font(12.0), theme::LIVE())
        } else {
            (crate::mixer::percent(v), theme::mono(12.5), if (v - 1.0).abs() < 0.001 { theme::TEXT() } else { theme::EMBER2() })
        };
        p.text(pos2(r.right() - 6.0, y), Align2::RIGHT_CENTER, text, font, c);
    } else if held {
        // (Too narrow for its number: it rides over the cap while it's held.)
        let over = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, id.with("bubble")));
        let g = over.layout_no_wrap(crate::mixer::percent(v), theme::bold_font(12.0), Color32::WHITE);
        let b = Rect::from_center_size(pos2(x, cap.top() - 18.0), g.size() + vec2(16.0, 8.0));
        over.rect_filled(b, crate::theme::r(8), theme::mix(Color32::BLACK, heat(v), 0.28));
        over.rect_stroke(b, crate::theme::r(8), Stroke::new(1.0f32, heat(v)), StrokeKind::Inside);
        over.galley(b.min + vec2(8.0, 4.0), g, Color32::WHITE);
    }
    if !held {
        let is = if off { "The soundboard is muted (turning this brings it back).".to_string() } else { format!("Soundboard volume: {}", crate::mixer::percent(v)) };
        fr.on_hover_text(format!("{is}\nDrag it, or turn the mouse wheel over it. Double-click for 100%.\n{FOR_ME}"));
    }
    if playing && !off {
        ui.ctx().request_repaint_after(Duration::from_millis(33));
    }
    did
}

/// On a soundboard button (the voice panel's, and the call's round one): right-click for the volume
/// and the mute, the mouse wheel turns it, and while it's muted a little crossed-out speaker says so.
pub(crate) fn on_button(ui: &mut egui::Ui, resp: &egui::Response, st: &AppState, playing: bool, acts: &mut Vec<Act>) {
    let (v, off) = (st.settings.soundboard_volume, st.settings.soundboard_off);
    if let Some(t) = wheel(ui, resp.hovered(), v) {
        acts.push(t.act());
    }
    if off {
        let b = Rect::from_center_size(resp.rect.right_top() + vec2(-7.0, 7.0), vec2(11.0, 11.0));
        ui.painter().circle_filled(b.center(), 7.0, theme::ELEV());
        icons::speaker_off(ui.painter(), b, theme::LIVE());
    }
    resp.context_menu(|ui| {
        crate::menu::style(ui);
        crate::menu::header(ui, "Soundboard volume");
        let (r, _) = ui.allocate_exact_size(vec2(286.0, 34.0), Sense::hover());
        let mut did = bar(ui, ui.id().with("board-menu"), Rect::from_min_max(r.min + vec2(2.0, 0.0), r.max), v, off, playing);
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(RichText::new(FOR_ME).size(11.5).color(theme::DIM()));
        });
        ui.add_space(2.0);
        // The wheel turns it anywhere over this, not only over its fader.
        did = did.or(wheel(ui, ui.ui_contains_pointer(), v));
        if let Some(t) = did {
            acts.push(t.act());
        }
    });
}

/// Those buttons' tip: what it opens, how loud it is, and how to turn it from there.
pub(crate) fn button_tip(st: &AppState) -> String {
    let now = if st.settings.soundboard_off { "muted for you".to_string() } else { crate::mixer::percent(st.settings.soundboard_volume) };
    format!("Soundboard ({now})\nThe mouse wheel turns it up or down. Right-click: volume and mute")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fader_goes_to_200_and_clicks_into_100() {
        assert_eq!(value_at(100.0, 100.0, 300.0), 0.0);
        assert_eq!(value_at(300.0, 100.0, 300.0), 2.0);
        assert_eq!(value_at(200.0, 100.0, 300.0), 1.0);
        assert_eq!(value_at(203.0, 100.0, 300.0), 1.0, "near 100% it clicks into place");
        assert_eq!(value_at(170.0, 100.0, 300.0), 0.7);
        assert_eq!((value_at(20.0, 100.0, 300.0), value_at(900.0, 100.0, 300.0)), (0.0, 2.0), "held past its ends");
        // A notch of the wheel: twentieths, whatever it was at, and no further than its ends.
        assert_eq!((notch(0.7, true), notch(0.7, false)), (0.75, 0.65));
        assert_eq!((notch(0.68, true), notch(0.0, false), notch(2.0, true)), (0.75, 0.0, 2.0));
    }

    /// Clicked on its speaker it's muted, and dragged it's turned, wherever it's drawn, wide or
    /// narrow; the wheel turns it too.
    #[test]
    fn it_mutes_and_turns_by_hand_in_every_size() {
        for w in [40.0f32, 158.0, 330.0] {
            let ctx = egui::Context::default();
            theme::install_fonts(&ctx, None);
            let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(600.0, 200.0));
            let r = Rect::from_min_size(pos2(50.0, 80.0), vec2(w, 34.0));
            let run = |events: Vec<egui::Event>| {
                let mut did = None;
                let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| did = bar(ui, egui::Id::new("t"), r, 0.7, false, true));
                });
                did
            };
            let press = |at: egui::Pos2, down: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: down, modifiers: Default::default() };
            let mute = pos2(67.0, 97.0);
            run(vec![]);
            run(vec![egui::Event::PointerMoved(mute)]);
            run(vec![press(mute, true)]);
            assert_eq!(run(vec![press(mute, false)]), Some(Turned::Muted(true)), "{w} wide: its speaker mutes it");
            if w > 100.0 {
                let at = pos2(r.right() - if w > 200.0 { 56.0 } else { 12.0 }, 97.0);
                run(vec![egui::Event::PointerMoved(at)]);
                run(vec![press(at, true)]);
                let held = run(vec![egui::Event::PointerMoved(at - vec2(8.0, 0.0))]);
                assert!(matches!(held, Some(Turned::To(v)) if v > 1.7), "{w} wide: held near its end ({held:?})");
                let let_go = run(vec![press(at - vec2(8.0, 0.0), false)]);
                assert!(matches!(let_go, Some(Turned::Set(v)) if v > 1.7), "{w} wide: let go of there ({let_go:?})");
            }
        }
    }
}
