//! What's said in passing while a game's open in Pyr (0.17.2). Blue, Dec 26: "sometimes when hearthbound opens or someone messages me Hearthbound cuts off the bottom to show me some
//! message, this looks terrible, please fix it". A game's window is over Pyr's, and it was made smaller to clear a strip for the notice, the whole of its page across. Now the game's left
//! alone: what passes is in the bar over it, which is Pyr's own, in one line, so nothing of the game is covered either; and what waits for an answer (a friend request, something that
//! went wrong) is a card under the bar, seen through the game (`plugins::programs::Hole`).

use eframe::egui::{self, Align2, Color32, Rect, Sense, Stroke, pos2, vec2};
use pyr_engine::state::{AppState, Toast};

use crate::app::PyrApp;
use crate::{icons, theme};

/// How long a notice is there, and how long of that it takes to come and to go (seconds).
pub const LASTS: f32 = 6.0;
const COMES: f32 = 0.24;
const LEAVES: f32 = 0.2;
const H: f32 = 34.0;
/// As wide as it gets, however wide the bar is.
const WIDEST: f32 = 620.0;

/// How much of it is there, `age` after it came.
fn here(age: f32) -> f32 {
    let ease = |t: f32| 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3);
    ease(age / COMES) * (1.0 - ease((age - (LASTS - LEAVES)) / LEAVES))
}

/// How much of a message is said where others may be looking: the same as in the desktop's notices. In streamer mode that there's one, and while I share my screen whose it is and where.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tells {
    All,
    Whose,
    ThatItsThere,
}

impl Tells {
    pub fn now(st: &AppState, streaming: bool) -> Tells {
        if streaming {
            Tells::ThatItsThere
        } else if st.call.as_ref().is_some_and(|c| c.screen_on) {
            Tells::Whose
        } else {
            Tells::All
        }
    }
}

/// Whose it is and where ("Mara", "Mara mentioned you in #general"), and what they said.
pub fn parts(t: &Toast, tells: Tells) -> (&str, &str) {
    const NEW: &str = "New message";
    if t.to.is_none() {
        return ("", &t.text);
    }
    match (tells, t.text.split_once(": ")) {
        (Tells::ThatItsThere, _) => ("", NEW),
        (Tells::Whose, Some((who, _))) => (who, if who.contains(" mentioned you in ") { "" } else { NEW }),
        (Tells::Whose, None) => ("", NEW),
        (Tells::All, Some((who, said))) => (who, said),
        (Tells::All, None) => ("", &t.text),
    }
}

impl PyrApp {
    /// The newest of these in the part of the bar that's free, and how many more there are. Which one was clicked, if it was.
    pub(crate) fn notice_in_bar(&mut self, ctx: &egui::Context, bar: Rect, all: &[&Toast], tells: Tells) -> Option<Toast> {
        let t = *all.last()?;
        let age = t.at.elapsed().as_secs_f32();
        let there = here(age);
        if there < 1.0 {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(std::time::Duration::from_secs_f32((LASTS - LEAVES - age).max(0.01)));
        }
        let (who, said) = parts(t, tells);
        let (bold, font) = (theme::bold_font(13.5), theme::font(13.5));
        let more = (all.len() > 1).then(|| format!("+{}", all.len() - 1));
        let at = pos2(bar.right(), bar.center().y - 9.0 * (1.0 - there));
        let shown = egui::Area::new(egui::Id::new("notice-in-bar")).order(egui::Order::Foreground).pivot(Align2::RIGHT_CENTER).fixed_pos(at).show(ctx, |ui| {
            ui.set_opacity(there);
            let wide = |s: &str, f: &egui::FontId| if s.is_empty() { 0.0 } else { crate::emoji::text_width(ui.painter(), s, f.clone()) + 1.0 };
            let (who_w, said_w) = (wide(who, &bold), wide(said, &font));
            let more_w = more.as_ref().map_or(0.0, |m| wide(m, &bold) + 12.0);
            // (Its icon with the room round it, the space between the two, and the end.)
            let (lead, gap, end) = (36.0, if who.is_empty() || said.is_empty() { 0.0 } else { 8.0 }, 14.0);
            let w = (lead + who_w + gap + said_w + more_w + end).min(bar.width()).min(WIDEST).max(H);
            let (r, resp) = ui.allocate_exact_size(vec2(w, H), Sense::click());
            let p = ui.painter();
            let of_a_message = t.to.is_some();
            let round = theme::r(10);
            p.rect_filled(r, round, theme::mix(theme::ELEV2(), Color32::WHITE, if resp.hovered() { 0.08 } else { 0.0 }));
            p.rect_stroke(r, round, Stroke::new(1.0f32, if of_a_message { crate::trail::For::Me.color().gamma_multiply(0.75) } else { theme::LINE() }), egui::StrokeKind::Inside);
            let icon = pos2(r.left() + 19.0, r.center().y);
            if of_a_message { crate::trail::mark(p, icon, 20.0, crate::trail::For::Me) } else { icons::info(p, Rect::from_center_size(icon, vec2(17.0, 17.0)), theme::MUTED()) }
            let (x, y, to) = (r.left() + lead, r.center().y, r.right() - end - more_w);
            if !who.is_empty() {
                crate::emoji::paint_text(p, pos2(x, y), Align2::LEFT_CENTER, who, bold.clone(), theme::TEXT(), Some((to - x).max(1.0)));
            }
            let x = x + who_w + gap;
            if to - x > 14.0 {
                crate::emoji::paint_text(p, pos2(x, y), Align2::LEFT_CENTER, said, font.clone(), if who.is_empty() { theme::TEXT() } else { theme::BODY() }, Some(to - x));
            }
            if let Some(m) = &more {
                crate::emoji::paint_text(p, pos2(r.right() - end, y), Align2::RIGHT_CENTER, m, bold.clone(), theme::MUTED(), None);
            }
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{who} {said}").trim()));
            resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
        });
        shown.inner.then(|| t.clone())
    }
}

