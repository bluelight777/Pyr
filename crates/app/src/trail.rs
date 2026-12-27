//! What leads to a message nobody's read (0.18.0). Blue, Dec 26, the taskbar's mark on and Pyr full on his screen: "what does this even mean? when I have Pyr fully open I don't know where to
//! go, this indicator doesn't indicate much". It was in the chat of the voice channel he was in, and all that said so were three dots a few points across. So it's the taskbar's very mark
//! the whole way now: on the server, on the channel, and on the button that opens its chat, with how many are new; a click on any of them goes there; and they light up for a moment as
//! Pyr's brought to the front, and as something comes.

use eframe::egui::{self, Color32, CornerRadius, Id, Painter, Pos2, Rect, Sense, Stroke, pos2, vec2};
use pyr_engine::state::ServerView;
use pyr_proto::control::{Channel, ChannelId};

use crate::theme;

/// The color of the mark, about its middle: whatever skin's on, for it's the taskbar's.
pub const EMBERS: Color32 = Color32::from_rgb(0xff, 0x86, 0x2c);

/// How long the marks are lit up for.
const LIT: f32 = 2.0;

/// How many, as it's written beside a mark.
pub fn many(n: u32) -> String {
    if n > 99 { "99+".into() } else { n.to_string() }
}

/// And in words. (0: this Pyr can't say how many.)
pub fn words(n: u32) -> String {
    match n {
        0 => "New messages".into(),
        1 => "1 new message".into(),
        n => format!("{} new messages", many(n)),
    }
}

/// A server's channels with something new in them, in the order they're listed, and how many are new in each. (Those that mention me have their red number, and are here as well.)
pub fn news(s: &ServerView) -> Vec<(&Channel, u32)> {
    s.channels.iter().filter_map(|c| s.new_in(c.id).map(|n| (c, n))).collect()
}

/// They light up, from now.
pub fn light(ctx: &egui::Context) {
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(Id::new("news-lit"), now));
    ctx.request_repaint();
}

/// How far into that they are.
fn lit(ctx: &egui::Context) -> Option<f32> {
    let since: f64 = ctx.data(|d| d.get_temp(Id::new("news-lit")))?;
    let t = (ctx.input(|i| i.time) - since) as f32;
    (0.0..LIT).contains(&t).then_some(t)
}

/// The mark, `d` points across, its middle at `at`: the picture that's on the taskbar's button, made for as many of the screen's own points as it has here.
pub fn mark(p: &Painter, at: Pos2, d: f32) {
    let ctx = p.ctx();
    let zoom = ctx.pixels_per_point();
    let n = (d * zoom).round().clamp(6.0, 256.0) as usize;
    let id = Id::new(("news-mark", n));
    let had: Option<egui::TextureHandle> = ctx.data(|d| d.get_temp(id));
    let tex = had.unwrap_or_else(|| {
        let rgba: Vec<u8> = crate::unread::news_pixels(n, n).chunks(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
        let t = ctx.load_texture("news-mark", egui::ColorImage::from_rgba_unmultiplied([n, n], &rgba), egui::TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(id, t.clone()));
        t
    });
    let side = n as f32 / zoom;
    let min = ((at.to_vec2() - vec2(side, side) / 2.0) * zoom).round() / zoom;
    let r = Rect::from_min_size(min.to_pos2(), vec2(side, side));
    // (Lit up: two rings go out from it, one after the other.)
    if let Some(t) = lit(ctx) {
        for k in 0..2 {
            let t = (t - 0.62 * k as f32) / 1.3;
            if (0.0..1.0).contains(&t) {
                let out = 1.0 - (1.0 - t).powi(2);
                p.circle_stroke(r.center(), side / 2.0 + out * side * 0.7, Stroke::new(0.6 + 2.0 * (1.0 - t), EMBERS.gamma_multiply(0.85 * (1.0 - t))));
            }
        }
        ctx.request_repaint();
    }
    p.image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
}

/// How many are new in a channel, at the end of its row: the mark and the number, in a capsule `h` high that ends at `right`. (0: the mark's all there is.) Where it is.
pub fn pill(p: &Painter, right: Pos2, h: f32, n: u32, hot: bool) -> Rect {
    let says = (n > 0).then(|| p.layout_no_wrap(many(n), theme::bold_font((h * 0.62).round()), theme::TEXT()));
    let w = says.as_ref().map_or(h, |g| h + 5.0 + g.size().x + 8.0);
    let r = Rect::from_min_max(pos2(right.x - w, right.y - h / 2.0), pos2(right.x, right.y + h / 2.0));
    if let Some(g) = says {
        p.rect_filled(r, CornerRadius::same((h / 2.0).round() as u8), EMBERS.gamma_multiply(if hot { 0.46 } else { 0.28 }));
        p.galley(pos2(r.left() + h + 5.0, r.center().y - g.size().y / 2.0), g, theme::TEXT());
    }
    mark(p, pos2(r.left() + h / 2.0, r.center().y), h);
    r
}

/// The button that opens a chat with something new in it. (`wide`: there's room to say it in words.)
pub fn button(ui: &mut egui::Ui, h: f32, n: u32, wide: bool, tip: &str) -> egui::Response {
    let says = if wide { words(n) } else if n > 0 { many(n) } else { String::new() };
    let g = ui.painter().layout_no_wrap(says.clone(), theme::bold_font(13.5), theme::TEXT());
    let d = h - 10.0;
    let w = if says.is_empty() { h } else { 5.0 + d + 7.0 + g.size().x + 13.0 };
    let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    let p = ui.painter();
    let round = CornerRadius::same((h / 2.0) as u8);
    p.rect_filled(r, round, EMBERS.gamma_multiply(if resp.is_pointer_button_down_on() { 0.22 } else if resp.hovered() { 0.42 } else { 0.28 }));
    p.rect_stroke(r, round, Stroke::new(1.0f32, EMBERS.gamma_multiply(if resp.hovered() { 1.0 } else { 0.7 })), egui::StrokeKind::Inside);
    mark(p, pos2(r.left() + h / 2.0, r.center().y), d);
    p.galley(pos2(r.left() + 5.0 + d + 7.0, r.center().y - g.size().y / 2.0), g, theme::TEXT());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, words(n)));
    crate::tips::on(resp.on_hover_cursor(egui::CursorIcon::PointingHand), tip)
}

