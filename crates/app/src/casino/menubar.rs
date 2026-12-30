//! Pyr Casino's menu bar (0.13.6), across the top of every casino page as 0.13.28 draws it:
//! the casino's mark and name, Lobby and Games (a menu of every game), then the VIP Club, the
//! leaderboard, your profile, and for the staff, Staff and the control room; Keys and Fairness
//! at the right. Each button has its name by it where there's room ([`layout`]); on a narrower window it's
//! the icon alone, its name on hovering. Every size and color is 0.13.28's, measured off its screen (its
//! icons pixel by pixel), most of them 2 left of their buttons' middles, as there.

use eframe::egui::{self, Align2, Color32, CornerRadius, Pos2, Rect, Sense, Shape, Stroke, pos2, vec2};
use eframe::emath::GuiRounding;

use super::col;
use crate::icons;
use crate::theme;

/// The bar's height.
pub const BAR_H: f32 = 58.0;
/// A button: 44 by 40, 9 from the bar's top, 48 apart.
const BUTTON: egui::Vec2 = egui::vec2(44.0, 40.0);
const STEP: f32 = 48.0;
/// The icons when idle, and pointed at or open.
const IDLE: Color32 = Color32::from_gray(200);
const LIT: Color32 = Color32::WHITE;
/// Lobby, and the games menu's corner.
const ORANGE: Color32 = Color32::from_rgb(255, 122, 26);
/// The bar's own dark, where the house's door is.
const DOOR: Color32 = Color32::from_rgb(21, 12, 13);
/// The bar's name shows on a bar wider than this, where the buttons are icons alone.
const TITLED: f32 = 760.0;
/// The first named button's left edge without the bar's name; the least there is between the pages' buttons and the ones at the right.
const UNTITLED_FROM: f32 = 58.0;
const CLEAR: f32 = 18.0;
/// A named button: the first one's left edge (from the bar's), its icon's middle and its name
/// (from its own), and how much wider it is than its name; Games' arrow takes a little more.
const NAMED_FROM: f32 = 165.0;
const NAMED_ICON: f32 = 22.0;
const NAMED_TEXT: f32 = 36.0;
const NAMED_PAD: f32 = 45.8;
/// The same where that's a little too much: 0.13.28's own.
const NAMED_TIGHT: f32 = 39.8;
const ARROW_W: f32 = 18.8;

/// How wide a bar has to be for so many buttons with no names by them, nor the casino's.
pub fn room_for(buttons: usize) -> f32 {
    // (The first one's middle 76 in, the last one's 36 in from the other end, 20 for the line and a little between the two sets.)
    76.0 + 36.0 + 20.0 + CLEAR + BUTTON.x + STEP * buttons.saturating_sub(2) as f32
}

/// What a button on the bar is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Item {
    Lobby,
    Games,
    Vip,
    Leaderboard,
    Profile,
    Staff,
    Cms,
    Store,
    Split,
    Size,
    Keys,
    Fairness,
}

impl Item {
    pub fn tip(self) -> &'static str {
        match self {
            Item::Lobby => "Lobby",
            Item::Games => "Games",
            Item::Vip => "VIP Club",
            Item::Leaderboard => "Leaderboard",
            Item::Profile => "Profile",
            Item::Staff => "Staff",
            Item::Cms => "Control room",
            Item::Store => "Store",
            Item::Split => "Split",
            Item::Size => "Size",
            Item::Keys => "Keys",
            Item::Fairness => "Fairness",
        }
    }
}

/// What the bar did: the item clicked, if one was, and where the Games button is (its menu
/// hangs from it).
pub struct Bar {
    pub clicked: Option<Item>,
    pub games: Option<Rect>,
    /// And its Split and Size buttons, the same way.
    pub split: Option<Rect>,
    pub size: Option<Rect>,
    /// The one that's pointed at.
    pub near: Option<Item>,
}

/// Where everything on the bar goes.
struct Plan {
    /// Each button, and whether its name's by it.
    buttons: Vec<(Item, Rect, bool)>,
    /// Whether the casino's own name is there.
    titled: bool,
    /// The line between Games and the pages.
    line: Option<f32>,
}