/// One of a message, in the corner: the mark, whose it is and where, and what they said under it. (0.17.2: it was a line of text in a box, and a click on it did nothing.)
pub fn card(ui: &mut egui::Ui, t: &Toast, tells: Tells) -> egui::Response {
    let (who, said) = parts(t, tells);
    let w = crate::compact::popup_width(ui.ctx(), 340.0, 44.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 11.0;
        let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
        crate::trail::mark(ui.painter(), r.center(), 22.0, crate::trail::For::Me);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.set_max_width(w - 35.0);
            if !who.is_empty() {
                crate::emoji::label(ui, who, theme::bold_font(13.5), theme::TEXT(), Some(w - 35.0), &mut |_| None);
            }
            if !said.is_empty() {
                crate::emoji::label(ui, said, theme::font(13.5), theme::BODY(), Some(w - 35.0), &mut |_| None);
            }
        });
    })
    .response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notice(text: &str, to: bool) -> Toast {
        let mut st = pyr_engine::state::AppState::default();
        if to { st.toast_of(text, "k", 7) } else { st.toast(text, false) }
        st.toasts.pop().unwrap()
    }

    #[test]
    fn whose_it_is_and_what_they_said() {
        assert_eq!(parts(&notice("Mara mentioned you in #general: where: here", true), Tells::All), ("Mara mentioned you in #general", "where: here"));
        for how in [Tells::All, Tells::Whose, Tells::ThatItsThere] {
            assert_eq!(parts(&notice("Sharing without sound: no", false), how), ("", "Sharing without sound: no"), "that's nobody's");
        }
        assert_eq!(notice("Mara: hey", true).to, Some(("k".into(), 7)), "and where a click goes");
        assert_eq!((here(0.0), here(1.0), here(LASTS), here(99.0)), (0.0, 1.0, 0.0, 0.0));
        assert!(here(0.1) > 0.3 && here(LASTS - 0.1) < 0.7);
    }

    /// Where others may be looking it says no more than the desktop's notices do: nobody's words while I share my screen, nor a name in streamer mode.
    #[test]
    fn nobodys_words_on_a_stream() {
        let (mine, group) = (notice("Mara: the code is 4711", true), notice("Mara mentioned you in #general: the code is 4711", true));
        assert_eq!((parts(&mine, Tells::Whose), parts(&group, Tells::Whose)), (("Mara", "New message"), ("Mara mentioned you in #general", "")));
        assert_eq!((parts(&mine, Tells::ThatItsThere), parts(&group, Tells::ThatItsThere)), (("", "New message"), ("", "New message")));
        let st = AppState::default();
        assert_eq!((Tells::now(&st, false), Tells::now(&st, true)), (Tells::All, Tells::ThatItsThere));
    }
}
