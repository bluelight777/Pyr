//! What drops down from a button in the casino, or comes up on a right click there: lacquer in a gold rim, its rows lit gold under the pointer, a switch
//! on those that are on or off, a tick on the one there is now. (They were Pyr's own menus (menu.rs), flat and in whatever skin Pyr's in, in the middle of
//! the casino's gold: a table's ☰, Auto, the bets, the games' volume, + Invite, the emotes.)

use eframe::egui::{self, Align2, Color32, CornerRadius, Popup, Rect, Response, Sense, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};

use super::look::{self, INK, QUIET, SAID};
use super::{col, mix};
use crate::theme;

/// (What a menu opens on is its own, wherever it's drawn: the same as in the rest of Pyr.)
pub use crate::menu::own;

/// The room between a menu's rim and its rows.
const EDGE: f32 = 8.0;
/// A row's height.
const ROW: f32 = 35.0;
/// The room for a row's picture, before its words.
const SLOT: f32 = 31.0;
/// The least a menu's as wide as.
const LEAST: f32 = 214.0;

/// A row's picture: what draws it, in the square and the colour it's given.
pub type Icon = fn(&egui::Painter, Rect, Color32);

const fn c(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// The menu that opens from `resp` when it's clicked, `at` which side of it, with `rows` in it. What they came to, while it's open.
pub fn under<R>(resp: &Response, at: egui::RectAlign, rows: impl FnOnce(&mut egui::Ui) -> R) -> Option<R> {
    show(Popup::menu(resp).gap(4.0).align(at), rows)
}

/// The menu a right click on `resp` opens, where the pointer is.
pub fn right_click<R>(resp: &Response, rows: impl FnOnce(&mut egui::Ui) -> R) -> Option<R> {
    show(Popup::context_menu(resp), rows)
}

fn show<R>(popup: Popup<'_>, rows: impl FnOnce(&mut egui::Ui) -> R) -> Option<R> {
    // (A click beside it shuts it, and a row that's done what it does (`ui.close`); one on a switch or a box to type in doesn't.)
    let popup = popup.close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).frame(egui::Frame::new().inner_margin(EDGE)).layout(egui::Layout::top_down_justified(egui::Align::Min));
    let out = popup.show(|ui| {
        let ctx = ui.ctx().clone();
        // (What's behind the rows is drawn before them, so as big as they were the last time: nobody sees the first, while egui's finding out.)
        let key = ui.id().with("casino-menu");
        let was: Option<Vec2> = ctx.data(|d| d.get_temp(key));
        let corner = ui.max_rect().min - Vec2::splat(EDGE);
        let mut p = ui.painter().clone();
        p.set_clip_rect(ctx.content_rect());
        if let Some(size) = was {
            let r = Rect::from_min_size(corner, size);
            look::shadow(&p, r, 14.0, 1.0);
            look::panel(&p, r, 14.0, col::GOLD, 0.22);
        }
        look::dress(ui);
        ui.spacing_mut().item_spacing = vec2(8.0, 2.0);
        ui.set_min_width(LEAST);
        let out = rows(ui);
        let size = ui.min_rect().max + Vec2::splat(EDGE) - corner;
        if was != Some(size) {
            ctx.data_mut(|d| d.insert_temp(key, size));
            ctx.request_repaint();
        }
        out
    });
    out.map(|o| o.inner)
}

/// What's at a row's right end.
#[derive(Clone, Copy)]
enum End {
    Nothing,
    /// On or off.
    Switch(bool),
    /// Whether it's the one there is now.
    Tick(bool),
}

/// A row: it does what it says when it's clicked.
pub fn row(ui: &mut egui::Ui, icon: Icon, text: &str) -> Response {
    any(ui, Some(icon), text, End::Nothing, false, true)
}

/// The same, quiet while it can't be done.
pub fn row_if(ui: &mut egui::Ui, enabled: bool, icon: Icon, text: &str) -> Response {
    any(ui, Some(icon), text, End::Nothing, false, enabled)
}

/// One that takes something away, or shuts it: red.
pub fn red(ui: &mut egui::Ui, icon: Icon, text: &str) -> Response {
    any(ui, Some(icon), text, End::Nothing, true, true)
}