/// A bar's plan. Names go where there's no room for them: first the ones at the right (Size, Keys and Fairness have pictures that say it), then the
/// casino's own, then the pages', all at once. (0.16.29. 0.13.28 took every name off a bar under 1151 wide, with room on it for all of them down to
/// about 960: Pyr's window as it first opens has a bar 1040 wide, and on it, or with the casino made bigger to be read, there wasn't a word.)
fn layout(bar: Rect, left: &[Item], right: &[Item], name: impl Fn(Item) -> f32) -> Plan {
    let t = bar.top() + 9.0;
    let wide = |item: Item, pad: f32| name(item) + pad + if item == Item::Games { ARROW_W } else { 0.0 };
    // (4 apart; 24 after Games, a line between.)
    let run = |items: &[Item], pad: f32| items.iter().map(|i| wide(*i, pad) + 4.0).sum::<f32>();
    let icons = 58.0 + STEP * right.len().saturating_sub(1) as f32;
    // (The store keeps its name longer than the rest of them, and than the casino: a star alone doesn't say what's behind it.)
    let store = right.first() == Some(&Item::Store);
    // (Whether it's all there: from where, with the words at the right, the store's alone, or their pictures.)
    let fits = |from: f32, rest: Words, pad: f32| {
        let pages = run(left, pad) - 4.0 + if left.len() > 2 { 20.0 } else { 0.0 };
        let rest = match rest {
            Words::All => 14.0 + run(right, pad) - 4.0,
            Words::Store => icons - BUTTON.x + wide(Item::Store, pad),
            Words::None => icons,
        };
        from + pages + CLEAR + rest <= bar.width()
    };
    let ways: &[(f32, Words)] = if store {
        &[(NAMED_FROM, Words::All), (NAMED_FROM, Words::Store), (UNTITLED_FROM, Words::Store), (UNTITLED_FROM, Words::None)]
    } else {
        &[(NAMED_FROM, Words::All), (NAMED_FROM, Words::None), (UNTITLED_FROM, Words::None)]
    };
    let found = ways.iter().flat_map(|(from, rest)| [NAMED_PAD, NAMED_TIGHT].map(|pad| (*from, *rest, pad))).find(|(from, rest, pad)| fits(*from, *rest, *pad));
    let (pages_named, rest_named, titled) = found.map_or((false, Words::None, bar.width() > TITLED.max(room_for(left.len() + right.len()) + 111.0)), |(from, rest, _)| (true, rest, from == NAMED_FROM));
    let pad = found.map_or(NAMED_PAD, |f| f.2);
    let named = |item: Item| wide(item, pad);
    let mut plan = Plan { buttons: Vec::new(), titled, line: None };
    if pages_named {
        let mut x = bar.left() + if titled { NAMED_FROM } else { UNTITLED_FROM };
        for (i, &item) in left.iter().enumerate() {
            let r = Rect::from_min_size(pos2(x, t), vec2(named(item), BUTTON.y));
            plan.buttons.push((item, r, true));
            x = r.right() + 4.0;
            if i == 1 {
                plan.line = Some(r.right() + 12.0);
                x += 20.0;
            }
        }
    } else {
        // From the left: Lobby's middle 187 in (76 without the name), Games, a line, then the rest.
        let shift = if titled { 0.0 } else { 111.0 };
        let mut x = bar.left() + 187.0 - shift;
        for (i, &item) in left.iter().enumerate() {
            plan.buttons.push((item, Rect::from_center_size(pos2(x, t + 20.0), BUTTON), false));
            x += STEP;
            if i == 1 {
                plan.line = Some(bar.left() + 269.5 - shift);
                x += 20.0;
            }
        }
    }
    if rest_named == Words::All {
        // From the right, the last one 14 in from the edge.
        let mut x = bar.right() - 14.0;
        for &item in right.iter().rev() {
            let r = Rect::from_min_size(pos2(x - named(item), t), vec2(named(item), BUTTON.y));
            plan.buttons.push((item, r, true));
            x = r.left() - 4.0;
        }
    } else {
        // From the right: the last one's middle 36 in from the edge.
        let mut x = bar.right() - 36.0 - STEP * right.len().saturating_sub(1) as f32;
        for &item in right {
            let r = Rect::from_center_size(pos2(x, t + 20.0), BUTTON);
            let said = item == Item::Store && rest_named == Words::Store;
            plan.buttons.push((item, if said { Rect::from_min_max(pos2(r.right() - named(item), r.top()), r.max) } else { r }, said));
            x += STEP;
        }
    }
    plan
}

