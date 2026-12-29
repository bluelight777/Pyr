//! What leads to a message nobody's read (0.17.2). Blue, Dec 26, the taskbar's mark on and Pyr full on his screen: "what does this even mean? when I have Pyr fully open I don't know where to
//! go, this indicator doesn't indicate much". It was in the chat of the voice channel he was in, and all that said so were three dots a few points across. So it's a speech bubble of the
//! taskbar's color the whole way now: on the server, on the channel, and on the button that opens its chat, with how many are new; a click on any of them goes there; and they light up for a moment as
//! Pyr's brought to the front, and as something comes.
//!
//! And it's the one sign there is for something waiting to be read (0.17.3). What's to me had one of its own, a plain red pill or disc with a number; Blue: "why do we have two different
//! symbols?", and "I like the orange one better as far as it's design, if you could make that one orange or red". So it's the same one, red ([`For`]). A number's painted here, and nowhere
//! else (`no_second_sign` reads the source); on the taskbar, where there's no room for one beside the bubble, it's in it (`unread::bubble_pixels`).

use eframe::egui::{self, Color32, CornerRadius, Id, Painter, Pos2, Rect, Sense, Stroke, pos2, vec2};
use pyr_engine::state::ServerView;
use pyr_proto::control::{Channel, ChannelId};

use crate::theme;
pub use crate::unread::For;

impl For {
    /// The color of its sign, about the middle: whatever skin's on, for it's the taskbar's.
    pub const fn color(self) -> Color32 {
        match self {
            For::All => Color32::from_rgb(0xff, 0x86, 0x2c),
            For::Me => Color32::from_rgb(0xf2, 0x3f, 0x43),
        }
    }
}

/// How high the sign is at the end of a row, and on the corner of a picture.
pub const HIGH: f32 = 20.0;
const CORNER: f32 = 18.0;

/// How long the marks are lit up for.
const LIT: f32 = 2.0;

/// How many, as it's written beside a mark.
fn many(n: u32) -> String {
    if n > 99 { "99+".into() } else { n.to_string() }
}

/// And in words. (0: this Pyr can't say how many.)
pub fn words(whose: For, n: u32) -> String {
    match (whose, n) {
        (For::All, 0) => "New messages".into(),
        (For::All, 1) => "1 new message".into(),
        (For::All, n) => format!("{} new messages", many(n)),
        (For::Me, 1) => "1 mention".into(),
        (For::Me, n) => format!("{} mentions", many(n)),
    }
}

/// What's new in a conversation: whose it is, and how many. (Of one that mentions me, how often it does.)
pub fn of(s: &ServerView, c: ChannelId) -> Option<(For, u32)> {
    match s.mentions.get(&c) {
        Some(n) if *n > 0 => Some((For::Me, *n)),
        _ => s.new_in(c).map(|n| (For::All, n)),
    }
}

/// A server's channels with something new in them, in the order they're listed.
pub fn news(s: &ServerView) -> Vec<(&Channel, For, u32)> {
    s.channels.iter().filter_map(|c| of(s, c.id).map(|(whose, n)| (c, whose, n))).collect()
}