/// One that's on or off.
pub fn switch(ui: &mut egui::Ui, icon: Icon, on: bool, text: &str) -> Response {
    any(ui, Some(icon), text, End::Switch(on), false, true)
}

/// A bet to choose, with the chips it's made of before its words.
pub fn bet(ui: &mut egui::Ui, now: bool, chips: u64, text: &str) -> Response {
    let resp = any(ui, Some(|_, _, _| {}), text, End::Tick(now), false, true);
    made_of(ui.painter(), resp.rect, chips);
    resp
}

/// The chips a bet's made of, where a row's picture goes.
fn made_of(p: &egui::Painter, row: Rect, chips: u64) {
    const R: f32 = 9.5;
    let them = super::stack_of(chips);
    let foot = slot(row).center() + vec2(0.0, (them.len() as f32 - 1.0) * R * super::chips::STEP / 2.0);
    super::chips::stack(p, foot, R, &them, super::chips::STEP, "");
}

/// All there are to bet on a slot, in columns: twenty-one of them under each other were higher than the page. What's above `top` isn't mine to bet yet: it has a lock, and what the first of those
/// opens at is said under them. Which was clicked.
pub fn stakes(ui: &mut egui::Ui, all: &[u64], now: u64, top: u64) -> Option<u64> {
    use crate::poker::cards::chips_text;
    use pyr_poker::casino::show::opens_at;
    const DOWN: usize = 7;
    const APART: f32 = 4.0;
    let gap = ui.spacing().item_spacing.y;
    let across = all.len().div_ceil(DOWN) as f32;
    let widest = all.iter().map(|b| width(ui, true, &chips_text(*b), End::Tick(true))).fold(0.0f32, f32::max).ceil();
    let (r, _) = ui.allocate_at_least(vec2(widest * across + APART * (across - 1.0), (ROW + gap) * DOWN as f32 - gap), Sense::hover());
    let wide = (r.width() - APART * (across - 1.0)) / across;
    let mut picked = None;
    for (i, &b) in all.iter().enumerate() {
        let at = r.min + vec2((i / DOWN) as f32 * (wide + APART), (i % DOWN) as f32 * (ROW + gap));
        let open = b <= top;
        let icon: Icon = if open { |_, _, _| {} } else { crate::icons::lock };
        let resp = ui.interact(Rect::from_min_size(at, vec2(wide, ROW)), ui.id().with(("stake", b)), if open { Sense::click() } else { Sense::hover() });
        let resp = drawn(ui, resp, Some(icon), &chips_text(b), End::Tick(b == now), false, open);
        if !open {
            resp.on_hover_text(format!("Opens at {} chips", chips_text(opens_at(b))));
            continue;
        }
        made_of(ui.painter(), resp.rect, b);
        if resp.clicked() {
            picked = Some(b);
        }
    }
    if let Some(&b) = all.iter().find(|b| **b > top) {
        line(ui);
        note(ui, &format!("{} a spin opens at {} chips.", chips_text(b), chips_text(opens_at(b))), r.width());
    }
    picked
}

/// Someone to choose: their face, their name, and whether they're here.
pub fn someone(ui: &mut egui::Ui, uid: &str, name: &str, online: bool, face: Option<egui::TextureId>) -> Response {
    let resp = any(ui, Some(|_, _, _| {}), name, End::Nothing, false, true);
    let p = ui.painter();
    let at = slot(resp.rect).center();
    if online {
        p.circle_filled(at, 12.5, c(0x3a, 0xe0, 0x7a));
    }
    crate::app::avatar(p, at, 11.0, uid, name, false, look::FOOT, face);
    if !online {
        // (Dim, as someone who isn't here is in the list of members; and it says so, to whoever can't see that.)
        p.circle_filled(at, 11.5, look::FOOT.gamma_multiply(0.55));
        let words = p.layout_no_wrap(name.to_string(), theme::font(15.5), Color32::WHITE).size().x;
        let lit = p.ctx().animate_bool_with_time(resp.id.with("hot"), resp.hovered() || resp.has_focus(), 0.09);
        p.text(pos2(resp.rect.left() + 11.0 + SLOT + words + 8.0, resp.rect.center().y + 0.5), Align2::LEFT_CENTER, "offline", theme::font(13.0), mix(look::FAINT, c(96, 56, 14), lit));
    }
    resp
}