/// Which of the buttons at the right have their names by them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Words {
    All,
    Store,
    None,
}

/// The bar, across `bar` (`BAR_H` tall): `left` are the items from Lobby on, `right` the ones at
/// the right end, `on` the page showing (its button lit, a gold line under it), `open` an item
/// whose menu is open (warmed, an orange line under it).
pub fn bar(ui: &mut egui::Ui, bar: Rect, left: &[Item], right: &[Item], on: Option<Item>, open: Option<Item>) -> Bar {
    let p = ui.painter().clone();
    // Its dark, down from (28,16,16) to (14,8,10). (Over dark gold, the dark ending half a point above the foot, on the screen's pixels: a
    // hairline of gold along it on a screen scaled past 1, none at 1, as 0.13.28's.)
    let ppp = ui.ctx().pixels_per_point();
    p.rect_filled(Rect::from_min_max(pos2(bar.left(), bar.bottom() - 1.0), bar.max), CornerRadius::ZERO, col::GOLD_DARK);
    let dark = Rect::from_min_max(bar.min, pos2(bar.right(), ((bar.bottom() - 0.5) * ppp).round() / ppp));
    super::vgrad(&p, dark, Color32::from_rgb(28, 16, 16), Color32::from_rgb(14, 8, 10));
    // The mark and the name.
    let (l, t) = (bar.left(), bar.top());
    p.circle_filled(pos2(l + 30.5, t + 28.5), 16.5, Color32::from_rgb(34, 25, 26));
    crate::poker::mark::icon(&p, pos2(l + 30.0, t + 29.0), 22.0, col::GOLD2);
    let name_font = theme::bold_font(13.5);
    // (Laid out uncolored: each is drawn in its state's color.)
    let named = |item: Item| p.layout_no_wrap(item.tip().to_string(), name_font.clone(), Color32::PLACEHOLDER);
    let plan = layout(bar, left, right, |i| named(i).size().x);
    // (Where it's in the way the name goes, and the buttons move up into its place.)
    if plan.titled {
        p.text(pos2(l + 54.0, t + 29.0), Align2::LEFT_CENTER, "PYR CASINO", theme::display_font("anton", 21.0), col::GOLD2);
    }
    let mut out = Bar { clicked: None, games: None, split: None, size: None, near: None };
    let mut button = |ui: &mut egui::Ui, item: Item, r: Rect, wide: bool| {
        let id = ui.id().with(("casino-bar", item as u8));
        let mut resp = ui.interact(r, id, Sense::click());
        // (Its name, where that's not on the bar, and what it's for where that needs saying, in one tip. None while what it opens is open: Size's two were
        // over the sizes.)
        let about = match item {
            Item::Keys => Some("Every game's keys: set them as you like"),
            Item::Split => Some("Two or four games at once"),
            Item::Size => Some("Bigger or smaller: everything in the casino"),
            _ => None,
        };
        let name = (!wide).then(|| item.tip());
        let tip: Vec<&str> = name.into_iter().chain(about).collect();
        if !tip.is_empty() && open != Some(item) {
            resp = resp.on_hover_text(tip.join("\n"));
        }
        let lit = on == Some(item);
        let opened = open == Some(item);
        let hot = resp.hovered() || opened;
        if lit {
            // (On whole pixels, as a plain rectangle would be.)
            super::vgrad_round(&p, r.round_to_pixels(ui.ctx().pixels_per_point()), 9.0, Color32::from_rgb(67, 53, 40), Color32::from_rgb(59, 48, 37));
        } else if opened {
            p.rect_filled(r, CornerRadius::same(9), ORANGE.gamma_multiply(0.18));
        } else if hot {
            p.rect_filled(r, CornerRadius::same(10), Color32::from_rgba_unmultiplied(255, 255, 255, 12));
        }
        if lit || opened {
            // The line under it: gold for the page showing, orange for a menu open.
            let line = Rect::from_center_size(pos2(r.center().x, t + 55.5), vec2(r.width() - 20.0, 3.0));
            p.rect_filled(line, CornerRadius::same(1), if lit { col::GOLD2 } else { ORANGE });
        }
        let ink = if lit || hot { LIT } else { IDLE };
        let tight = if wide { squeezed(item, r.width(), named(item).size().x) } else { 0.0 };
        let at = if wide { pos2(r.left() + NAMED_ICON - tight + named_nudge(item), r.center().y) } else { r.center() };
        icon(&p, item, at, ink);
        if wide {
            let name = named(item);
            let x = r.left() + NAMED_TEXT - tight;
            let end = x + name.size().x;
            p.galley(pos2(x, t + 29.0 - name.size().y / 2.0), name, ink);
            if item == Item::Games {
                // An arrow: down, or up while its menu is open.
                let c = end + 10.35;
                let (a, b) = if opened { (t + 31.0, t + 27.0) } else { (t + 27.2, t + 31.0) };
                p.add(Shape::line(vec![pos2(c - 3.8, a), pos2(c, b), pos2(c + 3.8, a)], Stroke::new(1.8f32, ink)));
            }
        }
        if item == Item::Games {
            out.games = Some(r);
        }
        if item == Item::Split {
            out.split = Some(r);
        }
        if item == Item::Size {
            out.size = Some(r);
        }
        if resp.hovered() {
            out.near = Some(item);
        }
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            out.clicked = Some(item);
        }
    };
    for (item, r, wide) in plan.buttons {
        button(ui, item, r, wide);
    }
    if let Some(x) = plan.line {
        p.line_segment([pos2(x, t + 16.0), pos2(x, t + 42.0)], Stroke::new(1.0f32, Color32::from_rgb(48, 40, 40)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What's on a button with its name by it is in the button's middle, on a bar with room to spare and on a tighter one.
    #[test]
    fn whats_on_a_button_is_in_its_middle() {
        for (item, pad) in [Item::Lobby, Item::Games, Item::Profile].into_iter().flat_map(|i| [NAMED_PAD, NAMED_TIGHT].map(|p| (i, p))) {
            let (name, arrow) = (44.0, if item == Item::Games { ARROW_W } else { 0.0 });
            let width = name + pad + arrow;
            let tight = squeezed(item, width, name);
            // (A house and the four tiles begin 11 left of an icon's middle.)
            let (left, right) = (NAMED_ICON - tight - 11.0, width - arrow - (NAMED_TEXT - tight + name));
            assert!((left - right).abs() < 1.5 && right > 6.0, "{item:?}, {pad}: {left} and {right}");
        }
    }

    /// At every width a bar can be, for a player, for staff and for who runs it: every button's on it, none over another, over the casino's name or off
    /// its end; and where the names go, they go as they should: the pages' last.
    #[test]
    fn the_names_are_there_where_they_fit() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(Default::default(), |_| {});
        let mut titles = 0.0;
        let mut names = std::collections::HashMap::new();
        let player = vec![Item::Lobby, Item::Games, Item::Vip, Item::Leaderboard, Item::Profile];
        let staff = [player.clone(), vec![Item::Staff]].concat();
        let owner = [staff.clone(), vec![Item::Cms]].concat();
        // (Split's there where there's room for two pages, or on one of them; the store's for who runs the server, in Keys' place where there's no room for
        // all of them.)
        let all = [Item::Store, Item::Split, Item::Size, Item::Keys, Item::Fairness];
        let fewer = [Item::Store, Item::Split, Item::Size, Item::Fairness];
        let fewest = [Item::Store, Item::Split, Item::Size];
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            for i in owner.iter().chain(&all) {
                names.insert(*i as u8, p.layout_no_wrap(i.tip().into(), theme::bold_font(13.5), Color32::WHITE).size().x);
            }
            titles = p.layout_no_wrap("PYR CASINO".into(), theme::display_font("anton", 21.0), Color32::WHITE).size().x;
        });
        for (left, right) in [&player, &staff, &owner].into_iter().flat_map(|l| [(l, &all[2..]), (l, &all[1..])]).chain([(&owner, &all[..]), (&owner, &fewer[..]), (&owner, &fewest[..]), (&player, &all[..])]) {
            let mut before = (false, false);
            // (From the narrowest a page is: a quarter of the smallest there's room for four on.)
            for w in ((room_for(left.len() + right.len()).ceil() as usize).max(600)..1600).step_by(5) {
                let bar = Rect::from_min_size(pos2(240.0, 30.0), vec2(w as f32, BAR_H));
                let plan = layout(bar, left, right, |i| names[&(i as u8)]);
                assert_eq!(plan.buttons.len(), left.len() + right.len());
                let foot = bar.left() + if plan.titled { 54.0 + titles } else { 48.0 };
                for (i, (item, r, _)) in plan.buttons.iter().enumerate() {
                    assert!(r.left() >= foot && r.right() <= bar.right(), "{item:?} at {w}: {r:?}");
                    for (other, there, _) in &plan.buttons[..i] {
                        assert!(!r.intersects(*there), "{item:?} over {other:?} at {w}");
                    }
                }
                let named = |set: &[Item]| plan.buttons.iter().filter(|b| set.contains(&b.0)).all(|b| b.2);
                let now = (named(left), named(right));
                assert!(now.0 || !now.1, "the pages' names go last");
                assert!(now.0 >= before.0 && now.1 >= before.1, "a wider bar has fewer names, at {w}");
                before = now;
                // (The store says what it is on every bar the pages do, but for the narrowest.)
                if right.contains(&Item::Store) && w >= 1_180 {
                    assert!(plan.buttons.iter().any(|b| b.0 == Item::Store && b.2), "the store has no name at {w}");
                }
                // (Pyr's window as it first opens; and the biggest there is on a big screen, the casino at 130%.)
                if left.len() == 5 {
                    let more = 60 * (right.len() - 3);
                    assert!(w < 1040 + 2 * more || now == (true, true), "not every name at {w}");
                    assert!(w < 760 + more || now.0, "the pages' names aren't there at {w}");
                }
            }
            assert_eq!(before, (true, true));
        }
        assert!(room_for(owner.len() + fewest.len()) <= 600.0, "whoever runs the casino has a page it doesn't fit on");
    }
}

