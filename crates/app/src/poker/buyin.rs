//! Buying in (0.16.29). Blue, Dec 25, of 0.16.28's Sit down: "I don't like this sitdown menu, make it look much better". It was a box with a slider in it.
//!
//! It's the seat as it'll be now: whoever I play as at the rail, the casino's lamps behind them, and the chips I'm putting down in front of them, a pile
//! that grows as I drag. Adding chips to the ones I have there is the same window.

use eframe::egui::{self, Align2, Color32, Rect, Sense, pos2, vec2};
use pyr_engine::poker::TableLive;
use pyr_engine::poker_sfx::Cue;
use pyr_engine::state::ServerView;
use pyr_poker::avatars::Avatar;
use pyr_poker::net::ToServer;

use super::cards::{chips_short, chips_text};
use super::cast::{self, One};
use crate::app::PyrApp;
use crate::casino::{chips, col, look, pics};
use crate::theme;

/// How wide the window is, and how high the seat at the top of it (less in a low window).
const WIDE: f32 = 640.0;
const SCENE: f32 = 300.0;
/// The rail across it, this wide.
const RAIL_WIDE: f32 = 28.0;
/// A chip's half.
const CHIP: f32 = 18.5;
/// As many as go on one stack.
const HIGH: u8 = 13;
/// Where the stacks go, from the middle of whoever's there, in the order they're begun.
const SPOTS: [(f32, f32); 10] = [(88.0, 29.0), (-110.0, 0.0), (111.0, 0.0), (-151.0, 6.0), (152.0, 6.0), (-87.0, 28.0), (-129.0, 33.0), (130.0, 33.0), (-44.0, 34.0), (45.0, 34.0)];

/// The chips that go down for a buy-in, in their order: what each is, and which stack it goes on. (For so many chips, as many of these as come to it are up:
/// more only ever go on, and fewer only ever come off. They're of two kinds between the least and the most, some fifty of them, on the least's own.)
fn pile(lo: u64, hi: u64) -> Vec<(u64, u8)> {
    let v = chips::VALUES;
    let each = (hi.saturating_sub(lo) as f64 / 48.0).max(1.0);
    let big = v.iter().position(|x| *x as f64 >= each).unwrap_or(v.len() - 1);
    let (b, s) = (v[big], v[big.saturating_sub(1)]);
    // (So many of the small ones to each of the big.)
    let to_one = if b > s { ((b as f64 - each) / (each - s as f64).max(0.01)).clamp(0.0, 8.0) } else { 0.0 };
    let (mut out, mut stacks): (Vec<(u64, u8)>, Vec<(u64, u8)>) = Default::default();
    let mut put = |out: &mut Vec<(u64, u8)>, value: u64| {
        let on = match stacks.iter().rposition(|x| x.0 == value) {
            Some(i) if stacks[i].1 < HIGH => i,
            _ => {
                stacks.push((value, 0));
                stacks.len() - 1
            }
        };
        stacks[on].1 += 1;
        out.push((value, on as u8));
    };
    // The least's own: more than half of it in the biggest there are (the first stack, by itself in front), and so on down.
    let mut left = lo;
    for (value, most, tenths) in [(v.get(big + 1).copied().unwrap_or(b), 3, 7), (b, 8, 6), (s, HIGH as u64, 10)] {
        for _ in 0..(left * tenths / 10 / value).min(most) {
            put(&mut out, value);
            left -= value;
        }
    }
    let (mut sum, mut owed) = (lo - left, 0.0);
    while sum < hi && out.len() < 130 {
        owed += 1.0 / (1.0 + to_one);
        let value = if owed >= 1.0 { b } else { s };
        owed = owed.fract();
        put(&mut out, value);
        sum += value;
    }
    out
}

/// How many of them are up for `amount`.
fn up_to(pile: &[(u64, u8)], amount: u64) -> usize {
    let mut sum = 0;
    pile.iter().take_while(|c| { sum += c.0; sum <= amount }).count()
}

/// `to`, counted to from what it was in a moment, `step` at a time. (Each of the casino's pages by itself: egui has one list of what's on its way for all of
/// them, and two of these windows open at once stood at something between the two amounts.)
fn counted(ctx: &egui::Context, id: egui::Id, to: u64, step: u64) -> u64 {
    let id = id.with(ctx.viewport_id());
    let (at, step) = (ctx.animate_value_with_time(id, to as f32, 0.16) as f64, step.max(1));
    if (at - to as f64).abs() < step as f64 { to } else { (at / step as f64).round() as u64 * step }
}

