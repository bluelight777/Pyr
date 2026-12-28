//! Pyr's own dark strip along the top of its window (like Discord's): its flame and name, then its
//! version and the updater.
//!
//! On Windows it's the window's frame too, in place of the system's white one, so it also handles
//! dragging, double-click to maximize, the minimize / maximize / close buttons and resizing from the
//! edges. On Linux the desktop has the window's frame (Hyprland draws none at all), and the strip is only
//! what's on it (0.16.25, Blue: "Prog is on Omarchy and his version number and update button is on the
//! left, it should be on the top": they were at the bottom of the server list there).

use eframe::egui::{self, Align2, Color32, CursorIcon, Pos2, Rect, ResizeDirection, Sense, Stroke, ViewportCommand, pos2, vec2};

use crate::theme;

/// Height of the strip.
pub const HEIGHT: f32 = 24.0;
const BUTTON_W: f32 = 44.0;
/// How close to the window's edge the pointer must be to resize it.
const GRIP: f32 = 5.0;

/// Whether the strip is the window's frame: on Windows (and, to see it elsewhere, in development builds
/// run with `PYR_DEV_TITLE_STRIP` set).
pub fn is_the_frame() -> bool {
    cfg!(windows) || (cfg!(debug_assertions) && pyr_proto::env_set("DEV_TITLE_STRIP"))
}

/// The window as compact mode has it (compact.rs): the slim one or not, and whether that's kept over the other
/// windows (None: it can't be asked for on this desktop).
#[derive(Clone, Copy, Default)]
pub struct Folds {
    pub slim: bool,
    pub on_top: Option<bool>,
}

/// What a button in the strip asked for: compact mode on or off, or the slim window kept over the others or not.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Asked {
    Compact(bool),
    OnTop(bool),
}

/// The buttons at the strip's right end, from the left, and how wide each is. (`folds` none: there's no changing the
/// window's size now.)
fn buttons(frame: bool, folds: Option<Folds>) -> (Vec<Btn>, f32) {
    let mut all = Vec::new();
    let slim = folds.is_some_and(|f| f.slim);
    if let Some(f) = folds {
        if slim && f.on_top.is_some() {
            all.push(Btn::Pin);
        }
        all.push(Btn::Fold);
    }
    if frame {
        all.push(Btn::Min);
        // (The slim one opens out instead.)
        if !slim {
            all.push(Btn::Max);
        }
        all.push(Btn::Close);
    }
    (all, if slim { 34.0 } else { BUTTON_W })
}