/// How much further left what's on a named button goes where the button's a little narrower: half of what it's less, so that it stays in its middle. (Its name was all but at its end.)
fn squeezed(item: Item, width: f32, name: f32) -> f32 {
    (NAMED_PAD - (width - name - if item == Item::Games { ARROW_W } else { 0.0 })) / 2.0
}

/// How far right (left, if less than nothing) of where it'd be on its own an icon sits in a named
/// button (0.13.28's, measured).
fn named_nudge(item: Item) -> f32 {
    match item {
        Item::Vip => -0.45,
        Item::Fairness => -0.19,
        _ => 0.0,
    }
}

/// The keyboard on a game's top bar (its Keys button), about `c` (the button's middle): smaller
/// than the menu bar's and in its middle, as 0.13.28 draws it, read off its screen pixel by pixel.
pub fn top_bar_keyboard_icon(p: &egui::Painter, c: Pos2, ink: Color32) {
    let at = |x: f32, y: f32| pos2(c.x + x, c.y + y);
    p.rect_stroke(Rect::from_min_max(at(-8.2, -5.2), at(8.2, 5.2)), CornerRadius::same(3), Stroke::new(1.6f32, ink), egui::StrokeKind::Middle);
    for (row, y) in [-4.0, -1.0].into_iter().enumerate() {
        for (i, x) in [-6.0, -3.0, 1.0, 5.0].into_iter().enumerate() {
            p.rect_filled(Rect::from_min_size(at(x, y), vec2(2.0, 2.0)), CornerRadius::ZERO, if row == 0 && i == 0 { col::GOLD2 } else { ink });
        }
    }
    p.rect_filled(Rect::from_min_max(at(-5.0, 3.17), at(5.0, 4.83)), CornerRadius::ZERO, ink);
}