/// Where a row's picture goes.
fn slot(row: Rect) -> Rect {
    Rect::from_center_size(pos2(row.left() + 21.0, row.center().y), vec2(18.0, 18.0))
}

/// The room before a row's words, and after them.
fn sides(pictured: bool, end: End) -> (f32, f32) {
    let right = match end {
        End::Nothing => 16.0,
        End::Switch(_) => 74.0,
        End::Tick(_) => 48.0,
    };
    (11.0 + if pictured { SLOT } else { 1.0 }, right)
}

/// How wide a row is by itself.
fn width(ui: &egui::Ui, pictured: bool, text: &str, end: End) -> f32 {
    let (left, right) = sides(pictured, end);
    left + ui.painter().layout_no_wrap(text.to_string(), theme::font(15.5), Color32::PLACEHOLDER).size().x + right
}

fn any(ui: &mut egui::Ui, icon: Option<Icon>, text: &str, end: End, red: bool, enabled: bool) -> Response {
    // (As wide as the menu is, which is as wide as the widest of them.)
    let wide = width(ui, icon.is_some(), text, end);
    let (_, resp) = ui.allocate_at_least(vec2(wide, ROW), if enabled { Sense::click() } else { Sense::hover() });
    drawn(ui, resp, icon, text, end, red, enabled)
}

/// A row where it has its place.
fn drawn(ui: &egui::Ui, resp: Response, icon: Option<Icon>, text: &str, end: End, red: bool, enabled: bool) -> Response {
    let (r, left) = (resp.rect, sides(icon.is_some(), end).0);
    let g = ui.painter().layout_no_wrap(text.to_string(), theme::font(15.5), Color32::PLACEHOLDER);
    let ctx = ui.ctx().clone();
    // (Pointed at, or come to with the Tab key: Enter's for whichever is lit.)
    let hot = ctx.animate_bool_with_time(resp.id.with("hot"), enabled && (resp.hovered() || resp.has_focus()), 0.09);
    let down = if enabled && resp.is_pointer_button_down_on() { 0.16 } else { 0.0 };
    let p = ui.painter();
    if hot > 0.0 {
        let (top, foot) = if red { (c(226, 78, 58), c(150, 30, 26)) } else { (c(255, 224, 146), c(226, 160, 56)) };
        look::fill(p, r, 9.0, 1, |_, y| mix(mix(top, foot, y), Color32::BLACK, down).gamma_multiply(hot));
        look::rim(p, r, 9.0, 1.0, |_, out, _| mix(mix(foot, Color32::BLACK, 0.35), Color32::WHITE, 0.45 - 0.45 * out.y).gamma_multiply(0.8 * hot));
    }
    let (rest, lit) = if red { (c(255, 138, 118), Color32::WHITE) } else { (SAID, INK) };
    let ink = if enabled { mix(rest, lit, hot) } else { QUIET.gamma_multiply(0.55) };
    if let Some(icon) = icon {
        icon(p, slot(r), if red || !enabled { ink } else { mix(col::GOLD, INK, hot) });
    }
    p.galley(pos2(r.left() + left, r.center().y - g.size().y / 2.0), g, ink);
    match end {
        End::Nothing => {}
        End::Switch(on) => {
            let k = ctx.animate_bool_with_time(resp.id.with("on"), on, 0.14);
            knob(p, Rect::from_center_size(pos2(r.right() - 31.0, r.center().y), vec2(38.0, 21.0)), k, hot);
        }
        End::Tick(false) => {}
        End::Tick(true) => crate::icons::tick(p, Rect::from_center_size(pos2(r.right() - 22.0, r.center().y), vec2(17.0, 17.0)), mix(col::GOLD2, INK, hot)),
    }
    let words = text.to_string();
    resp.widget_info(move || match end {
        End::Nothing => egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, &words),
        End::Switch(on) => egui::WidgetInfo::selected(egui::WidgetType::Checkbox, enabled, on, &words),
        End::Tick(now) => egui::WidgetInfo::selected(egui::WidgetType::RadioButton, enabled, now, &words),
    });
    if enabled { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp }
}