/// What so many big blinds are called.
fn depth(blinds: u64) -> &'static str {
    match blinds {
        0..60 => "Short stack",
        60..=140 => "Full stack",
        _ => "Deep stack",
    }
}

/// How far the rail's top is from the foot of a scene `high` high.
fn rail_up(high: f32) -> f32 {
    (high / 3.0).clamp(64.0, 100.0)
}

/// What's being put down, in the scene's `place`, over the rail and beside whoever's there: how much of it, and a line or two under that (one, where there's
/// no room for two). Where the first of them is.
fn how_much(p: &egui::Painter, place: Rect, much: &str, line: String, under: String, t: f64) -> Rect {
    let top = place.top() + 80.0;
    let room = place.bottom() - rail_up(place.height()) - 6.0 - top;
    let k = (room / 114.0).clamp(0.52, 1.0);
    let (x, y) = (place.left() + 24.5, top + (0.5 * room - 8.0 * k).max(24.0 * k) - 12.0 * k);
    look::metal(p, pos2(x, y), Align2::LEFT_CENTER, much, theme::display_font("anton", (54.0 * k).round()), &look::GOLD, 0.6, look::gleam(t, 6.0, 0.0));
    let first = p.text(pos2(x, y + 40.0 * k + 4.0), Align2::LEFT_CENTER, line, theme::bold_font(16.0), look::SAID);
    if k > 0.8 {
        p.text(pos2(x, y + 62.0 * k + 5.0), Align2::LEFT_CENTER, under, theme::font(15.0), look::QUIET);
    }
    first
}