/// Draws the strip, and as the window's frame handles resizing. Call first thing in `update`.
/// `covered`: Pyr itself has something over its whole window (a share or a game full screen), and the
/// strip with it. `after_name(ui, x, y, right)` draws what goes right after Pyr's name (the version and the
/// updater), from `x` along and centred on `y`, and clear of what's at `right` (the window's buttons).
pub fn show(ctx: &egui::Context, title: &str, covered: bool, folds: Option<Folds>, after_name: impl FnOnce(&mut egui::Ui, f32, f32, f32) -> f32) -> Option<Asked> {
    let frame = is_the_frame();
    let (fullscreen, maximized) = ctx.input(|i| (i.viewport().fullscreen.unwrap_or(false), i.viewport().maximized.unwrap_or(false)));
    // (Full screen by the desktop's own doing, as a tiling one's shortcut has it, leaves Pyr as it was:
    // the strip stays, or there'd be nowhere to update from.)
    if covered || (frame && fullscreen) {
        return None;
    }
    let mut asked = None;
    if frame && !maximized {
        resize_edges(ctx);
    }
    egui::TopBottomPanel::top("pyr-title-bar")
        .exact_height(HEIGHT)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::new().fill(theme::panel(theme::RAIL(), false)))
        .show(ctx, |ui| {
            let full = ui.max_rect();
            let (all, each) = buttons(frame, folds);
            let folds = folds.unwrap_or_default();
            let buttons_w = each * all.len() as f32;
            if frame {
                let drag_rect = Rect::from_min_max(full.min, pos2(full.max.x - buttons_w, full.max.y));
                // Dragging moves the window; double-click maximizes / restores (or opens the slim one out).
                let drag = ui.interact(drag_rect, ui.id().with("drag"), Sense::click_and_drag());
                if drag.double_clicked() && folds.slim {
                    asked = Some(Asked::Compact(false));
                } else if drag.double_clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                } else if folds.slim && drag.is_pointer_button_down_on() && crate::popped::drag_pyr(ctx) {
                    // (The slim one's caught by the screen's edges, and by a share that's out: 0.17.3, popped.rs.)
                } else if drag.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
            }
            let p = ui.painter().clone();
            // Pyr's flame and name, then the version and the updater (see `update_chip`).
            crate::icons::flame(&p, Rect::from_center_size(pos2(full.left() + 17.0, full.center().y), vec2(13.0, 13.0)));
            let name = p.text(pos2(full.left() + 28.0, full.center().y), Align2::LEFT_CENTER, title, theme::bold_font(12.0), theme::MUTED());
            after_name(ui, name.right() + 3.0, full.center().y, full.max.x - buttons_w - 4.0);
            let mut x = full.max.x - buttons_w;
            for kind in all {
                let r = Rect::from_min_size(pos2(x, full.min.y), vec2(each, HEIGHT));
                x += each;
                let resp = ui.interact(r, ui.id().with(kind as u8), Sense::click());
                let hover = resp.hovered();
                if hover {
                    let bg = if kind == Btn::Close { Color32::from_rgb(0xd8, 0x3b, 0x3b) } else { theme::HOVER() };
                    p.rect_filled(r, 0.0, bg);
                }
                let col = if hover { theme::TEXT() } else { theme::MUTED() };
                let pinned = folds.on_top == Some(true);
                let icon = Rect::from_center_size(r.center(), vec2(13.0, 13.0));
                match kind {
                    Btn::Fold if folds.slim => crate::icons::expand(&p, icon, col),
                    Btn::Fold => crate::icons::compact(&p, icon, col),
                    Btn::Pin => crate::icons::pin(&p, icon, if pinned { theme::EMBER2() } else { col }, pinned),
                    _ => draw_glyph(&p, kind, r.center(), maximized, col),
                }
                let clicked = resp.clicked();
                let tip = match kind {
                    Btn::Fold if folds.slim => "Back to the full window",
                    Btn::Fold => "Compact mode: Pyr made slim, to keep beside a game",
                    Btn::Pin if pinned => "On top of your other windows. Click to let them over it",
                    Btn::Pin => "Keep it on top of your other windows",
                    _ => "",
                };
                if !tip.is_empty() {
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip));
                    resp.on_hover_text(tip);
                }
                if clicked {
                    match kind {
                        Btn::Fold => asked = Some(Asked::Compact(!folds.slim)),
                        Btn::Pin => asked = Some(Asked::OnTop(!pinned)),
                        Btn::Min => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                        Btn::Max => ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized)),
                        // The same as the system close button: hides to the tray if that's on.
                        Btn::Close => ctx.send_viewport_cmd(ViewportCommand::Close),
                    }
                }
            }
        });
    asked
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Btn {
    Min,
    Max,
    Close,
    /// Compact mode, and back.
    Fold,
    Pin,
}

fn draw_glyph(p: &egui::Painter, kind: Btn, c: Pos2, maximized: bool, col: Color32) {
    let s = Stroke::new(1.0_f32, col);
    match kind {
        Btn::Min => {
            p.line_segment([pos2(c.x - 5.0, c.y), pos2(c.x + 5.0, c.y)], s);
        }
        Btn::Max if maximized => {
            // Two overlapping squares: "restore".
            p.rect_stroke(Rect::from_center_size(c + vec2(-1.5, 1.5), vec2(8.0, 8.0)), 1.0, s, egui::StrokeKind::Middle);
            p.line_segment([pos2(c.x - 3.0, c.y - 5.0), pos2(c.x + 5.0, c.y - 5.0)], s);
            p.line_segment([pos2(c.x + 5.0, c.y - 5.0), pos2(c.x + 5.0, c.y + 3.0)], s);
        }
        Btn::Max => {
            p.rect_stroke(Rect::from_center_size(c, vec2(10.0, 10.0)), 1.0, s, egui::StrokeKind::Middle);
        }
        Btn::Close => {
            p.line_segment([pos2(c.x - 5.0, c.y - 5.0), pos2(c.x + 5.0, c.y + 5.0)], s);
            p.line_segment([pos2(c.x + 5.0, c.y - 5.0), pos2(c.x - 5.0, c.y + 5.0)], s);
        }
        // (Icons: see `show`.)
        Btn::Fold | Btn::Pin => {}
    }
}

/// `r` kept clear of the window's edges, where Pyr is resized from: a program's window shown
/// over Pyr's (Hearthbound, Pyropoly...) would cover them, and the window could then be resized
/// only from its top (Blue, Nov 30: "I cannot resize the window from the bottom or most of the
/// right side... I want to be able to resize Pyr/Hearthbound from any side"). Maximized or full
/// screen there are no edges to keep clear.
pub fn clear_of_edges(ctx: &egui::Context, r: Rect) -> Rect {
    if !is_the_frame() {
        return r;
    }
    let (fullscreen, maximized) = ctx.input(|i| (i.viewport().fullscreen.unwrap_or(false), i.viewport().maximized.unwrap_or(false)));
    if fullscreen || maximized {
        return r;
    }
    inset_from(ctx.viewport_rect(), r, GRIP + 1.0)
}