/// A small switch, on by so much; dark where the row it's on is lit (gold on gold isn't seen).
fn knob(p: &egui::Painter, s: Rect, k: f32, hot: f32) {
    let round = s.height() / 2.0;
    look::fill(p, s, round, 1, |_, y| {
        let track = mix(mix(c(10, 6, 7), c(40, 28, 25), y), mix(c(255, 206, 104), c(200, 124, 30), y), k);
        mix(track, mix(c(46, 22, 8), c(70, 36, 12), y), hot)
    });
    look::rim(p, s, round, 1.0, |_, out, _| mix(mix(col::GOLD_DARK, col::GOLD2, 0.25 + 0.5 * k * (-out.y).max(0.0)), c(46, 22, 8), hot));
    let far = round - 1.0;
    let knob = Rect::from_center_size(pos2(egui::lerp(s.left() + far + 1.0..=s.right() - far - 1.0, k), s.center().y), Vec2::splat(2.0 * far - 3.0));
    p.circle_filled(knob.center() + vec2(0.0, 1.0), far - 1.0, Color32::from_black_alpha(120));
    look::fill(p, knob, far - 1.5, 4, |x, y| mix(mix(mix(c(170, 150, 138), Color32::WHITE, k), mix(c(110, 92, 84), c(232, 206, 158), k), y), Color32::WHITE, 0.5 * look::sheen(knob, x, y)));
}

/// What the rows under it are for: gold, thinning out after it.
pub fn title(ui: &mut egui::Ui, text: &str) {
    let g = ui.painter().layout_no_wrap(text.to_uppercase(), theme::display_font("bebas", 18.0), col::GOLD2);
    let (r, _) = ui.allocate_at_least(vec2(g.size().x + 40.0, 28.0), Sense::hover());
    let x = r.left() + 11.0;
    super::hgrad(ui.painter(), Rect::from_min_max(pos2(x + g.size().x + 11.0, r.center().y), pos2((r.right() - 6.0).max(x + g.size().x + 11.0), r.center().y + 1.0)), col::GOLD.gamma_multiply(0.5), Color32::TRANSPARENT);
    ui.painter().galley(pos2(x, r.center().y + 1.0 - g.size().y / 2.0), g, col::GOLD2);
}

/// A line in small print, `wide` at the most.
pub fn note(ui: &mut egui::Ui, text: &str, wide: f32) {
    let g = ui.painter().layout(text.to_string(), theme::font(13.5), QUIET, wide - 22.0);
    let (r, _) = ui.allocate_at_least(vec2(wide, g.size().y + 10.0), Sense::hover());
    ui.painter().galley(pos2(r.left() + 11.0, r.top() + 4.0), g, QUIET);
}

/// Between rows of different kinds.
pub fn line(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_at_least(vec2(40.0, 9.0), Sense::hover());
    let (y, mid) = (r.center().y, r.center().x);
    let gold = col::GOLD.gamma_multiply(0.42);
    super::hgrad(ui.painter(), Rect::from_min_max(pos2(r.left() + 8.0, y - 0.5), pos2(mid, y + 0.5)), Color32::TRANSPARENT, gold);
    super::hgrad(ui.painter(), Rect::from_min_max(pos2(mid, y - 0.5), pos2(r.right() - 8.0, y + 0.5)), gold, Color32::TRANSPARENT);
}

// ---- Pictures the rows of the casino alone have ----

/// A card, face down.
pub fn card_down(p: &egui::Painter, r: Rect, ink: Color32) {
    let card = Rect::from_center_size(r.center(), vec2(r.width() * 0.66, r.height() * 0.94));
    p.rect_stroke(card, CornerRadius::same(3), Stroke::new(1.5f32, ink), StrokeKind::Inside);
    let (x, y) = (card.width() * 0.22, card.height() * 0.24);
    let c = card.center();
    p.add(Shape::convex_polygon(vec![pos2(c.x, c.y - y), pos2(c.x + x, c.y), pos2(c.x, c.y + y), pos2(c.x - x, c.y)], ink, Stroke::NONE));
}

/// What's been written down, a line to each.
pub fn written(p: &egui::Painter, r: Rect, ink: Color32) {
    let line = Stroke::new(1.75f32, ink);
    for (k, long) in [1.0, 0.72, 0.9].into_iter().enumerate() {
        let y = r.center().y + (k as f32 - 1.0) * r.height() * 0.32;
        p.circle_filled(pos2(r.left() + 1.5, y), 1.5, ink);
        p.line_segment([pos2(r.left() + 6.0, y), pos2(r.left() + 6.0 + (r.width() - 6.0) * long, y)], line);
    }
}