/// Whether the marks are to light up: Pyr's brought to the front with something waiting, or something's come where there was nothing.
#[derive(Default)]
pub struct Watch {
    had: Vec<String>,
    front: bool,
}

impl Watch {
    pub fn step(&mut self, places: &[String], front: bool) -> bool {
        let was = std::mem::replace(&mut self.front, front);
        let comes = front && !was && !places.is_empty();
        if self.had == places {
            return comes;
        }
        let more = places.iter().any(|p| !self.had.contains(p));
        self.had = places.to_vec();
        comes || more
    }
}

/// Rows with something new in them that the list is scrolled past.
#[derive(Default)]
pub struct Rows {
    /// This frame's, with where they are.
    rows: Vec<(ChannelId, String, Rect)>,
    /// To be brought into sight.
    to: Option<ChannelId>,
}

impl Rows {
    pub fn begins(&mut self) {
        self.rows.clear();
    }

    /// One's drawn at `r`: whether it's what the list is to go to.
    pub fn row(&mut self, c: &Channel, r: Rect) -> bool {
        self.rows.push((c.id, crate::unread::plain(&c.name).to_string(), r));
        self.to.take_if(|to| *to == c.id).is_some()
    }

    /// The nearest of them that's out of sight over the list's top, and under its foot.
    fn hidden(&self, view: Rect) -> [Option<&(ChannelId, String, Rect)>; 2] {
        let over = self.rows.iter().filter(|r| r.2.center().y < view.top() + 4.0).max_by(|a, b| a.2.top().total_cmp(&b.2.top()));
        let under = self.rows.iter().filter(|r| r.2.center().y > view.bottom() - 4.0).min_by(|a, b| a.2.top().total_cmp(&b.2.top()));
        [over, under]
    }

