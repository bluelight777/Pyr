//! The Studio's first page: what to make, what's being made, and how it gets to everyone.

use eframe::egui::{self, Align, Align2, Color32, CursorIcon, Layout, Painter, Rect, RichText, Sense, Stroke, StrokeKind, pos2, vec2};
use pyr_engine::state::AppState;
use pyr_engine::studio::{Project, Sort};
use pyr_proto::control::SubmissionStatus;

use crate::app::PyrApp;
use crate::{icons, theme};

/// Something in a rounded, colored patch: what a thing is, or how it stands.
pub fn pill(ui: &mut egui::Ui, text: &str, fill: Color32, ink: Color32) -> egui::Response {
    let g = ui.painter().layout_no_wrap(text.to_string(), theme::bold_font(12.0), ink);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 16.0, 22.0), Sense::hover());
    ui.painter().rect_filled(r, theme::r(6), fill);
    ui.painter().galley(r.center() - g.size() / 2.0, g, ink);
    resp
}

/// How a project stands: only here, sent in, or in the Library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    Draft,
    /// It isn't known yet how it stands.
    Sent,
    InReview,
    Live,
    /// Sent back.
    SentBack,
}

impl Stands {
    pub fn pill(self, ui: &mut egui::Ui) {
        let (word, c) = match self {
            Stands::Draft => ("Draft", theme::MUTED()),
            Stands::Sent => ("Sent in", theme::MUTED()),
            Stands::InReview => ("In review", Color32::from_rgb(0xe2, 0xa0, 0x3c)),
            Stands::Live => ("Live", theme::ONLINE()),
            Stands::SentBack => ("Sent back", theme::LIVE()),
        };
        let fill = theme::mix(theme::ELEV(), c, 0.28);
        pill(ui, word, fill, theme::readable(theme::mix(c, theme::TEXT(), 0.35), fill, 4.5));
    }
}

/// How the last version of it that was sent in stands.
pub fn stands(st: &AppState, sent: Option<i64>) -> Stands {
    let Some(n) = sent else { return Stands::Draft };
    match st.my_last_submissions.iter().flatten().find(|e| e.id == n).map(|e| e.status) {
        Some(SubmissionStatus::Listed) => Stands::Live,
        Some(SubmissionStatus::Rejected) => Stands::SentBack,
        Some(SubmissionStatus::New | SubmissionStatus::Approved) => Stands::InReview,
        // (Nobody's said yet, or it's from so long ago that it isn't told of.)
        None => Stands::Sent,
    }
}

/// What Firelit Games wrote about it to me: why it was sent back, or what it's waiting for.
pub fn told(st: &AppState, sent: Option<i64>) -> Option<&str> {
    let e = st.my_last_submissions.as_ref()?.iter().find(|e| Some(e.id) == sent)?;
    (e.status != SubmissionStatus::Listed).then_some(e.note.trim()).filter(|n| !n.is_empty())
}

pub fn sort_icon(p: &Painter, r: Rect, sort: Sort) {
    match sort {
        Sort::App => icons::window(p, r, theme::EMBER()),
        Sort::Plugin => icons::puzzle(p, r, Color32::from_rgb(0x6f, 0xb1, 0xf2)),
        Sort::Skin => icons::palette(p, r),
    }
}