/// Twice the big blind.
pub fn twice(p: &egui::Painter, r: Rect, ink: Color32) {
    p.text(r.center(), Align2::CENTER_CENTER, "2×", theme::bold_font(15.0), ink);
}

/// Letters, small and big.
pub fn letters(p: &egui::Painter, r: Rect, ink: Color32) {
    let foot = r.center().y + 6.5;
    p.text(pos2(r.center().x - 1.5, foot), Align2::RIGHT_BOTTOM, "A", theme::bold_font(11.0), ink);
    p.text(pos2(r.center().x - 1.0, foot + 1.5), Align2::LEFT_BOTTOM, "A", theme::bold_font(17.0), ink);
}

/// Four tables.
pub fn four(p: &egui::Painter, r: Rect, ink: Color32) {
    super::split::panes(p, r.shrink2(vec2(0.0, 2.0)), 4, false, ink);
}

/// For ever.
pub fn for_ever(p: &egui::Painter, r: Rect, ink: Color32) {
    p.text(r.center(), Align2::CENTER_CENTER, "∞", theme::bold_font(20.0), ink);
}

/// Round and round.
pub fn again(p: &egui::Painter, r: Rect, ink: Color32) {
    crate::icons::refresh(p, r.shrink(1.0), ink, 0.0);
}

/// On camera.
pub fn on_camera(p: &egui::Painter, r: Rect, ink: Color32) {
    crate::icons::camera(p, r, ink, false);
}