    /// Says so at that end of the list; clicked, it's gone to.
    pub fn says(&mut self, ui: &egui::Ui, view: Rect) {
        let mut to = None;
        for (i, row) in self.hidden(view).into_iter().enumerate() {
            let Some((id, name, _)) = row else { continue };
            let h = 26.0;
            let room = (view.width() - 24.0 - h - 36.0).max(30.0);
            let font = theme::bold_font(12.5);
            let w = crate::emoji::text_width(ui.painter(), &format!("New in {name}"), font.clone()).min(room) + h + 5.0 + 30.0;
            let y = if i == 0 { view.top() + 6.0 + h / 2.0 } else { view.bottom() - 6.0 - h / 2.0 };
            let r = Rect::from_center_size(pos2(view.center().x, y), vec2(w, h));
            let resp = ui.interact(r, ui.id().with(("news out of sight", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let p = ui.painter();
            let round = CornerRadius::same(13);
            p.add(egui::Shadow { offset: [0, 3], blur: 12, spread: 0, color: Color32::from_black_alpha(120) }.as_shape(r, round));
            p.rect_filled(r, round, theme::mix(theme::ELEV2(), EMBERS, if resp.hovered() { 0.34 } else { 0.2 }));
            p.rect_stroke(r, round, Stroke::new(1.0f32, EMBERS.gamma_multiply(0.7)), egui::StrokeKind::Inside);
            mark(p, pos2(r.left() + h / 2.0, y), h - 8.0);
            crate::emoji::paint_text(p, pos2(r.left() + h + 3.0, y), egui::Align2::LEFT_CENTER, &format!("New in {name}"), font, theme::TEXT(), Some(room));
            // (An arrow, the way it is.)
            let (c, up) = (pos2(r.right() - 15.0, y), if i == 0 { -1.0 } else { 1.0 });
            let line = Stroke::new(1.8f32, theme::TEXT());
            p.line_segment([c - vec2(0.0, 4.5 * up), c + vec2(0.0, 4.5 * up)], line);
            p.line_segment([c + vec2(-3.6, 0.9 * up), c + vec2(0.0, 4.5 * up)], line);
            p.line_segment([c + vec2(3.6, 0.9 * up), c + vec2(0.0, 4.5 * up)], line);
            if resp.clicked() {
                to = Some(*id);
            }
        }
        if to.is_some() {
            self.to = to;
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use pyr_proto::control::ChannelKind;

    use super::*;

    #[test]
    fn how_many_in_words() {
        assert_eq!((words(0).as_str(), words(1).as_str(), words(2).as_str(), words(250).as_str()), ("New messages", "1 new message", "2 new messages", "99+ new messages"));
        assert_eq!((many(7).as_str(), many(99).as_str(), many(100).as_str()), ("7", "99", "99+"));
    }

    /// The marks light up as Pyr's brought to the front with something waiting, and as something comes: not on and on, nor for what's been read.
    #[test]
    fn they_light_up_when_theres_something_to_find() {
        let mut w = Watch::default();
        let none: &[String] = &[];
        let (one, two) = (["The Tavern".to_string()], ["The Tavern".to_string(), "#general".to_string()]);
        assert!(!w.step(none, false) && !w.step(none, true), "there's nothing");
        assert!(!w.step(none, false));
        assert!(w.step(&one, false), "something's come");
        assert!(!w.step(&one, false));
        assert!(w.step(&one, true), "and here they are");
        assert!(!w.step(&one, true) && !w.step(&one, true));
        assert!(w.step(&two, true), "and somewhere else too");
        assert!(!w.step(&two, true));
        assert!(!w.step(&one, true), "that's been read");
        assert!(!w.step(none, true) && !w.step(none, false) && !w.step(none, true));
    }

    fn channel(id: i64, name: &str, kind: ChannelKind) -> Channel {
        Channel { id, name: name.into(), kind, ..Default::default() }
    }

    /// Its mark's the taskbar's own, point for point; and what it's in is as wide as it says it is, in the row it's given.
    #[test]
    fn the_mark_is_the_taskbars() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        ctx.set_pixels_per_point(1.5);
        let mut at = Vec::new();
        let _ = ctx.run(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))), ..Default::default() }, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                at.clear();
                for n in [0, 1, 12, 640] {
                    at.push(pill(ui.painter(), pos2(300.0, 100.0), 20.0, n, false));
                }
                assert!(button(ui, 32.0, 3, true, "Show chat").rect.width() > button(ui, 32.0, 3, false, "Show chat").rect.width());
                assert_eq!(button(ui, 32.0, 0, false, "Show chat").rect.size(), vec2(32.0, 32.0));
            });
        });
        assert!(at.iter().all(|r| r.right() == 300.0 && (r.height() - 20.0).abs() < 0.01 && r.center().y == 100.0), "{at:?}");
        assert_eq!(at[0].width(), 20.0, "the mark alone, where it isn't known how many");
        assert!(at[0].width() < at[1].width() && at[1].width() < at[2].width() && at[2].width() < at[3].width() && at[3].width() < 64.0, "{at:?}");
        assert!(ctx.data(|d| d.get_temp::<egui::TextureHandle>(Id::new(("news-mark", 30usize)))).is_some_and(|t| t.size() == [30, 30]), "20 points are 30 of his screen's own");
    }

    /// With the list scrolled past what's new, it's said at the end of it that's nearer, and gone to from there.
    #[test]
    fn whats_out_of_sight_is_said() {
        let view = Rect::from_min_size(pos2(72.0, 100.0), vec2(240.0, 300.0));
        let row = |y: f32| Rect::from_min_size(pos2(80.0, y), vec2(224.0, 32.0));
        let mut r = Rows::default();
        r.begins();
        for (id, y) in [(1, 20.0), (2, 60.0), (3, 200.0), (4, 420.0), (5, 480.0)] {
            assert!(!r.row(&channel(id, &format!("c{id}"), ChannelKind::Text), row(y)));
        }
        assert_eq!(r.hidden(view).map(|h| h.map(|h| h.0)), [Some(2), Some(4)], "the nearest ones");
        r.to = Some(4);
        r.begins();
        assert!(!r.row(&channel(3, "c3", ChannelKind::Text), row(200.0)));
        assert!(r.row(&channel(4, "c4", ChannelKind::Text), row(420.0)), "that's the one");
        assert!(!r.row(&channel(4, "c4", ChannelKind::Text), row(300.0)), "once");
        r.begins();
        r.row(&channel(3, "c3", ChannelKind::Text), row(200.0));
        assert_eq!(r.hidden(view).map(|h| h.is_some()), [false, false], "it's right there");
    }
}