/// An item's icon, about `c` (its button's middle, on a whole pixel). Each as 0.13.28 draws it,
/// read off its screen pixel by pixel: most sit 2 left of the middle.
fn icon(p: &egui::Painter, item: Item, c: Pos2, ink: Color32) {
    let at = |x: f32, y: f32| pos2(c.x + x, c.y + y);
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(at(x0, y0), at(x1, y1));
    match item {
        Item::Lobby => {
            // A house: the roof, the walls (rounded at the foot), and a door of the bar's dark.
            p.add(Shape::convex_polygon(vec![at(-1.8, -9.9), at(7.3, -0.9), at(-11.0, -0.9)], ink, Stroke::NONE));
            p.rect_filled(rect(-8.0, -1.0, 5.0, 8.0), CornerRadius { nw: 0, ne: 0, sw: 2, se: 2 }, ink);
            p.rect_filled(rect(-4.0, 2.0, 1.0, 8.0), CornerRadius::ZERO, DOOR);
        }
        Item::Games => {
            // Four tiles, the first lit.
            for (i, (x, y)) in [(-11.0, -9.0), (-1.0, -9.0), (-11.0, 1.0), (-1.0, 1.0)].into_iter().enumerate() {
                p.rect_filled(Rect::from_min_size(at(x, y), vec2(8.0, 8.0)), CornerRadius::same(2), if i == 0 { ORANGE } else { ink });
            }
        }
        Item::Vip => {
            // A gem: gold, edged in the icon's color.
            let gem = vec![at(-7.2, -8.5), at(3.6, -8.5), at(7.5, -3.1), at(-1.7, 9.6), at(-11.1, -3.1)];
            p.add(Shape::convex_polygon(gem, col::GOLD2, Stroke::new(1.0f32, ink)));
        }
        Item::Leaderboard => {
            // A podium, its middle the highest, a star over it: three steps 6¾ wide, 1 apart.
            // (The quarters show only where a step's edge falls between pixels: in a named button.)
            for (x0, x1, y0) in [(-13.0, -6.25, 0.0), (-5.25, 1.5, -3.0), (2.5, 9.25, 3.0)] {
                p.rect_filled(rect(x0, y0, x1, 10.0), CornerRadius::same(1), ink);
            }
            icons::star(p, Rect::from_center_size(at(-1.875, -7.42), vec2(7.5, 7.5)), ink, true);
        }
        Item::Profile => {
            // A head, and shoulders: half an oval.
            p.circle_filled(at(-1.8, -4.0), 4.3, ink);
            let shoulders: Vec<Pos2> = (0..=20)
                .map(|i| {
                    let a = std::f32::consts::PI * (1.0 + i as f32 / 20.0);
                    at(-1.8 + 8.25 * a.cos(), 10.3 + 7.9 * a.sin())
                })
                .collect();
            p.add(Shape::convex_polygon(shoulders, ink, Stroke::NONE));
        }
        Item::Staff => icons::star(p, Rect::from_center_size(at(-0.5, 0.7), vec2(22.0, 22.0)), ink, true),
        Item::Cms => {
            // A gear: a ring with eight teeth.
            let g = at(-0.5, 0.0);
            p.circle_stroke(g, 6.3, Stroke::new(2.6f32, ink));
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let d = vec2(a.cos(), a.sin());
                p.line_segment([g + d * 7.0, g + d * 9.3], Stroke::new(3.0f32, ink));
            }
        }
        // (0.16.32: Lux's star, in its own colours whatever the others are.)
        Item::Store => super::store::star(p, at(-2.5, 0.0), if ink == LIT { 12.0 } else { 11.0 }),
        // (0.16.29: a small A and a big one)
        Item::Split => super::split::panes(p, Rect::from_center_size(at(-1.0, 0.0), vec2(20.0, 16.0)), 4, false, ink),
        Item::Size => super::size::letters(p, Rect::from_center_size(at(-1.0, 0.0), vec2(24.0, 20.0)), ink),
        Item::Keys => {
            // A keyboard: its edge, two rows of four keys (the first gold), the space bar.
            p.rect_stroke(rect(-11.2, -6.2, 7.2, 6.2), CornerRadius::same(3), Stroke::new(1.6f32, ink), egui::StrokeKind::Middle);
            let key = ink.gamma_multiply(0.925);
            for row in 0..2 {
                for i in 0..4 {
                    let r = Rect::from_min_size(at(-9.0 + 4.0 * i as f32, -4.0 + 3.0 * row as f32), vec2(2.0, 2.0));
                    p.rect_filled(r, CornerRadius::ZERO, if row == 0 && i == 0 { col::GOLD2 } else { key });
                }
            }
            p.rect_filled(rect(-7.0, 3.0, 3.0, 5.0), CornerRadius::ZERO, key);
        }
        Item::Fairness => {
            // A padlock: its body, the shackle over it.
            p.rect_filled(rect(-8.75, -1.0, 4.75, 8.0), CornerRadius::same(1), ink);
            let pts: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let a = std::f32::consts::PI * (1.0 + i as f32 / 16.0);
                    at(-2.0 + 4.15 * a.cos(), -1.0 + 4.15 * a.sin())
                })
                .collect();
            p.add(Shape::line(pts, Stroke::new(2.5f32, ink)));
        }
    }
}