/// Pyr's window, small, with what each of the three changes lit up.
fn little_window(p: &Painter, r: Rect, sort: Sort) {
    let dim = theme::mix(theme::ELEV2(), theme::MUTED(), 0.18);
    let lit = theme::EMBER();
    let h = r.height();
    let at = |x: f32, y: f32, w: f32, t: f32| Rect::from_min_size(r.min + vec2(x * h, y * h), vec2(w * h, t * h));
    let round = theme::r(4);
    let lines = |p: &Painter, r: Rect, n: usize, c: Color32| {
        for i in 0..n {
            let w = [0.7, 0.5, 0.8, 0.45][i % 4] * (r.width() - 12.0);
            p.rect_filled(Rect::from_min_size(r.min + vec2(6.0, 8.0 + i as f32 * 14.0), vec2(w, 4.0)), theme::r(2), c);
        }
    };
    let glow = |p: &Painter, r: Rect| {
        for (g, a) in [(7.0, 16), (4.0, 28)] {
            p.rect_filled(r.expand(g), theme::r(8), Color32::from_rgba_unmultiplied(lit.r(), lit.g(), lit.b(), a));
        }
    };
    let faint = theme::mix(dim, theme::MUTED(), 0.35);
    match sort {
        Sort::App => {
            p.rect_filled(at(0.0, 0.0, 0.16, 1.0), round, dim);
            let big = at(0.2, 0.0, 1.4, 1.0);
            glow(p, big);
            p.rect_filled(big, theme::r(6), lit);
            let c = big.center();
            p.add(egui::Shape::convex_polygon(vec![c + vec2(-0.12 * h, -0.17 * h), c + vec2(-0.12 * h, 0.17 * h), c + vec2(0.17 * h, 0.0)], theme::mix(lit, Color32::BLACK, 0.75), Stroke::NONE));
        }
        Sort::Plugin => {
            p.rect_filled(at(0.0, 0.0, 0.16, 1.0), round, dim);
            let (list, boxed) = (at(0.2, 0.0, 0.35, 1.0), at(0.59, 0.82, 0.65, 0.18));
            glow(p, list);
            glow(p, boxed);
            p.rect_filled(list, round, lit);
            lines(p, list, 4, theme::mix(lit, Color32::WHITE, 0.35));
            let chat = at(0.59, 0.0, 0.65, 0.78);
            p.rect_filled(chat, round, dim);
            lines(p, chat, 3, faint);
            p.rect_filled(boxed, round, lit);
            p.rect_filled(at(1.28, 0.0, 0.34, 1.0), round, dim);
        }
        Sort::Skin => {
            let mix = |t: f32| theme::mix(theme::mix(Color32::from_rgb(0xf0, 0x7a, 0x5a), Color32::from_rgb(0x7a, 0x4a, 0xd0), (t * 1.6).min(1.0)), Color32::from_rgb(0x3f, 0xb8, 0x9a), (t * 1.8 - 0.8).clamp(0.0, 1.0));
            for (x, y, w, t) in [(0.0, 0.0, 0.16, 1.0), (0.2, 0.0, 0.35, 1.0), (0.59, 0.0, 0.65, 0.78), (0.59, 0.82, 0.65, 0.18), (1.28, 0.0, 0.34, 1.0)] {
                let b = at(x, y, w, t);
                let mut m = egui::Mesh::default();
                let k = |x: f32| (x - r.left()) / (1.62 * h);
                for (q, c) in [(b.left_top(), mix(k(b.left()))), (b.right_top(), mix(k(b.right()))), (b.right_bottom(), theme::mix(mix(k(b.right())), theme::SIDE(), 0.45)), (b.left_bottom(), theme::mix(mix(k(b.left())), theme::SIDE(), 0.45))] {
                    m.colored_vertex(q, c);
                }
                m.add_triangle(0, 1, 2);
                m.add_triangle(0, 2, 3);
                p.add(m);
            }
        }
    }
}

/// How long ago, in as few words as say it.
pub fn ago(at: i64) -> String {
    let s = (pyr_proto::now_ms() - at) / 1000;
    match s {
        ..60 => "Just now".into(),
        60..3600 => format!("{} minute{} ago", s / 60, if s / 60 == 1 { "" } else { "s" }),
        3600..86_400 => format!("{} hour{} ago", s / 3600, if s / 3600 == 1 { "" } else { "s" }),
        86_400..172_800 => "Yesterday".into(),
        _ => format!("{} days ago", s / 86_400),
    }
}