/// A few of them held open, to look at (gallery.rs).
pub fn gallery(ui: &mut egui::Ui) {
    let held = |ui: &egui::Ui, id: &str, x: f32, rows: &mut dyn FnMut(&mut egui::Ui)| {
        let at = egui::PopupAnchor::Position(ui.max_rect().min + vec2(x, 40.0));
        show(Popup::new(egui::Id::new(id), ui.ctx().clone(), at, ui.layer_id()).open(true).align(egui::RectAlign::BOTTOM_START), |ui| rows(ui));
    };
    held(ui, "table", 30.0, &mut |ui| {
        switch(ui, again, true, "Auto top-up");
        switch(ui, twice, false, "Straddle");
        switch(ui, card_down, true, "Auto-muck");
        switch(ui, crate::icons::crown, false, "Show my title");
        line(ui);
        row(ui, crate::icons::gift, "Drop a prize box");
        row(ui, on_camera, "Streamer mode…");
        row(ui, four, "Split…");
        row(ui, letters, "Size…");
        row(ui, crate::icons::keyboard, "Keys…");
        line(ui);
        red(ui, crate::icons::leave, "Leave seat");
        red(ui, crate::icons::trash, "Close this table…");
    });
    held(ui, "auto", 330.0, &mut |ui| {
        title(ui, "Spin by itself");
        for n in ["10", "25", "50", "100", "500"] {
            row(ui, again, &format!("{n} spins"));
        }
        row(ui, for_ever, "Until I stop it");
        line(ui);
        switch(ui, crate::icons::trophy, true, "A big win stops it");
    });
    held(ui, "bets", 620.0, &mut |ui| {
        title(ui, "Your bet");
        stakes(ui, &pyr_poker::casino::show::BETS, 10_000_000, 20_000_000);
    });
    held(ui, "who", 1_240.0, &mut |ui| {
        ui.set_width(300.0);
        title(ui, "Invite to this table");
        for (n, who) in ["Olive", "Birch", "Ash", "Juniper", "Rowan"].iter().enumerate() {
            someone(ui, who, who, n < 3, None);
        }
        note(ui, "Nobody here goes by that.", 300.0);
        line(ui);
        switch(ui, written, true, "Hand log");
        row_if(ui, false, crate::icons::play, "Last hand");
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What's drawn of a menu of every kind of row, once it's settled, with the pointer at `at`.
    fn drawn(at: Option<egui::Pos2>) -> (Vec<egui::epaint::ClippedShape>, Rect, Vec<(String, Rect)>) {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let (mut shapes, mut menu, mut rows) = (Vec::new(), Rect::NOTHING, Vec::new());
        for n in 0..40 {
            let mut input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(700.0, 700.0))), time: Some(n as f64 * 0.05), ..Default::default() };
            if let Some(at) = at {
                input.events.push(egui::Event::PointerMoved(at));
            }
            rows.clear();
            let out = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let r = Rect::from_min_size(pos2(300.0, 20.0), vec2(38.0, 38.0));
                    let button = ui.interact(r, ui.id().with("button"), Sense::click());
                    let popup = Popup::menu(&button).open(true).align(egui::RectAlign::BOTTOM_START);
                    show(popup, |ui| {
                        title(ui, "Game volume");
                        rows.push(("Drop a prize box".to_string(), row(ui, crate::icons::gift, "Drop a prize box").rect));
                        rows.push(("Last hand".to_string(), row_if(ui, false, crate::icons::play, "Last hand").rect));
                        rows.push(("Auto-muck".to_string(), switch(ui, card_down, true, "Auto-muck").rect));
                        line(ui);
                        rows.push(("250 chips".to_string(), bet(ui, true, 250, "250 chips").rect));
                        rows.push(("Olive".to_string(), someone(ui, "o", "Olive", false, None).rect));
                        rows.push(("Close this table…".to_string(), red(ui, crate::icons::trash, "Close this table…").rect));
                        note(ui, "Every game here, poker too. Pyr's other sounds follow Settings → Sounds.", 230.0);
                        menu = ui.min_rect();
                    });
                });
            });
            shapes = out.shapes;
        }
        (shapes, menu, rows)
    }

    /// (Dec 30) Twenty-one bets: the menu of them fits the smallest window there is, over the bar; every one's read whole and has a place of its own; the ones that aren't open can't be had, and what the
    /// first of those takes is said.
    #[test]
    fn the_stakes_fit_a_small_window() {
        use pyr_poker::casino::show::BETS;
        const M: u64 = 1_000_000;
        for top in [10 * M, 20 * M, 100 * M] {
            let ctx = egui::Context::default();
            theme::install(&ctx);
            let mut had = Vec::new();
            let (mut size, mut shapes, mut at) = (Rect::NOTHING, Vec::new(), Vec::new());
            let mut n = 0;
            // (First it settles; then each of them is clicked, where its words are.)
            for aim in std::iter::once(None).chain(BETS.map(Some)) {
                let place = aim.map(|b: u64| *at.iter().find(|(w, _): &&(String, egui::Pos2)| *w == crate::poker::cards::chips_text(b)).map(|(_, p)| p).unwrap_or_else(|| panic!("{b} isn't there: {at:?}")));
                for step in 0..if aim.is_some() { 3 } else { 30 } {
                    n += 1;
                    let mut input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(960.0, 600.0))), time: Some(n as f64 * 0.05), ..Default::default() };
                    if let Some(p) = place {
                        input.events.push(egui::Event::PointerMoved(p));
                        if step > 0 {
                            input.events.push(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: step == 1, modifiers: Default::default() });
                        }
                    }
                    let out = ctx.run(input, |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            // (The bet's box, in the bar at the foot of a page.)
                            let r = Rect::from_min_size(pos2(380.0, 545.0), vec2(120.0, 40.0));
                            let button = ui.interact(r, ui.id().with("button"), Sense::click());
                            show(Popup::menu(&button).open(true).align(egui::RectAlign::TOP_START), |ui| {
                                title(ui, "Your bet");
                                had.extend(stakes(ui, &BETS, 500, top));
                                size = ui.min_rect().expand(EDGE);
                            });
                        });
                    });
                    shapes = out.shapes;
                }
                if aim.is_none() {
                    fn read(s: &Shape, out: &mut Vec<(String, egui::Pos2)>) {
                        match s {
                            Shape::Vec(all) => all.iter().for_each(|s| read(s, out)),
                            Shape::Text(t) => out.push((t.galley.text().to_string(), t.pos + t.galley.size() / 2.0)),
                            _ => {}
                        }
                    }
                    shapes.iter().for_each(|s| read(&s.shape, &mut at));
                    assert!(size.top() >= 0.0 && size.height() < 380.0 && size.left() >= 0.0 && size.right() <= 960.0 && size.width() < 640.0, "{size:?}");
                    let foot = at.iter().any(|(w, _)| w.contains(" a spin opens at "));
                    assert_eq!(foot, top < 100 * M, "{at:?}");
                }
            }
            assert_eq!(had, BETS.into_iter().filter(|b| *b <= top).collect::<Vec<_>>(), "each of them once, and none that's locked");
        }
    }

    /// The colour each of a menu's words is in.
    fn said(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, Color32)> {
        fn read(s: &Shape, out: &mut Vec<(String, Color32)>) {
            match s {
                Shape::Vec(all) => all.iter().for_each(|s| read(s, out)),
                Shape::Text(t) => {
                    let own = t.galley.job.sections.first().map_or(Color32::PLACEHOLDER, |s| s.format.color);
                    out.push((t.galley.text().to_string(), t.override_text_color.unwrap_or(if own == Color32::PLACEHOLDER { t.fallback_color } else { own })));
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        shapes.iter().for_each(|s| read(&s.shape, &mut out));
        out
    }

    /// Each row's as wide as the menu, its words in it and clear of what's at its end; and nothing's any wider than the widest of them.
    #[test]
    fn rows_are_as_wide_as_the_menu() {
        let (_, menu, rows) = drawn(None);
        assert!(menu.width() >= LEAST && menu.width() < 300.0, "{menu:?}");
        for (name, r) in &rows {
            assert!((r.left() - menu.left()).abs() < 0.6 && (r.right() - menu.right()).abs() < 0.6, "{name}: {r:?} in {menu:?}");
            assert!((r.height() - ROW).abs() < 0.1, "{name}: {r:?}");
        }
        for w in rows.windows(2) {
            assert!(w[1].1.top() >= w[0].1.bottom(), "{} is over {}", w[1].0, w[0].0);
        }
    }

    /// Every kind of row can be read as it stands, and with the pointer on it (4.5 to 1, as small text should be; what can't be done just now is quieter).
    #[test]
    fn rows_can_be_read() {
        let (shapes, _, rows) = drawn(None);
        let words = said(&shapes);
        let behind = mix(look::TOP, col::GOLD, 0.1);
        for (name, _) in rows.iter().filter(|r| r.0 != "Last hand") {
            let ink = words.iter().find(|w| w.0 == *name).unwrap_or_else(|| panic!("{name} isn't drawn: {words:?}")).1;
            let r = look::apart(ink, behind);
            assert!(r >= 4.5, "{name}: {r:.1} to 1");
        }
        for (name, r) in rows.iter().filter(|r| r.0 != "Last hand") {
            let (shapes, ..) = drawn(Some(r.center()));
            let ink = said(&shapes).iter().find(|w| w.0 == *name).unwrap().1;
            // (The darkest and the lightest of what's behind it by then.)
            let lit = if name.starts_with("Close") { [c(226, 78, 58), c(150, 30, 26)] } else { [c(255, 224, 146), c(226, 160, 56)] };
            for behind in lit {
                let r = look::apart(ink, behind);
                assert!(r >= if name.starts_with("Close") { 3.6 } else { 4.5 }, "{name}, pointed at: {r:.1} to 1 ({ink:?} on {behind:?})");
            }
        }
    }

    /// Nothing in the casino drops down in Pyr's own style any more.
    #[test]
    fn every_menu_is_the_casinos() {
        for (file, code) in [
            ("auto.rs", include_str!("auto.rs")),
            ("bactable.rs", include_str!("bactable.rs")),
            ("bjtable.rs", include_str!("bjtable.rs")),
            ("chat.rs", include_str!("chat.rs")),
            ("crapstable.rs", include_str!("crapstable.rs")),
            ("domtable.rs", include_str!("domtable.rs")),
            ("dragon.rs", include_str!("dragon.rs")),
            ("emotes.rs", include_str!("emotes.rs")),
            ("invite.rs", include_str!("invite.rs")),
            ("mod.rs", include_str!("mod.rs")),
            ("reels.rs", include_str!("reels.rs")),
            ("rltable.rs", include_str!("rltable.rs")),
            ("row.rs", include_str!("row.rs")),
            ("table.rs", include_str!("../poker/table.rs")),
        ] {
            for of_pyrs in ["crate::menu::", ".context_menu(", "Popup::menu("] {
                assert!(!code.contains(of_pyrs), "{file} has {of_pyrs}");
            }
        }
    }
}