/// And all of a server's together: what's to me, if anything is. (Direct messages and groups count on the home button, and not here.)
pub fn whole(s: &ServerView) -> Option<(For, u32)> {
    let all = news(s);
    let mine: u32 = all.iter().filter(|x| x.1 == For::Me).map(|x| x.2).sum();
    if mine > 0 { Some((For::Me, mine)) } else { (!all.is_empty()).then(|| (For::All, crate::unread::together(all.iter().map(|x| x.2)))) }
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

/// The mark, `d` points across, its middle at `at`: made for as many of the screen's own points as it has here.
pub fn mark(p: &Painter, at: Pos2, d: f32, whose: For) {
    let ctx = p.ctx();
    let zoom = ctx.pixels_per_point();
    let n = (d * zoom).round().clamp(6.0, 256.0) as usize;
    let id = Id::new(("news-mark", n, whose));
    let had: Option<egui::TextureHandle> = ctx.data(|d| d.get_temp(id));
    let tex = had.unwrap_or_else(|| {
        let rgba: Vec<u8> = crate::unread::mark_pixels(n, whose).chunks(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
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
                p.circle_stroke(r.center(), side / 2.0 + out * side * 0.7, Stroke::new(0.6 + 2.0 * (1.0 - t), whose.color().gamma_multiply(0.85 * (1.0 - t))));
            }
        }
        ctx.request_repaint();
    }
    p.image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
}

/// The number beside a mark `h` high. (0: it isn't known, and there's only the mark.)
fn number(p: &Painter, h: f32, n: u32) -> Option<std::sync::Arc<egui::Galley>> {
    (n > 0).then(|| p.layout_no_wrap(many(n), theme::bold_font((h * 0.62).round()), theme::TEXT()))
}

/// How wide the sign is with that number.
fn width(h: f32, number: &Option<std::sync::Arc<egui::Galley>>) -> f32 {
    number.as_ref().map_or(h, |g| h * 1.25 + g.size().x + h * 0.4)
}

/// The sign itself, ending at `right`: the mark, and the number, in a capsule `h` high. `behind`: it's over a picture, in a ring of what that's on.
fn sign(p: &Painter, right: Pos2, h: f32, whose: For, n: u32, hot: bool, behind: Option<Color32>) -> Rect {
    let says = number(p, h, n);
    let r = Rect::from_min_max(pos2(right.x - width(h, &says), right.y - h / 2.0), pos2(right.x, right.y + h / 2.0));
    let round = |r: Rect| CornerRadius::same((r.height() / 2.0).round() as u8);
    if let Some(c) = behind {
        p.rect_filled(r.expand(2.0), round(r.expand(2.0)), c);
    }
    if let Some(g) = says {
        let c = whose.color();
        p.rect_filled(r, round(r), behind.map_or_else(|| c.gamma_multiply(if hot { 0.46 } else { 0.28 }), |b| theme::mix(b, c, if hot { 0.5 } else { 0.36 })));
        p.galley(pos2(r.left() + h * 1.25, r.center().y - g.size().y / 2.0), g, theme::TEXT());
    }
    mark(p, pos2(r.left() + h / 2.0, r.center().y), h, whose);
    r
}

/// How many are waiting, at the end of a row: ending at `right`. Where it is.
pub fn pill(p: &Painter, right: Pos2, whose: For, n: u32, hot: bool) -> Rect {
    sign(p, right, HIGH, whose, n, hot, None)
}

/// And in a row of things put beside each other.
pub fn beside(ui: &mut egui::Ui, whose: For, n: u32) -> egui::Response {
    let w = width(HIGH, &number(ui.painter(), HIGH, n));
    let (r, resp) = ui.allocate_exact_size(vec2(w, HIGH), Sense::hover());
    pill(ui.painter(), r.right_center(), whose, n, false);
    resp
}

/// On the corner of a picture, a server's or somebody's, at the bottom right: the same, in a ring of what the picture's on. Where it is.
pub fn corner(p: &Painter, picture: Rect, whose: For, n: u32, behind: Color32) -> Rect {
    sign(p, picture.right_bottom() + vec2(4.0, -6.0), CORNER, whose, n, false, Some(behind))
}

/// Something new somewhere else: a little mark on a picture, its middle at `at`, in a ring of what the picture's on.
pub fn dot(p: &Painter, at: Pos2, whose: For, behind: Color32) {
    p.circle_filled(at, 8.5, behind);
    mark(p, at, 14.0, whose);
}

/// What's in a button with something new behind it, `h` high: how big its mark is, the words or the number beside that, and how wide it is with them.
fn button_has(p: &Painter, h: f32, whose: For, n: u32, wide: bool) -> (f32, String, std::sync::Arc<egui::Galley>, f32) {
    let says = if wide { words(whose, n) } else if n > 0 { many(n) } else { String::new() };
    let g = p.layout_no_wrap(says.clone(), theme::bold_font(if h < 30.0 { 12.0 } else { 13.5 }), theme::TEXT());
    let d = h - 10.0 * h / 32.0;
    let w = if says.is_empty() { h } else { (h - d) / 2.0 + d + 6.5 + g.size().x + h * 0.4 };
    (d, says, g, w)
}

/// How wide [`button`] is.
pub fn button_width(p: &Painter, h: f32, whose: For, n: u32, wide: bool) -> f32 {
    button_has(p, h, whose, n, wide).3
}

/// The button that opens something with something new in it: the sign, big enough to press. (`wide`: there's room to say it in words.)
pub fn button(ui: &mut egui::Ui, h: f32, whose: For, n: u32, wide: bool, tip: &str) -> egui::Response {
    let (d, _, g, w) = button_has(ui.painter(), h, whose, n, wide);
    let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    let (p, c) = (ui.painter(), whose.color());
    let round = CornerRadius::same((h / 2.0) as u8);
    p.rect_filled(r, round, c.gamma_multiply(if resp.is_pointer_button_down_on() { 0.22 } else if resp.hovered() { 0.42 } else { 0.28 }));
    p.rect_stroke(r, round, Stroke::new(1.0f32, c.gamma_multiply(if resp.hovered() { 1.0 } else { 0.7 })), egui::StrokeKind::Inside);
    mark(p, pos2(r.left() + h / 2.0, r.center().y), d, whose);
    p.galley(pos2(r.left() + (h + d) / 2.0 + 6.5, r.center().y - g.size().y / 2.0), g, theme::TEXT());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{tip}: {}", words(whose, n))));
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
    /// This frame's, with whose what's new in each is, and where they are.
    rows: Vec<(ChannelId, String, For, Rect)>,
    /// To be brought into sight.
    to: Option<ChannelId>,
}

impl Rows {
    pub fn begins(&mut self) {
        self.rows.clear();
    }

    /// One's drawn at `r`: whether it's what the list is to go to.
    pub fn row(&mut self, c: &Channel, whose: For, r: Rect) -> bool {
        self.rows.push((c.id, crate::unread::plain(&c.name).to_string(), whose, r));
        self.to.take_if(|to| *to == c.id).is_some()
    }

    /// The nearest of them that's out of sight over the list's top, and under its foot: of what's to me, if any of it is.
    fn hidden(&self, view: Rect) -> [Option<&(ChannelId, String, For, Rect)>; 2] {
        let mine = |r: &&(ChannelId, String, For, Rect)| r.2 == For::Me;
        let over = self.rows.iter().filter(|r| r.3.center().y < view.top() + 4.0).max_by(|a, b| mine(a).cmp(&mine(b)).then(a.3.top().total_cmp(&b.3.top())));
        let under = self.rows.iter().filter(|r| r.3.center().y > view.bottom() - 4.0).min_by(|a, b| mine(b).cmp(&mine(a)).then(a.3.top().total_cmp(&b.3.top())));
        [over, under]
    }

    /// Says so at that end of the list; clicked, it's gone to.
    pub fn says(&mut self, ui: &egui::Ui, view: Rect) {
        let mut to = None;
        for (i, row) in self.hidden(view).into_iter().enumerate() {
            let Some((id, name, whose, _)) = row else { continue };
            let color = whose.color();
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
            p.rect_filled(r, round, theme::mix(theme::ELEV2(), color, if resp.hovered() { 0.34 } else { 0.2 }));
            p.rect_stroke(r, round, Stroke::new(1.0f32, color.gamma_multiply(0.7)), egui::StrokeKind::Inside);
            mark(p, pos2(r.left() + h / 2.0, y), h - 8.0, *whose);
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
        assert_eq!([0, 1, 2, 250].map(|n| words(For::All, n)), ["New messages", "1 new message", "2 new messages", "99+ new messages"]);
        assert_eq!([1, 2, 250].map(|n| words(For::Me, n)), ["1 mention", "2 mentions", "99+ mentions"]);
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

    /// What's new in a channel and in a server: what's to me before anything else, and how many, where that's known of all of it.
    #[test]
    fn whats_to_me_goes_first() {
        let mut s = ServerView::new("k".into(), "Brethren".into(), String::new());
        s.channels = vec![channel(1, "general", ChannelKind::Text), channel(2, "off-topic", ChannelKind::Text), channel(3, "The Tavern", ChannelKind::Voice)];
        assert_eq!((of(&s, 1), whole(&s), news(&s).len()), (None, None, 0));
        for (c, id) in [(1, 11), (1, 12), (3, 13)] {
            s.unread.insert(c);
            s.fresh.entry(c).or_default().ids.insert(id);
        }
        assert_eq!((of(&s, 1), of(&s, 2), of(&s, 3), whole(&s)), (Some((For::All, 2)), None, Some((For::All, 1)), Some((For::All, 3))));
        s.unread.insert(2);
        assert_eq!((of(&s, 2), whole(&s)), (Some((For::All, 0)), Some((For::All, 0))), "how many isn't known of one, nor of all");
        s.mentions.extend([(2, 2), (3, 1)]);
        assert_eq!((of(&s, 2), of(&s, 3), whole(&s)), (Some((For::Me, 2)), Some((For::Me, 1)), Some((For::Me, 3))));
        assert_eq!(news(&s).iter().map(|x| (x.0.id, x.1)).collect::<Vec<_>>(), [(1, For::All), (2, For::Me), (3, For::Me)], "in the order they're listed");
        // (A direct message, and one in a channel that isn't there for me any more, are nothing of the server's.)
        s.mentions.clear();
        s.unread.clear();
        s.mentions.insert(99, 4);
        assert_eq!(whole(&s), None);
    }

    /// Its mark's the taskbar's own, point for point; and it's one sign, whosever it is: in the same place, of the same size, in a row, on a picture and as a button.
    #[test]
    fn the_mark_is_the_taskbars() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        ctx.set_pixels_per_point(1.5);
        let mut at = Vec::new();
        let _ = ctx.run(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))), ..Default::default() }, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let picture = Rect::from_min_size(pos2(40.0, 40.0), vec2(48.0, 48.0));
                at = [For::All, For::Me].map(|whose| {
                    let mut all = Vec::new();
                    for n in [0, 1, 12, 640] {
                        all.push(pill(ui.painter(), pos2(300.0, 100.0), whose, n, false));
                        all.push(corner(ui.painter(), picture, whose, n, Color32::BLACK));
                    }
                    all.push(Rect::from_min_size(Pos2::ZERO, beside(ui, whose, 3).rect.size()));
                    all.push(Rect::from_min_size(Pos2::ZERO, button(ui, 26.0, whose, 3, false, "Open its chat").rect.size()));
                    assert!((all[9].width() - button_width(ui.painter(), 26.0, whose, 3, false)).abs() < 0.05);
                    all
                }).to_vec();
                assert!(button(ui, 32.0, For::All, 3, true, "Show chat").rect.width() > button(ui, 32.0, For::All, 3, false, "Show chat").rect.width());
                assert_eq!(button(ui, 32.0, For::All, 0, false, "Show chat").rect.size(), vec2(32.0, 32.0));
            });
        });
        assert_eq!(at[0], at[1], "one's another size than the other, or somewhere else");
        let (rows, corners): (Vec<Rect>, Vec<Rect>) = (at[0].iter().take(8).step_by(2).copied().collect(), at[0].iter().take(8).skip(1).step_by(2).copied().collect());
        assert!(rows.iter().all(|r| r.right() == 300.0 && (r.height() - HIGH).abs() < 0.01 && r.center().y == 100.0), "{rows:?}");
        assert_eq!(rows[0].width(), HIGH, "the mark alone, where it isn't known how many");
        assert!(rows.windows(2).all(|w| w[0].width() < w[1].width()) && rows[3].width() < 64.0, "{rows:?}");
        // (On the rail: never wider than the picture it's on, or it'd run into the window's edge.)
        assert!(corners.iter().all(|r| r.left() > 40.0 - 8.0 && r.right() == 92.0 && r.bottom() == 91.0), "{corners:?}");
        for whose in [For::All, For::Me] {
            assert!(ctx.data(|d| d.get_temp::<egui::TextureHandle>(Id::new(("news-mark", 30usize, whose)))).is_some_and(|t| t.size() == [30, 30]), "20 points are 30 of his screen's own");
        }
    }

    /// There's one sign for something waiting to be read, and it's painted here. Nobody else paints a count of their own on a disc: they're found by how they cut it down to size. (Updates
    /// to what's been installed aren't messages: they've a green one, in `plugins/ui.rs`.)
    #[test]
    fn no_second_sign() {
        fn sources(dir: &std::path::Path, all: &mut Vec<std::path::PathBuf>) {
            for f in std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()) {
                if f.is_dir() { sources(&f, all) } else if f.extension().is_some_and(|e| e == "rs") { all.push(f) }
            }
        }
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut all = Vec::new();
        sources(&src, &mut all);
        assert!(all.len() > 60, "{} files", all.len());
        let mut own = Vec::new();
        for f in &all {
            let name = f.strip_prefix(&src).unwrap().to_string_lossy().replace('\\', "/");
            if ["trail.rs", "unread.rs"].contains(&name.as_str()) {
                continue;
            }
            for (i, line) in std::fs::read_to_string(f).unwrap().lines().enumerate() {
                let count = [".min(99).to_string()", ".min(9).to_string()", "\"99+", "\"9+"].iter().any(|c| line.contains(c));
                if count && !(name == "plugins/ui.rs" && line.contains("updates.min(9)")) {
                    own.push(format!("{name}:{}: {}", i + 1, line.trim()));
                }
            }
        }
        assert!(own.is_empty(), "a count that isn't the one sign (crate::trail::pill, corner, button or beside):\n{}", own.join("\n"));
    }

    /// With the list scrolled past what's new, it's said at the end of it that's nearer, and gone to from there.
    #[test]
    fn whats_out_of_sight_is_said() {
        let view = Rect::from_min_size(pos2(72.0, 100.0), vec2(240.0, 300.0));
        let row = |y: f32| Rect::from_min_size(pos2(80.0, y), vec2(224.0, 32.0));
        let mut r = Rows::default();
        r.begins();
        for (id, y) in [(1, 20.0), (2, 60.0), (3, 200.0), (4, 420.0), (5, 480.0)] {
            assert!(!r.row(&channel(id, &format!("c{id}"), ChannelKind::Text), For::All, row(y)));
        }
        assert_eq!(r.hidden(view).map(|h| h.map(|h| h.0)), [Some(2), Some(4)], "the nearest ones");
        r.to = Some(4);
        r.begins();
        assert!(!r.row(&channel(3, "c3", ChannelKind::Text), For::All, row(200.0)));
        assert!(r.row(&channel(4, "c4", ChannelKind::Text), For::All, row(420.0)), "that's the one");
        assert!(!r.row(&channel(4, "c4", ChannelKind::Text), For::All, row(300.0)), "once");
        r.begins();
        r.row(&channel(3, "c3", ChannelKind::Text), For::All, row(200.0));
        assert_eq!(r.hidden(view).map(|h| h.is_some()), [false, false], "it's right there");
        // What's to me before what's nearer.
        r.begins();
        for (id, whose, y) in [(1, For::Me, 10.0), (2, For::All, 60.0), (3, For::All, 420.0), (4, For::Me, 470.0), (5, For::Me, 520.0)] {
            r.row(&channel(id, &format!("c{id}"), ChannelKind::Text), whose, row(y));
        }
        assert_eq!(r.hidden(view).map(|h| h.map(|h| h.0)), [Some(1), Some(4)]);
    }
}