impl PyrApp {
    /// The Studio: what to make and what's being made, or the project that's open.
    pub(crate) fn studio_home(&mut self, ui: &mut egui::Ui, st: &AppState) {
        let ctx = ui.ctx().clone();
        self.studio.refresh(&ctx, false);
        ctx.request_repaint_after(std::time::Duration::from_secs(5));
        // (No wider than its three cards get: in a very wide window what's beside them went off to the far side.)
        ui.set_max_width(ui.available_width().min(3.0 * 560.0 + 32.0));
        ui.label(RichText::new("What do you want to make?").font(theme::bold_font(22.0)).color(theme::TEXT()));
        ui.label(RichText::new("All of it happens here. Nothing to download, no other program to open.").font(theme::font(14.5)).color(theme::MUTED()));
        ui.add_space(14.0);
        let gap = 16.0;
        let across = if ui.available_width() > 720.0 { 3 } else { 1 };
        let w = ((ui.available_width() - gap * (across as f32 - 1.0)) / across as f32).min(560.0);
        let mut start = None;
        let said = |ui: &egui::Ui, sort: Sort| {
            let (is, such) = match sort {
                Sort::App => ("Something you open.", "A game, a tool, a board for your server"),
                Sort::Plugin => ("Something that changes how Pyr works.", "A button, a command, a panel"),
                Sort::Skin => ("Something that changes how Pyr looks.", "Colors, a picture, fonts and sounds"),
            };
            let of = |text, size, c| crate::plugins::shelf::few_lines(ui, text, theme::font(size), c, w - 40.0, 3);
            (of(is, 15.0, theme::BODY()), of(such, 13.5, theme::MUTED()))
        };
        // (In a narrow window what's said of one takes two lines, and each card is as much taller as the one with the most to say.)
        let more = Sort::ALL.iter().map(|s| said(ui, *s)).map(|(is, such)| (is.rows.len().max(1) - 1) as f32 * 19.0 + (such.rows.len().max(1) - 1) as f32 * 17.0).fold(0.0, f32::max);
        let card = |ui: &mut egui::Ui, sort: Sort, start: &mut Option<Sort>| {
            let (what, button) = match sort {
                Sort::App => ("An app", "Make an app"),
                Sort::Plugin => ("A plugin", "Make a plugin"),
                Sort::Skin => ("A skin", "Make a skin"),
            };
            let (is, such) = said(ui, sort);
            let (r, _) = ui.allocate_exact_size(vec2(w, 330.0 + more), Sense::hover());
            let p = ui.painter().clone();
            p.rect_filled(r, theme::r(14), theme::mix(theme::ELEV(), theme::MAIN(), 0.35));
            p.rect_stroke(r, theme::r(14), Stroke::new(1.0f32, theme::LINE()), StrokeKind::Inside);
            let pic = Rect::from_min_size(r.min + vec2(18.0, 18.0), vec2(w - 36.0, 138.0));
            p.rect_filled(pic, theme::r(10), theme::mix(theme::SIDE(), Color32::BLACK, 0.18));
            let h = 92.0;
            little_window(&p, Rect::from_center_size(pic.center(), vec2(1.62 * h, h)), sort);
            let x = r.left() + 20.0;
            sort_icon(&p, Rect::from_min_size(pos2(x, pic.bottom() + 19.0), vec2(20.0, 20.0)), sort);
            p.text(pos2(x + 30.0, pic.bottom() + 29.0), Align2::LEFT_CENTER, what, theme::bold_font(20.0), theme::TEXT());
            let y = pic.bottom() + 51.0;
            let below = y + is.size().y + 5.0;
            p.galley(pos2(x, y), is, theme::BODY());
            p.galley(pos2(x, below), such, theme::MUTED());
            let b = Rect::from_min_size(pos2(x, r.bottom() - 54.0), vec2(136.0, 36.0));
            let mut over = ui.new_child(egui::UiBuilder::new().id_salt(("make", what)).max_rect(r));
            if over.put(b, egui::Button::new(RichText::new(button).font(theme::bold_font(14.5)).color(theme::TEXT())).fill(theme::ELEV2()).corner_radius(theme::r(8))).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                *start = Some(sort);
            }
        };
        if across == 3 {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                Sort::ALL.iter().for_each(|s| card(ui, *s, &mut start));
            });
        } else {
            ui.spacing_mut().item_spacing.y = gap;
            Sort::ALL.iter().for_each(|s| card(ui, *s, &mut start));
        }
        if let Some(s) = start {
            self.studio.naming = Some((s, String::new()));
        }
        ui.add_space(22.0);
        let whole = ui.available_width();
        let steps_w = if whole > 980.0 { 330.0 } else { 0.0 };
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(whole - steps_w - if steps_w > 0.0 { 28.0 } else { 0.0 });
                self.projects(ui, st);
            });
            if steps_w > 0.0 {
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.set_width(steps_w);
                    steps(ui);
                });
            }
        });
        if steps_w == 0.0 {
            ui.add_space(18.0);
            steps(ui);
        }
    }

    fn projects(&mut self, ui: &mut egui::Ui, st: &AppState) {
        ui.label(RichText::new("Your projects").font(theme::bold_font(14.5)).color(theme::MUTED()));
        ui.add_space(6.0);
        let Some(list) = self.studio.list.clone() else {
            ui.spinner();
            return;
        };
        if list.is_empty() {
            ui.label(RichText::new("What you make is here, to go on with.").color(theme::DIM()));
            return;
        }
        let ctx = ui.ctx().clone();
        for p in &list {
            let mut open = false;
            self.project_row(ui, st, p, &mut open);
            if open && !self.studio.opening {
                self.studio.open(&ctx, &p.id);
            }
            ui.add_space(8.0);
        }
    }

    fn project_row(&mut self, ui: &mut egui::Ui, st: &AppState, p: &Project, open: &mut bool) {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::click());
        let hot = resp.hovered();
        let painter = ui.painter().clone();
        painter.rect_filled(r, theme::r(10), if hot { theme::ELEV() } else { theme::mix(theme::ELEV(), theme::MAIN(), 0.35) });
        painter.rect_stroke(r, theme::r(10), Stroke::new(1.0f32, theme::LINE()), StrokeKind::Inside);
        sort_icon(&painter, Rect::from_center_size(pos2(r.left() + 26.0, r.center().y), vec2(19.0, 19.0)), p.sort);
        let mut line = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink2(vec2(48.0, 0.0))).layout(Layout::left_to_right(Align::Center)));
        line.add(egui::Label::new(RichText::new(&p.name).font(theme::bold_font(16.0)).color(theme::TEXT())).truncate().selectable(false));
        line.label(RichText::new(p.sort.name()).font(theme::font(13.5)).color(theme::DIM()));
        stands(st, self.studio.sent.get(&p.id).copied()).pill(&mut line);
        let mut end = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink2(vec2(12.0, 0.0))).layout(Layout::right_to_left(Align::Center)));
        if end.add(egui::Button::new(RichText::new("Open").font(theme::bold_font(14.0)).color(theme::TEXT())).fill(theme::ELEV2()).corner_radius(theme::r(8)).min_size(vec2(72.0, 32.0))).clicked() || resp.clicked() {
            *open = true;
        }
        let (bin, trash) = end.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
        if hot || trash.hovered() {
            icons::trash(end.painter(), bin.shrink(6.0), if trash.hovered() { theme::LIVE() } else { theme::MUTED() });
        }
        if trash.on_hover_text("Delete it").on_hover_cursor(CursorIcon::PointingHand).clicked() {
            self.studio.deleting = Some(p.id.clone());
            *open = false;
        }
        end.label(RichText::new(ago(p.changed)).font(theme::font(13.0)).color(theme::MUTED()));
        resp.on_hover_cursor(CursorIcon::PointingHand);
    }
}