impl PyrApp {
    /// My seat, as it'll be: `mine` at the rail (nobody chosen yet: some of who there is to be; a server from before there was anyone: my own picture), and
    /// `up` of the chips of `pile` before them.
    fn my_place(&mut self, ui: &mut egui::Ui, s: &ServerView, r: Rect, mine: Option<Option<&'static Avatar>>, pile: &[(u64, u8)], up: usize) {
        let ctx = ui.ctx().clone();
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        let cx = r.left() + r.width() * 0.69;
        let rail = r.bottom() - rail_up(r.height());
        let tall = (rail - r.top() - 24.0).clamp(60.0, 178.0);
        // The hall behind them, its fire at their back, going dark to the sides (and where the words are).
        let w = 2.0 * (cx - r.left()).max(r.right() - cx);
        let whole = Rect::from_min_size(pos2(cx - w / 2.0, rail + 6.0 - w * 0.5625 * 0.62), vec2(w, w * 0.5625));
        let fades = |far: f32, over: f32| { let k = (far / over).clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) };
        let hall = Rect::from_min_max(r.min, pos2(r.right(), rail + 0.5 * RAIL_WIDE));
        pics::lit(&p, &ctx, "hall", whole, hall, 1000, |u, v| {
            let (x, y) = (u * hall.width(), v * hall.height());
            let near = (-((r.left() + x - cx) / (0.30 * r.width())).powi(2)).exp();
            let g = (40.0 + 150.0 * near) as u8;
            Color32::from_rgb(g, (g as f32 * 0.95) as u8, (g as f32 * 0.90) as u8).gamma_multiply(fades(x, 60.0) * fades(r.width() - x, 44.0) * fades(y, 40.0))
        });
        // Whoever's there.
        let edge = pos2(cx, rail + 5.0);
        let person = Rect::from_min_max(pos2(cx - 74.0, rail - tall), pos2(cx + 74.0, rail - 2.0));
        match mine {
            Some(Some(me)) => {
                let hit = ui.interact(person, ui.id().with("me"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                cast::standing(&p, me, edge, tall, 0.0, 7);
                if hit.on_hover_text(format!("{}\nClick to look at them from head to toe", me.line)).clicked() {
                    self.poker.cast.one = Some(One::new(me, None));
                }
            }
            Some(None) => {
                // (Another three each day.)
                let day = (pyr_proto::now_ms().max(0) as u64 / 86_400_000) as usize;
                let who = cast::some_of(s.poker.cast.everybody(), 3, |i| day * 7 + i * 23);
                for (i, dx) in [(1, -87.0), (2, 92.0)] {
                    let Some(who) = who.get(i) else { continue };
                    cast::standing_in(&p, who, edge + vec2(dx, 0.0), tall * 0.84, 0.0, 11 * i as u32, Color32::from_gray(118));
                }
                cast::standing(&p, who[0], edge, tall * 0.96, 0.0, 3);
            }
            None => {
                let at = pos2(cx, rail - 44.0);
                let me = s.me.as_ref();
                let (id, name) = me.map_or((String::new(), String::new()), |m| (m.user_id.clone(), m.name.clone()));
                let face = self.face(&ctx, s, &id);
                look::ring(&p, at, 56.0, 5.0, col::GOLD);
                crate::app::avatar(&p, at, 52.0, &id, &name, false, theme::SIDE(), face);
            }
        }
        // The rail, and the cloth before it.
        if let Some(super::felt::Cloth { tex, .. }) = &self.poker.cloth {
            super::felt::ledge(&p, Rect::from_min_max(pos2(r.left(), rail), r.max), cx, RAIL_WIDE, tex);
        }
        // The chips: put down one after another as the window opens, and as many more as I choose.
        let id = egui::Id::new("buying in").with(ctx.viewport_id());
        let since = look::up_for(&ctx, id.with("up"));
        let come = fades(since - 0.10, 0.45);
        if come < 1.0 {
            ctx.request_repaint();
        }
        let n = ctx.animate_value_with_time(id.with("chips"), up as f32, 0.20) * come;
        let (whole, part) = (n as usize, n.fract());
        let mut spots: Vec<(usize, &(f32, f32))> = SPOTS.iter().enumerate().collect();
        spots.sort_by(|a, b| a.1.1.total_cmp(&b.1.1));
        for (k, (dx, dy)) in spots {
            let at = pos2(cx + dx, rail + RAIL_WIDE + 13.0 + dy);
            let on: Vec<u64> = pile.iter().take(whole).filter(|c| c.1 as usize == k).map(|c| c.0).collect();
            chips::stack(&p, at, CHIP, &on, chips::STEP, "");
            if let Some(next) = pile.get(whole).filter(|c| part > 0.02 && c.1 as usize == k) {
                chips::landing(&p, at, CHIP, next.0, on.len(), part);
            }
        }
        // (They're heard: a click now and then, not one for each.)
        let now = ctx.input(|i| i.time);
        let was: (usize, f64) = ctx.data(|d| d.get_temp(id.with("heard"))).unwrap_or((0, 0.0));
        if since < 0.02 {
            ctx.data_mut(|d| d.insert_temp(id.with("heard"), (0usize, now)));
        } else if whole != was.0 && now - was.1 > 0.12 {
            ctx.data_mut(|d| d.insert_temp(id.with("heard"), (whole, now)));
            self.poker.casino.sound_in(0.0, Cue::Chips, 0.2, 0.32);
        }
        // Who they are, on a plate on the rail, and the way to be somebody else.
        if let Some(mine) = mine {
            if since > 0.6 {
                cast::everybody_ready(&ctx);
            }
            let (words, gold) = match mine {
                Some(me) => (format!("{}  ›", me.name), false),
                None => ("Who will you be?".to_string(), true),
            };
            let wide = p.layout_no_wrap(words.clone(), theme::bold_font(15.0), Color32::WHITE).size().x + if gold { 44.0 } else { 34.0 };
            let at = Rect::from_center_size(pos2(cx, rail + RAIL_WIDE / 2.0 + 1.0), vec2(wide, if gold { 36.0 } else { 31.0 }));
            let resp = if gold { look::gold_button(ui, at, "who", &words, 15.0) } else { look::dark_button(ui, at, "who", &words, 15.0) };
            if resp.on_hover_text(format!("{} people to play as, each with a story", s.poker.cast.everybody().len())).clicked() {
                self.poker.cast.all = true;
            }
        }
    }

    /// A free seat pressed: how many chips to sit down with.
    pub(super) fn sit_window(&mut self, ctx: &egui::Context, page: Rect, s: &ServerView, t: &TableLive) {
        let v = &t.view;
        // (Asked at another table, and left open there: that's not the one being looked at.)
        self.poker.buy_in = self.poker.buy_in.filter(|b| b.0 == v.id);
        let Some((table, seat, mut much)) = self.poker.buy_in else { return };
        let bank = s.poker.me.as_ref().map_or(0, |m| m.chips);
        let bb = v.rules.big_blind.max(1);
        // (A tournament's table takes any stack: its most is a quarter of u64's, so this saturates.)
        let (lo, hi) = (bb.saturating_mul(v.buy_in.min_bb), bb.saturating_mul(v.buy_in.max_bb));
        let mine = self.plays_as(s);
        let picking = self.poker.cast.one.is_some() || self.poker.cast.all;
        let top = hi.min(bank);
        let enough = top >= lo;
        if enough {
            much = much.clamp(lo, top);
        }
        let all = pile(lo, hi);
        let under = if enough { 198.0 } else { 92.0 };
        let scene = SCENE.min(page.height() - 16.0 - under).max(170.0);
        let (mut sit, mut daily) = (false, false);
        let about = format!("{} · {}", v.name, v.rules.name());
        let open = look::window_whole(ctx, page, "sit-down", vec2(WIDE, scene + under), "TAKE A SEAT", &about, 0.55, |ui, r| {
            let place = Rect::from_min_max(r.min + vec2(1.5, 1.5), pos2(r.right() - 1.5, r.top() + scene));
            self.my_place(ui, s, place, mine, &all, if enough { up_to(&all, much) } else { 0 });
            let p = ui.painter().clone();
            let x = r.left() + 26.0;
            if !enough {
                let y = r.top() + 118.0;
                let words = format!("This table takes {} chips or more", chips_text(lo));
                let g = crate::casino::lobby::fitted(&p, &words, theme::bold_font(17.0), col::TEXT, r.width() * 0.45, 2);
                let high = g.size().y;
                p.galley(pos2(x, y - 26.0), g, col::TEXT);
                p.text(pos2(x, y - 26.0 + high + 14.0), Align2::LEFT_CENTER, format!("You have {}", chips_text(bank)), theme::font(15.0), look::QUIET);
                // (Today's free chips, if they're still to be had, from right here: it sent me back to the lobby for them.)
                let ready = s.poker.me.as_ref().is_some_and(|m| m.daily_ready);
                let b = Rect::from_min_size(pos2(r.right() - 26.0 - 216.0, r.bottom() - 26.0 - 48.0), vec2(216.0, 48.0));
                let words = if ready { "Today's free chips are still to be had." } else { "There are more free chips tomorrow. Until then, find a table with smaller blinds." };
                let g = p.layout(words.into(), theme::font(15.5), look::SAID, if ready { b.left() - 16.0 - x } else { r.right() - 26.0 - x });
                p.galley(pos2(x, b.center().y - g.size().y / 2.0), g, look::SAID);
                daily = ready && look::gold_button(ui, b, "daily", "Take the daily chips", 16.5).clicked();
                return;
            }
            let said = counted(ui.ctx(), ui.id().with("much"), much, bb);
            let blinds = much / bb;
            let line = how_much(&p, place, &chips_text(said), format!("{blinds} big blinds  ·  {}", depth(blinds)), format!("of the {} you have", chips_text(bank)), ui.input(|i| i.time));
            let words = format!("The big blind is this table's smallest full bet: {} chips. Most people sit down with 100 of them. With fewer you're all in sooner; with more, there's more to win and to lose in a hand.", chips_text(bb));
            ui.interact(line.expand(4.0), ui.id().with("depth"), Sense::hover()).on_hover_text(words);
            // As many as I like, in whole big blinds.
            let y = r.top() + scene + 10.0;
            let span = (top - lo).max(1) as f32;
            let mut k = (much - lo) as f32 / span;
            if look::slider(ui, Rect::from_min_size(pos2(x + 12.0, y), vec2(r.width() - 76.0, 24.0)), "chips", &mut k) {
                much = (((lo as f32 + k * span) / bb as f32).round() as u64 * bb).clamp(lo, top);
            }
            // Or the least, the usual, the most.
            let usual = (100 * bb).clamp(lo, top);
            let row = Rect::from_min_size(pos2(x, y + 38.0), vec2(r.width() - 52.0, 54.0));
            let ways = [("Least", lo), ("Usual", usual), ("Most", top)];
            if let Some(i) = picks(ui, row, &ways.map(|(name, n)| (name.to_string(), chips_text(n), n == much, format!("{} big blinds", n / bb)))) {
                much = ways[i].1;
            }
            let b = Rect::from_min_max(pos2(x, r.bottom() - 26.0 - 56.0), r.max - vec2(26.0, 26.0));
            sit = look::gold_button(ui, b, "sit", &format!("Sit down with {}", chips_text(much)), 19.0).clicked() || (!picking && !ui.ctx().wants_keyboard_input() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
        });
        if daily {
            self.engine.poker(&s.key, ToServer::Daily);
        }
        if sit {
            self.engine.poker(&s.key, ToServer::Sit { table, seat, chips: much });
            self.poker.buy_in = None;
        } else {
            self.poker.buy_in = open.then_some((table, seat, much));
        }
    }

    /// Add chips (0.13.22), as 0.13.28's: the most this table allows less my stack (and what's waiting) to begin with, or 20, 50 or 100 big blinds, or as many
    /// as I like; in a hand they wait on my seat till it's over; and Auto top-up.
    pub(super) fn top_up_window(&mut self, ctx: &egui::Context, page: Rect, s: &ServerView, t: &TableLive) {
        let v = &t.view;
        let Some((table, much)) = self.poker.top_up else { return };
        let Some(seat) = v.my_seat.and_then(|m| v.seats[m].as_ref()).filter(|_| table == v.id && v.tourney.is_none()) else {
            self.poker.top_up = None;
            return;
        };
        let bank = s.poker.me.as_ref().map_or(0, |m| m.chips);
        let bb = v.rules.big_blind.max(1);
        let (lo, hi) = (bb.saturating_mul(v.buy_in.min_bb), bb.saturating_mul(v.buy_in.max_bb));
        let have = seat.stack + seat.pending;
        let can = hi.saturating_sub(have).min(bank);
        let in_hand = v.hand.is_some() && seat.in_hand;
        let mut much = if much == 0 { can } else { much.min(can) };
        let mine = self.plays_as(s);
        let all = pile(lo, hi);
        let auto_was = self.engine.auto_top_up();
        let mut auto = auto_was;
        let waits = if in_hand && can > 0 { 24.0 } else { 0.0 };
        let under = if can > 0 { 270.0 + waits } else { 150.0 };
        let scene = SCENE.min(page.height() - 16.0 - under).max(170.0);
        let mut add = false;
        let about = format!("{} at the table  ·  {} is the most here", chips_text(have), chips_text(hi));
        let open = look::window_whole(ctx, page, "add-chips", vec2(WIDE, scene + under), "ADD CHIPS", &about, 0.62, |ui, r| {
            let place = Rect::from_min_max(r.min + vec2(1.5, 1.5), pos2(r.right() - 1.5, r.top() + scene));
            self.my_place(ui, s, place, mine, &all, up_to(&all, have + much));
            let p = ui.painter().clone();
            let x = r.left() + 26.0;
            let foot = r.top() + scene;
            let last = Rect::from_min_max(pos2(x, r.bottom() - 26.0 - 62.0), r.max - vec2(26.0, 26.0));
            look::switch(ui, last, "auto-top-up", &mut auto, "Auto top-up", "Keeps your stack at the table's most, between hands");
            if can == 0 {
                let words = if have >= hi { "You have as many chips here as the table allows." } else { "You have no chips left to add: take the daily chips in the lobby." };
                p.galley(pos2(x, foot + 18.0), p.layout(words.into(), theme::font(15.5), look::SAID, r.width() - 52.0), look::SAID);
                return;
            }
            let said = counted(ui.ctx(), ui.id().with("much"), much, bb);
            let line = format!("makes {}  ·  {} big blinds", chips_text(have + much), (have + much) / bb);
            how_much(&p, place, &format!("+{}", chips_text(said)), line, format!("of the {} you have", chips_text(bank)), ui.input(|i| i.time));
            // As many as I like, in whole big blinds but for the last of them.
            let y = foot + 10.0;
            let mut k = much as f32 / can as f32;
            if look::slider(ui, Rect::from_min_size(pos2(x + 12.0, y), vec2(r.width() - 76.0, 24.0)), "add", &mut k) {
                much = if k >= 1.0 { can } else { ((k * can as f32 / bb as f32).round() as u64 * bb).clamp(bb.min(can), can) };
            }
            // Or so many blinds, or all the table takes.
            let mut ways: Vec<(String, u64)> = [20, 50, 100].into_iter().filter(|n| n * bb < can).map(|n| (format!("{n} blinds"), n * bb)).collect();
            ways.push((if can < hi - have { "All you have" } else { "To the most" }.to_string(), can));
            let row = Rect::from_min_size(pos2(x, y + 38.0), vec2(r.width() - 52.0, 54.0));
            let shown: Vec<_> = ways.iter().map(|(name, n)| (name.clone(), format!("+{}", if ways.len() > 3 { chips_short(*n) } else { chips_text(*n) }), *n == much, format!("{} chips", chips_text(*n)))).collect();
            if let Some(i) = picks(ui, row, &shown) {
                much = ways[i].1;
            }
            let b = Rect::from_min_size(pos2(x, row.bottom() + 12.0), vec2(r.width() - 52.0, 54.0));
            let words = if have + much >= hi { format!("Top up to {}", chips_text(hi)) } else { format!("Add {}", chips_text(much)) };
            add = look::gold_button(ui, b, "add", &words, 19.0).clicked() || (!ui.ctx().wants_keyboard_input() && !self.poker.cast.all && self.poker.cast.one.is_none() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
            if in_hand {
                p.text(pos2(r.center().x, b.bottom() + 14.0), Align2::CENTER_CENTER, "You're in a hand: they go on your stack when it's over", theme::font(14.5), look::QUIET);
            }
        });
        if auto != auto_was {
            self.engine.set_auto_top_up(auto);
            self.poker.auto_topped = None;
            self.casino_says(crate::casino::news::of_top_up(auto));
        }
        if add && much > 0 {
            self.engine.poker(&s.key, ToServer::TopUp { table, chips: much });
            self.poker.top_up = None;
        } else {
            self.poker.top_up = open.then_some((table, much));
        }
    }
}

/// A few amounts side by side over `r`: (what it's called, how much, whether it's the one, what's said of it). Which was picked.
fn picks(ui: &mut egui::Ui, r: Rect, all: &[(String, String, bool, String)]) -> Option<usize> {
    let gap = 10.0;
    let w = (r.width() - gap * (all.len() as f32 - 1.0)) / all.len() as f32;
    let mut out = None;
    for (i, (name, much, on, about)) in all.iter().enumerate() {
        let at = Rect::from_min_size(pos2(r.left() + i as f32 * (w + gap), r.top()), vec2(w, r.height()));
        if look::pick(ui, at, ("much", i), name, much, *on).on_hover_text(about).clicked() {
            out = Some(i);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// At every table there is, from the least to the most: more chips are more of them on the felt and fewer never are, they come to what's said (but for
    /// the next chip), there's a pile to see at the least and room for the most, and none of them hangs in the air.
    #[test]
    fn the_pile_grows_with_what_im_putting_down() {
        for bb in [2u64, 10, 20, 50, 100, 200, 500, 1_000, 2_000, 5_000, 10_000, 20_000, 50_000] {
            for (min, max) in [(40, 200), (20, 100), (50, 250)] {
                let (lo, hi) = (bb * min, bb * max);
                let all = pile(lo, hi);
                let mut was = 0;
                for much in (lo..=hi).step_by(bb as usize) {
                    let n = up_to(&all, much);
                    let sum: u64 = all[..n].iter().map(|c| c.0).sum();
                    assert!(n >= was, "{bb}: {much} has fewer than less has");
                    assert!(sum <= much && much - sum < all.get(n).map_or(bb.max(all[n - 1].0), |c| c.0), "{bb}: {much} shows {sum}");
                    was = n;
                }
                let least = up_to(&all, lo);
                assert!(least >= 5 && was >= least + 25 && was <= 110, "{bb}, {min} to {max}: {least} at the least, {was} at the most");
                let mut on = [0u8; 32];
                for (i, (_, k)) in all.iter().enumerate() {
                    on[*k as usize] += 1;
                    assert!(on[*k as usize] <= HIGH, "{bb}: stack {k} at chip {i}");
                }
                assert!(on.iter().filter(|n| **n > 0).count() <= SPOTS.len(), "{bb}, {min} to {max}: more stacks than there are places for: {on:?}");
            }
        }
    }

    /// The stacks stand beside each other, not in each other, and all of them on the cloth.
    #[test]
    fn the_stacks_have_room() {
        for (i, a) in SPOTS.iter().enumerate() {
            assert!(a.0.abs() + CHIP < WIDE * 0.31, "{i} is over the window's side");
            for b in &SPOTS[..i] {
                assert!((a.0 - b.0).abs() >= 2.0 * CHIP || (a.1 - b.1).abs() >= 1.3 * CHIP, "{a:?} {b:?}");
            }
        }
    }
}