/// `r` at least `m` in from each edge of `screen` (only where it reaches that close).
fn inset_from(screen: Rect, r: Rect, m: f32) -> Rect {
    Rect::from_min_max(
        pos2(r.min.x.max(screen.min.x + m), r.min.y.max(screen.min.y + m)),
        pos2(r.max.x.min(screen.max.x - m), r.max.y.min(screen.max.y - m)),
    )
}

/// With no system frame, resizing is done by pressing near the window's edges.
fn resize_edges(ctx: &egui::Context) {
    let screen = ctx.viewport_rect();
    // (In it: a window that's just been made smaller may have left the pointer behind, off its edge.)
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()).filter(|p| screen.contains(*p)) else { return };
    let (l, r) = (pos.x - screen.left() < GRIP, screen.right() - pos.x < GRIP);
    let (t, b) = (pos.y - screen.top() < GRIP, screen.bottom() - pos.y < GRIP);
    let dir = match (l, r, t, b) {
        (true, _, true, _) => ResizeDirection::NorthWest,
        (_, true, true, _) => ResizeDirection::NorthEast,
        (true, _, _, true) => ResizeDirection::SouthWest,
        (_, true, _, true) => ResizeDirection::SouthEast,
        (true, ..) => ResizeDirection::West,
        (_, true, ..) => ResizeDirection::East,
        (_, _, true, _) => ResizeDirection::North,
        (_, _, _, true) => ResizeDirection::South,
        _ => return,
    };
    ctx.set_cursor_icon(match dir {
        ResizeDirection::NorthWest | ResizeDirection::SouthEast => CursorIcon::ResizeNwSe,
        ResizeDirection::NorthEast | ResizeDirection::SouthWest => CursorIcon::ResizeNeSw,
        ResizeDirection::West | ResizeDirection::East => CursorIcon::ResizeHorizontal,
        _ => CursorIcon::ResizeVertical,
    });
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The window's own buttons stay where they were, compact mode's is left of them, and the narrowest slim
    /// window has room for all of its own with Pyr's name and version.
    #[test]
    fn the_strip_has_a_way_into_compact_mode_and_out() {
        let full = buttons(true, Some(Folds { slim: false, on_top: Some(false) }));
        assert!(full.0 == [Btn::Fold, Btn::Min, Btn::Max, Btn::Close] && full.1 == BUTTON_W);
        let slim = buttons(true, Some(Folds { slim: true, on_top: Some(true) }));
        assert!(slim.0 == [Btn::Pin, Btn::Fold, Btn::Min, Btn::Close]);
        assert!(slim.1 * 4.0 <= crate::compact::SLIM_LEAST.x - 130.0);
        // Where the desktop has the window's frame, only what's Pyr's.
        assert!(buttons(false, Some(Folds::default())).0 == [Btn::Fold]);
        assert!(buttons(false, Some(Folds { slim: true, on_top: None })).0 == [Btn::Fold], "no pin where it can't be asked for");
        // While an update's put in, the window stays as it is.
        assert!(buttons(true, None).0 == [Btn::Min, Btn::Max, Btn::Close] && buttons(false, None).0.is_empty());
    }

    #[test]
    fn a_program_leaves_the_edges_to_resize_from() {
        let screen = Rect::from_min_max(pos2(0.0, 0.0), pos2(1600.0, 900.0));
        // A program's page reaching the right and bottom edges (the rail to its left, the
        // page's header above): kept a grip and a point in from both, as it was elsewhere.
        let page = Rect::from_min_max(pos2(110.0, 80.0), pos2(1600.0, 900.0));
        let r = inset_from(screen, page, GRIP + 1.0);
        assert_eq!(r, Rect::from_min_max(pos2(110.0, 80.0), pos2(1594.0, 894.0)));
        // The pointer at the very edge, and a grip in, is Pyr's (not over the program).
        for x in [1599.0, 1600.0 - GRIP + 0.5] {
            assert!(!r.contains(pos2(x, 500.0)) && screen.right() - x < GRIP);
        }
        for y in [899.0, 900.0 - GRIP + 0.5] {
            assert!(!r.contains(pos2(800.0, y)) && screen.bottom() - y < GRIP);
        }
        // Clear already: as it is.
        let inner = Rect::from_min_max(pos2(110.0, 80.0), pos2(1500.0, 800.0));
        assert_eq!(inset_from(screen, inner, GRIP + 1.0), inner);
    }
}