fn steps(ui: &mut egui::Ui) {
    ui.label(RichText::new("From idea to everyone").font(theme::bold_font(14.5)).color(theme::MUTED()));
    ui.add_space(8.0);
    for (n, what, how) in [(1, "Make it.", "Say what you want, or write it yourself."), (2, "Try it.", "It runs in your Pyr, for you and who you ask."), (3, "Publish it.", "Firelit Games reads it, then it's in the Library.")] {
        ui.horizontal_top(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
            let fill = theme::mix(theme::ELEV(), theme::EMBER(), 0.45);
            ui.painter().circle_filled(r.center(), 15.0, fill);
            ui.painter().text(r.center(), Align2::CENTER_CENTER, n.to_string(), theme::bold_font(15.0), theme::readable(theme::TEXT(), fill, 4.5));
            ui.add_space(6.0);
            let mut job = egui::text::LayoutJob::default();
            job.wrap.max_width = ui.available_width();
            job.append(what, 0.0, egui::TextFormat { font_id: theme::bold_font(14.5), color: theme::TEXT(), ..Default::default() });
            job.append(&format!(" {how}"), 0.0, egui::TextFormat { font_id: theme::font(14.5), color: theme::BODY(), ..Default::default() });
            ui.vertical(|ui| {
                ui.add_space(4.0);
                ui.label(job);
            });
        });
        ui.add_space(8.0);
    }
}
