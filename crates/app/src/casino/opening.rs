//! A chest or a pack out of the store being opened (0.16.32): the house's lights go down, the chest shakes, bursts, and what was in it flies out and lies face
//! down; then it's turned over one by one, the rarest last, each taking its time as it's rarer. A click goes on to the next moment, so nobody has to wait for any
//! of it. Lux that's come has a smaller moment of its own.
//!
//! What was in it is known before the lid moves (it came with the server's answer, and this Pyr has opened it again itself to check): the show's how it's told.

use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, Mesh, Painter, Pos2, Rect, Sense, Shape, pos2, vec2};
use pyr_engine::clip::Scene;
use pyr_engine::poker_sfx::Cue;
use pyr_engine::state::ServerView;
use pyr_poker::net::ToServer;
use pyr_poker::progress;
use pyr_poker::store::{Finish, Good, LUX, OF_A_KIND, Purse, Rarity, StoreView, Thing};

use super::store::{CRYSTAL, ICE, VIOLET, amount, dress, finish_light, look_shown, price_button, star, tint};
use super::{album, chips_text, col, look, mix, radial, sharp};
use crate::app::PyrApp;
use crate::poker::looks;
use crate::theme;

/// How far into its film a chest bursts, and a pack tears.
const CHEST: f32 = 2.0;
const PACK: f32 = 1.8;
/// How long after that the last of what's in it has come down, for each thing more; and how long it takes one to fly.
const FLIES: f32 = 0.62;
const AFTER: f32 = 0.10;
/// How long one takes to turn over.
const TURNS: f32 = 0.34;

/// The films, by the name of the picture each begins as.
fn film(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "store-chest0" => include_bytes!("../../assets/casino/store-chest0.mp4"),
        "store-chest1" => include_bytes!("../../assets/casino/store-chest1.mp4"),
        "store-chest2" => include_bytes!("../../assets/casino/store-chest2.mp4"),
        "store-pack0" => include_bytes!("../../assets/casino/store-pack0.mp4"),
        "store-pack1" => include_bytes!("../../assets/casino/store-pack1.mp4"),
        "store-pack2" => include_bytes!("../../assets/casino/store-pack2.mp4"),
        "store-star" => include_bytes!("../../assets/casino/store-lux.mp4"),
        _ => return None,
    })
}

/// When everything happens, in seconds from when it begins.
#[derive(Clone, Debug, PartialEq)]
struct Plan {
    /// The lid's open; each thing's down; each is turned over (they're in this order already); and it's all been seen.
    burst: f32,
    down: Vec<f32>,
    turned: Vec<f32>,
    over: f32,
}

/// How long one's held back before it's turned over: its own light comes up behind it, and the rarer it is the longer that takes.
fn held(r: Rarity) -> f32 {
    match r {
        Rarity::Common => 0.10,
        Rarity::Rare => 0.35,
        Rarity::Epic => 0.75,
        Rarity::Legendary => 1.35,
    }
}

impl Plan {
    fn new(g: Good, things: &[Rarity]) -> Plan {
        let burst = match g {
            Good::Pack(_) => PACK,
            Good::Lux(_) => 0.35,
            _ => CHEST,
        };
        let down: Vec<f32> = (0..things.len()).map(|i| burst + 0.15 + AFTER * i as f32 + FLIES).collect();
        let mut at = down.last().copied().unwrap_or(burst) + 0.15;
        let mut turned = Vec::with_capacity(things.len());
        for r in things {
            at += held(*r);
            turned.push(at);
            at += TURNS + 0.10;
        }
        let over = if things.is_empty() { burst + 0.9 } else { at + 0.15 };
        Plan { burst, down, turned, over }
    }

    /// The next moment a click goes on to, from `t`.
    fn next(&self, t: f32) -> f32 {
        let last = self.down.last().copied().unwrap_or(self.burst);
        [self.burst, last].into_iter().chain(self.turned.iter().map(|t| t + TURNS)).chain([self.over]).find(|m| *m > t + 0.02).unwrap_or(self.over)
    }

    /// What's heard, and when.
    fn sounds(&self, g: Good, things: &[Rarity]) -> Vec<(f32, Cue)> {
        let mut all = match g {
            Good::Lux(_) => vec![(0.0, Cue::StoreLux)],
            Good::Pack(_) => vec![(0.0, Cue::StorePack), (self.burst, Cue::StoreTorn)],
            _ => vec![(0.0, Cue::StoreChest), (self.burst, Cue::StoreLid)],
        };
        all.extend(self.down.iter().map(|t| (*t, Cue::Card)));
        for (t, r) in self.turned.iter().zip(things) {
            all.push((*t, Cue::StoreShown(*r as u8)));
        }
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all
    }
}

/// One of them, being opened.
pub struct Stage {
    good: Good,
    up: Instant,
    /// What was in it, the rarest last, each with whether it's the first I have of it. (None: it hasn't come yet.)
    things: Option<Vec<(Thing, bool)>>,
    fair: Result<(), String>,
    before: Purse,
    film: Option<Scene>,
    tried: bool,
    plan: Plan,
    /// How far into it it is, how far its sounds have been played, and how long it's waited for the film to get going.
    t: f32,
    heard: Option<f32>,
    waited: f32,
    /// How long it's been asked for, while it hasn't come.
    pub waited_for: Duration,
}

/// "Another" is there this long before it can be pressed: whoever's clicking on through what was in this one doesn't mean to buy the next.
const DEAF: f32 = 0.75;
/// And one that hasn't come can be left after this long; it says why it's taking so long after that.
const LEAVE: Duration = Duration::from_secs(2);
const LONG: Duration = Duration::from_secs(9);

impl Stage {
    pub fn new(good: Good, before: Purse) -> Stage {
        Stage { good, up: Instant::now(), things: None, fair: Ok(()), before, film: None, tried: false, plan: Plan::new(good, &[]), t: 0.0, heard: None, waited: 0.0, waited_for: Duration::ZERO }
    }

    /// What's in it has come: the show can begin.
    pub fn has_come(&mut self, things: Vec<Thing>, fair: Result<(), String>) {
        let mut seen: Vec<(&str, Finish)> = Vec::new();
        let mut all: Vec<(Thing, bool)> = Vec::new();
        for t in &things {
            let new = match t {
                Thing::Card { who, finish } => {
                    let first = self.before.cards_of(who)[*finish as usize] == 0 && !seen.contains(&(who.as_str(), *finish));
                    seen.push((who, *finish));
                    first
                }
                Thing::Look { back, .. } => *back == 0,
                Thing::Chips(_) => false,
            };
            all.push((t.clone(), new));
        }
        all.sort_by_key(|(t, new)| (t.rarity(), matches!(t, Thing::Look { .. }), *new));
        let rare: Vec<Rarity> = all.iter().map(|t| t.0.rarity()).collect();
        self.plan = Plan::new(self.good, &rare);
        // (Its long sounds made beforehand, not in the frame they're for.)
        let mut long: Vec<Cue> = self.plan.sounds(self.good, &rare).into_iter().map(|(_, c)| c).filter(|c| !matches!(c, Cue::Card)).collect();
        long.dedup();
        pyr_engine::poker_sfx::soon(long);
        (self.things, self.fair) = (Some(all), fair);
    }

    /// The Lux that came back for looks I had, as long as those haven't been turned over.
    pub fn unseen_lux(&self) -> u64 {
        let Some(all) = &self.things else { return 0 };
        if let Good::Lux(i) = self.good {
            return if self.t < self.plan.burst { LUX[i].1 } else { 0 };
        }
        all.iter().zip(&self.plan.turned).filter(|(_, at)| self.t < **at).map(|((t, _), _)| if let Thing::Look { back, .. } = t { *back } else { 0 }).sum()
    }

    fn over(&self) -> bool {
        self.things.is_some() && self.t >= self.plan.over
    }
}

/// Where it all goes on the page: the chest before it's opened, and after; and where each of `n` things lies.
fn places(page: Rect, n: usize, tall: bool) -> (Rect, Rect, Vec<Rect>) {
    let shape = if tall { 0.75 } else { 1.0 };
    let high = (page.height() * if tall { 0.80 } else { 0.86 }).min(page.width() * 0.62 / shape).min(780.0);
    let before = Rect::from_center_size(page.center() - vec2(0.0, page.height() * 0.02), vec2(high * shape, high));
    let small = high * 0.60;
    let after = Rect::from_center_size(pos2(page.center().x, page.bottom() - small * 0.40), vec2(small * shape, small));
    let gap = 18.0f32.min(page.width() * 0.016);
    let n1 = n.max(1) as f32;
    // (As big as there's room for: they're what it's all about.)
    let w = 236.0f32.min((page.width() - 40.0 - (n1 - 1.0) * gap) / n1).min(page.height() * 0.46 / album::SHAPE);
    let (from, y) = (page.center().x - (n1 * w + (n1 - 1.0) * gap) / 2.0, page.top() + page.height() * 0.385 - w * album::SHAPE / 2.0);
    let them = (0..n).map(|i| Rect::from_min_size(pos2(from + i as f32 * (w + gap), y), vec2(w, w * album::SHAPE))).collect();
    (before, after, them)
}

fn sm(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A picture that's light on black, `r` big, `k` bright, its edges fading into the black it's on: a film's light goes to its very edge.
pub(super) fn on_black(p: &Painter, tex: egui::TextureId, r: Rect, k: f32) {
    const N: u32 = 24;
    let mut m = Mesh::with_texture(tex);
    for j in 0..=N {
        for i in 0..=N {
            let (u, v) = (i as f32 / N as f32, j as f32 / N as f32);
            let edge = |x: f32| sm(x.min(1.0 - x) / 0.10);
            let l = (255.0 * k.clamp(0.0, 1.0) * edge(u) * edge(v)) as u8;
            // (Added to the black there is: what's black in it is nothing at all.)
            m.vertices.push(egui::epaint::Vertex { pos: r.min + vec2(u, v) * r.size(), uv: pos2(u, v), color: Color32::from_rgba_premultiplied(l, l, l, 0) });
            if i < N && j < N {
                let a = j * (N + 1) + i;
                m.indices.extend([a, a + 1, a + N + 1, a + 1, a + N + 2, a + N + 1]);
            }
        }
    }
    p.add(Shape::mesh(m));
}

/// Light streaming out from `at` as far as `long`, turning slowly: two rounds of shafts, one against the other, each soft at its edges and gone before its end,
/// so that where they cross they brighten and nothing of them has a line to it.
fn beams(p: &Painter, at: Pos2, long: f32, c: Color32, t: f32, a: f32) {
    if a <= 0.01 {
        return;
    }
    // (How far out, and how bright its middle is there.)
    const ALONG: [(f32, f32); 6] = [(0.02, 0.0), (0.10, 0.75), (0.22, 1.0), (0.42, 0.62), (0.70, 0.22), (1.0, 0.0)];
    // (And across it: a hill, not a roof.)
    const ACROSS: [(f32, f32); 7] = [(-1.0, 0.0), (-0.66, 0.16), (-0.33, 0.66), (0.0, 1.0), (0.33, 0.66), (0.66, 0.16), (1.0, 0.0)];
    let mut m = Mesh::default();
    for (n, turns, seed) in [(11u32, 0.055f32, 5u32), (8, -0.038, 211)] {
        for i in 0..n {
            let h = looks::hash(i * 13 + seed);
            let g = looks::hash(i * 29 + seed + 3);
            let dir = t * turns + (i as f32 + 0.7 * h) / n as f32 * std::f32::consts::TAU;
            let wide = 0.10 + 0.12 * g;
            // (Each brightens and dims in its own time.)
            let k = 0.17 * a * (0.55 + 0.45 * h) * (0.75 + 0.25 * (t * (0.5 + 0.6 * g) + 6.0 * h).sin());
            let b = m.vertices.len() as u32;
            let far = long * (0.72 + 0.28 * g);
            for (d, bright) in ALONG {
                for (turn, hill) in ACROSS {
                    let (y, x) = (dir + turn * wide).sin_cos();
                    m.colored_vertex(at + vec2(x, y) * far * d, looks::added(c, k * bright * hill));
                }
            }
            let w = ACROSS.len() as u32;
            for j in 0..ALONG.len() as u32 - 1 {
                for i in 0..w - 1 {
                    let q = b + j * w + i;
                    m.add_triangle(q, q + 1, q + w);
                    m.add_triangle(q + 1, q + w + 1, q + w);
                }
            }
        }
    }
    p.add(Shape::mesh(m));
    // (What they come out of.)
    radial(p, at, long * 0.42, looks::added(c, 0.20 * a), Color32::TRANSPARENT);
}

impl PyrApp {
    /// What's being opened, over the whole of the casino's page.
    pub(super) fn opening_stage(&mut self, ctx: &egui::Context, s: &ServerView, v: &Arc<StoreView>, whole: Rect) {
        let Some(mut st) = self.poker.casino.store.stage.take() else { return };
        let (art, colour, _) = dress(st.good);
        let lux = if let Good::Lux(i) = st.good { Some(LUX[i].1) } else { None };
        let art = if lux.is_some() { "store-star" } else { art };
        if !st.tried && st.things.is_some() {
            st.tried = true;
            if self.ui.anim_on {
                st.film = film(art).and_then(|f| self.engine.play_scene_once(f).inspect_err(|e| tracing::info!("{art} isn't played here: {}", e.words())).ok());
            }
        }
        // On: with the film, while that's getting to the burst (it begins a moment after it's asked for); by itself where there's none.
        let dt = ctx.input(|i| i.stable_dt.min(0.1));
        if st.things.is_some() {
            // (And not begun before its first picture's there: its sound's all of a piece, and was half a second ahead of the lid.)
            let film = st.film.as_ref().filter(|f| !f.failed());
            let lags = film.is_some_and(|f| st.t < st.plan.burst && f.at().is_none_or(|at| st.t + dt > at as f32 + 0.10));
            if lags && st.waited < 2.5 {
                st.waited += dt;
            } else {
                st.t += dt;
            }
        }
        let (mut again, mut shut) = (false, false);
        let who = self.worn_by(s);
        egui::Area::new(look::own(ctx, "store-stage")).order(egui::Order::Foreground).fixed_pos(whole.min).constrain(false).show(ctx, |ui| {
            ui.set_clip_rect(whole);
            let page = ui.allocate_rect(whole, Sense::click());
            let p = ui.painter().clone();
            let come = sm(st.up.elapsed().as_secs_f32() / 0.28);
            p.rect_filled(whole, 0, Color32::from_black_alpha((255.0 * come) as u8));
            let (t, clock) = (st.t, ui.input(|i| i.time) as f32);
            let n = st.things.as_ref().map_or(0, Vec::len);
            let (before, after, them) = places(whole, n, matches!(st.good, Good::Pack(_)));
            let since = t - st.plan.burst;
            // How far the chest's gone down to make room: it does as they come out of it.
            let gone = if lux.is_some() { 0.0 } else { sm((since - 0.35) / 0.75) };
            let at = Rect::from_min_max(before.min + (after.min - before.min) * gone, before.max + (after.max - before.max) * gone);
            let opened = sm(since / 0.10);
            // The best that's been seen so far: the light there is behind it all is its.
            let shown = |i: usize| t >= st.plan.turned.get(i).copied().unwrap_or(f32::MAX) + TURNS * 0.5;
            let the_best = st.things.iter().flatten().enumerate().filter(|(i, _)| shown(*i)).map(|(_, (t, _))| t).max_by_key(|t| t.rarity()).filter(|t| t.rarity() > Rarity::Common);
            let (best, light) = (the_best.map(Thing::rarity), the_best.map_or(colour, lit_by));
            let heart = if gone > 0.0 { before.center() + (pos2(whole.center().x, whole.top() + whole.height() * 0.40) - before.center()) * gone } else { before.center() };
            beams(&p, heart, whole.width().max(whole.height()) * 0.62, light, clock, opened * if best >= Some(Rarity::Epic) { 1.0 } else { 0.62 });
            // The chest: its picture, and its film over that as soon as there's one. (It trembles as it's about to go.)
            let near = if since < 0.0 { sm((t - 0.25) / st.plan.burst) } else { 0.0 };
            let shake = vec2((clock * 61.0).sin(), (clock * 47.0).cos()) * 2.6 * near * near * if st.film.is_some() { 0.35 } else { 1.0 };
            let r = at.translate(shake);
            let dim = come * (1.0 - 0.50 * gone);
            let film = st.film.as_ref().filter(|f| f.look()).map(|f| (f.key, f.at().unwrap_or(0.0) as f32));
            let film = film.and_then(|(k, at)| self.texture(k).map(|(id, _)| (id, at)));
            let over = film.map_or(0.0, |(_, at)| (at / 0.12).clamp(0.0, 1.0));
            if over < 1.0 && lux.is_none() {
                if let Some((tex, _)) = sharp::tex(&p, art, (0, 1), before, (0.5, 0.5)) {
                    // (With no film it's lit from in it, and gone in that light: there's no picture of it open.)
                    let k = 1.0 - 0.85 * opened;
                    on_black(&p, tex.id(), r, dim * (1.0 - over) * k);
                }
            }
            if let Some((id, _)) = film {
                on_black(&p, id, r, dim * over);
            }
            radial(&p, r.center() + vec2(0.0, r.height() * 0.06), r.width() * 0.75, looks::added(colour, (0.10 + 0.26 * near + 0.22 * opened * (1.0 - 0.6 * gone)) * come), Color32::TRANSPARENT);
            // The burst.
            if (0.0..0.55).contains(&since) {
                let k = 1.0 - since / 0.55;
                radial(&p, before.center(), before.width() * (0.7 + 1.6 * (1.0 - k)), looks::added(mix(colour, Color32::WHITE, 0.6), 0.95 * k * k), Color32::TRANSPARENT);
            }
            looks::sparks(&p, Rect::from_center_size(whole.center(), vec2(whole.width() * 0.8, whole.height())), light, 26, clock, opened * 0.9);
            if let Some(n) = lux {
                self.lux_came(&p, whole, before, n, since, clock);
            }
            // What it is, over what was in it; and the dark at the page's foot, for the words there.
            if let Some(of) = st.good.opened()
                && let k = sm((since - 0.5) / 0.6)
                && k > 0.0
            {
                let q = p.with_clip_rect(whole);
                let size = (whole.width() * 0.034).clamp(24.0, 44.0);
                let y = (them.first().map_or(whole.top() + 60.0, |r| r.top()) + whole.top()) / 2.0;
                let mut faded = q.clone();
                faded.multiply_opacity(k);
                look::metal(&faded, pos2(whole.center().x, y), Align2::CENTER_CENTER, &of.name.to_uppercase(), theme::display_font("anton", size), dress(st.good).2, 0.8, look::gleam(clock as f64, 5.0, 0.0));
                look::fill(&q, Rect::from_min_max(pos2(whole.left(), whole.bottom() - 190.0), whole.max), 0.0, 1, |_, y| Color32::from_black_alpha((225.0 * k * sm(y * 1.3)) as u8));
            }
            // What was in it.
            if let Some(all) = &st.things {
                let from = before.center() + vec2(0.0, before.height() * 0.04);
                for (i, ((thing, new), place)) in all.iter().zip(&them).enumerate() {
                    let left = st.plan.down[i] - FLIES;
                    let k = (t - left) / FLIES;
                    if k <= 0.0 {
                        continue;
                    }
                    let fly = super::ease_out(k.min(1.0));
                    // (Up and over: out of the chest, small, to where it lies.)
                    let c = from + (place.center() - from) * fly - vec2(0.0, (fly * std::f32::consts::PI).sin() * whole.height() * 0.10);
                    let big = 0.18 + 0.82 * fly;
                    let turned = st.plan.turned[i];
                    let over = ((t - turned) / TURNS).clamp(0.0, 1.0);
                    let rare = thing.rarity();
                    // Held back: its light comes up behind it, and it trembles.
                    let wait = if over > 0.0 { 1.0 } else { sm(1.0 - (turned - t) / held(rare).max(0.01)) * if t > turned - held(rare) { 1.0 } else { 0.0 } };
                    let lit = if rare == Rarity::Common { 0.25 * wait } else { wait };
                    let shake = if over == 0.0 && rare >= Rarity::Epic { vec2((clock * 53.0).sin(), (clock * 67.0).cos()) * 2.2 * wait } else { vec2(0.0, 0.0) };
                    let pop = 1.0 + 0.10 * (over * std::f32::consts::PI).sin();
                    let thin = (over * std::f32::consts::PI).cos().abs().max(0.02);
                    let r = Rect::from_center_size(c + shake, vec2(place.width() * big * pop * thin, place.height() * big * pop));
                    if rare >= Rarity::Epic && over > 0.5 {
                        beams(&p, r.center(), r.height() * 1.15, lit_by(thing), clock * 2.4, 0.9 * sm((over - 0.5) * 2.0));
                    }
                    if over < 0.5 {
                        // (Turning, a card's as narrow as it looks from the side: what's on it is squeezed with it.)
                        turning(&p, r, place.width() * big * pop, |q, r| album::back(q, r, lit_by(thing), lit, clock));
                    } else {
                        if rare > Rarity::Common {
                            p.add(egui::epaint::RectShape::filled(r.expand(4.0), egui::CornerRadius::same(16), lit_by(thing).gamma_multiply(0.55)).with_blur_width(34.0));
                        }
                        turning(&p, r, place.width() * big * pop, |q, r| face(q, r, thing, who, clock));
                        if over >= 1.0 {
                            self.under(ui, s, v, r, thing, *new, t - turned - TURNS);
                        }
                    }
                }
            }
            // It's all been seen: another, or done.
            if st.over() {
                let k = sm((t - st.plan.over) / 0.3);
                ui.set_opacity(k);
                let y = whole.bottom() - 34.0 - 30.0;
                let done = if lux.is_none() {
                    let n = super::store::in_lux(v, st.good);
                    let b = Rect::from_center_size(pos2(whole.center().x - 104.0, y), vec2(240.0, 50.0));
                    again = price_button(ui, b, "again", "Another", n).clicked() && t - st.plan.over > DEAF;
                    Rect::from_center_size(pos2(whole.center().x + 136.0, y), vec2(200.0, 50.0))
                } else {
                    Rect::from_center_size(pos2(whole.center().x, y), vec2(200.0, 50.0))
                };
                shut = look::dark_button(ui, done, "done", "Done", 17.0).clicked();
                if lux.is_none() {
                    let (words, ink) = match &st.fair {
                        Ok(()) => ("Fair: your Pyr opened it again from both seeds, and found the same".to_string(), look::QUIET),
                        Err(e) => (format!("Something's wrong with this one: {e}"), Color32::from_rgb(255, 120, 108)),
                    };
                    ui.painter().text(pos2(whole.center().x, whole.bottom() - 19.0), Align2::CENTER_CENTER, words, theme::font(14.0), ink);
                }
            } else if st.things.is_some() && t > 0.6 {
                p.text(pos2(whole.center().x, whole.bottom() - 26.0), Align2::CENTER_CENTER, "Click to go on", theme::font(15.0), look::QUIET);
            } else if st.things.is_none() && st.waited_for > LONG {
                let g = p.layout("The server hasn't answered yet. It's asked till it does, and what you've paid for is kept: click to leave this, and it's here again when it's come.".into(), theme::font(15.0), look::QUIET, (whole.width() - 60.0).min(560.0));
                p.galley(pos2(whole.center().x - g.size().x / 2.0, whole.bottom() - 26.0 - g.size().y), g, look::QUIET);
            }
            // A click, Space or Enter: on to the next of it; Escape, out of it when it's over.
            // (Not one that's for something else: a dialog of Pyr's over it, or what's being written.)
            let (go, out) = if super::keys::elsewhere(ctx) {
                (false, false)
            } else {
                ui.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, egui::Key::Space) | i.consume_key(egui::Modifiers::NONE, egui::Key::Enter), i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)))
            };
            if st.things.is_none() {
                shut |= st.waited_for > LEAVE && (page.clicked() || out);
            } else if st.over() {
                shut |= out || go;
            } else if page.clicked() || go || out {
                // (Its film with it, if the lid was still shut.)
                if st.t < st.plan.burst
                    && let Some(f) = &st.film
                {
                    f.go(st.plan.burst as f64);
                }
                st.t = st.plan.next(st.t);
            }
            // (Every frame while it's being opened; then as the rest of the casino, or not at all with nothing to move.)
            if st.things.is_some() && st.t < st.plan.over + DEAF + 0.3 || st.up.elapsed() < Duration::from_millis(400) {
                ctx.request_repaint();
            } else if self.ui.anim_on {
                ctx.request_repaint_after(super::pace::PACE);
            } else if st.things.is_none() {
                ctx.request_repaint_after(Duration::from_millis(400));
            }
        });
        // Its sounds, each as its moment comes.
        if st.things.is_some() && st.t > 0.0 {
            let rare: Vec<Rarity> = st.things.iter().flatten().map(|t| t.0.rarity()).collect();
            let from = st.heard.unwrap_or(-1.0);
            for (_, cue) in st.plan.sounds(st.good, &rare).into_iter().filter(|(at, _)| *at > from && *at <= st.t) {
                self.poker.casino.sound_in(0.0, cue, 0.0, 0.9);
            }
            st.heard = Some(st.t);
        }
        let good = st.good;
        if shut {
            self.poker.casino.store.stage_shut(Instant::now());
        } else {
            self.poker.casino.store.stage = Some(st);
        }
        if again {
            self.poker.casino.store.stage = None;
            self.have(s, v, good);
        }
    }

    /// Lux that's come: the star turning, and how much, counting up.
    fn lux_came(&mut self, p: &Painter, whole: Rect, at: Rect, n: u64, since: f32, clock: f32) {
        let k = super::ease_out((since / 0.8).clamp(0.0, 1.0));
        if since < 0.0 {
            star(p, at.center(), at.height() * 0.10 * sm(1.0 + since / 0.35));
            return;
        }
        let y = whole.center().y + at.height() * 0.30;
        look::metal(p, pos2(whole.center().x, y), Align2::CENTER_CENTER, &format!("+{}", chips_text((n as f32 * k) as u64)), theme::display_font("anton", 64.0), &CRYSTAL, 1.0, look::gleam(clock as f64, 3.0, 0.0));
        p.text(pos2(whole.center().x, y + 52.0), Align2::CENTER_CENTER, "LUX", theme::display_font("bebas", 30.0), mix(VIOLET, Color32::WHITE, 0.5));
        looks::sparks(p, Rect::from_center_size(at.center(), at.size() * 0.9), ICE, 18, clock * 1.6, k);
    }

    /// Under one that's been turned over: what it is, and what there is to do with it.
    #[allow(clippy::too_many_arguments)]
    fn under(&mut self, ui: &mut egui::Ui, s: &ServerView, v: &StoreView, r: Rect, thing: &Thing, new: bool, t: f32) {
        let k = sm(t / 0.25);
        let p = ui.painter().clone();
        let mid = r.center().x;
        let y = r.bottom() + 18.0;
        let rare = thing.rarity();
        let ink = mix(lit_by(thing), Color32::WHITE, 0.40).gamma_multiply(k);
        if new {
            look::tag(&p, r.left_top() + vec2(9.0, 9.0), "NEW", Color32::from_rgb(206, 48, 40).gamma_multiply(k), Color32::WHITE.gamma_multiply(k));
        }
        match thing {
            Thing::Chips(_) => {}
            Thing::Card { who, finish } => {
                let (title, more) = of_a_card(*finish, v.purse.cards_of(who)[*finish as usize], new);
                p.text(pos2(mid, y), Align2::CENTER_CENTER, title, theme::bold_font(16.0), ink);
                if let Some(more) = more {
                    let g = super::lobby::fitted(&p, &more, theme::font(14.0), look::QUIET, r.width() + 10.0, 1);
                    p.galley(pos2(mid - g.size().x / 2.0, y + 21.0 - g.size().y / 2.0), g, look::QUIET.gamma_multiply(k));
                }
            }
            Thing::Look { id, back } => {
                p.text(pos2(mid, y), Align2::CENTER_CENTER, rare.name(), theme::bold_font(16.0), ink);
                let row = Rect::from_center_size(pos2(mid, y + 27.0), vec2(r.width().min(150.0), 32.0));
                if *back > 0 {
                    p.text(row.center() - vec2(0.0, 6.0), Align2::CENTER_CENTER, "You had it:", theme::font(13.0), look::QUIET.gamma_multiply(k));
                    let at = amount(&p, row.center() + vec2(-14.0, 13.0), Align2::CENTER_CENTER, *back, 15.0, ICE.gamma_multiply(k));
                    p.text(pos2(at.right() + 6.0, at.center().y), Align2::LEFT_CENTER, "back", theme::font(13.0), look::QUIET.gamma_multiply(k));
                } else if let Some(c) = progress::cosmetic(id) {
                    let on = s.poker.me.as_ref().is_some_and(|m| super::pages::wearing(m, c.kind) == c.id);
                    if on {
                        p.text(row.center(), Align2::CENTER_CENTER, super::store::put_on(c.kind).1, theme::font(14.0), col::WIN.gamma_multiply(k));
                    } else if look::dark_button(ui, row, ("wear", c.id), super::store::put_on(c.kind).0, 14.5).clicked() {
                        self.engine.poker(&s.key, ToServer::Equip { id: c.id.into() });
                        self.poker.casino.sound_in(0.0, Cue::WinSmall, 0.0, 0.5);
                    }
                }
            }
        }
    }
}

/// What's said under a card that's come, so finished, of which I've `n` now: how it's finished, and how far it is to a finer one.
fn of_a_card(finish: Finish, n: u32, new: bool) -> (&'static str, Option<String>) {
    let title = match (finish, new) {
        (Finish::Plain, true) => "In your album",
        (f, _) => f.name(),
    };
    let more = finish.next().filter(|_| n > 1).map(|next| {
        if n >= OF_A_KIND { format!("Four of a kind: make it {}", next.name()) } else { format!("{n} of {OF_A_KIND} for {}", next.name()) }
    });
    (title, more)
}

/// The light something's shown in: a card's by its finish, a look's by how seldom it is.
fn lit_by(thing: &Thing) -> Color32 {
    if let Thing::Card { finish, .. } = thing { finish_light(*finish) } else { tint(thing.rarity()) }
}

/// `what` drawn as it would be `wide`, squeezed into `r`: a card seen from the side as it's turned over.
fn turning(p: &Painter, r: Rect, wide: f32, what: impl FnOnce(&Painter, Rect)) {
    if r.width() >= wide * 0.995 {
        return what(p, r);
    }
    let own = Rect::from_center_size(r.center(), vec2(wide, r.height()));
    // (Its shapes are made as they would be from in front, then brought in to its middle.)
    let first = p.add(Shape::Noop);
    what(p, own);
    let last = p.add(Shape::Noop);
    let k = r.width() / wide;
    let mid = r.center().x;
    p.ctx().graphics_mut(|g| {
        let l = g.entry(p.layer_id());
        for i in first.0 + 1..last.0 {
            l.mutate_shape(egui::layers::ShapeIdx(i), |s| {
                squeeze(&mut s.shape, mid, k);
                // (And what it's seen through: somebody's elbows stuck out of their card's window as it turned.)
                (s.clip_rect.min.x, s.clip_rect.max.x) = (mid + (s.clip_rect.min.x - mid) * k, mid + (s.clip_rect.max.x - mid) * k);
            });
        }
    });
}

/// Everything of a shape `k` as far from `mid`, across.
fn squeeze(s: &mut Shape, mid: f32, k: f32) {
    let x = |v: f32| mid + (v - mid) * k;
    match s {
        Shape::Vec(all) => all.iter_mut().for_each(|s| squeeze(s, mid, k)),
        Shape::Mesh(m) => Arc::make_mut(m).vertices.iter_mut().for_each(|v| v.pos.x = x(v.pos.x)),
        Shape::Path(q) => q.points.iter_mut().for_each(|q| q.x = x(q.x)),
        Shape::LineSegment { points, .. } => points.iter_mut().for_each(|q| q.x = x(q.x)),
        Shape::Rect(r) => (r.rect.min.x, r.rect.max.x) = (x(r.rect.min.x), x(r.rect.max.x)),
        Shape::Circle(c) => {
            *s = Shape::ellipse_filled(pos2(x(c.center.x), c.center.y), vec2(c.radius * k, c.radius), c.fill);
        }
        Shape::Ellipse(e) => {
            e.center.x = x(e.center.x);
            e.radius.x *= k;
        }
        Shape::Text(t) => {
            // (Words can't be squeezed: they're there from halfway over, when there's room for them.)
            t.pos.x = x(t.pos.x);
            t.opacity_factor *= ((k - 0.55) / 0.45).clamp(0.0, 1.0);
        }
        _ => {}
    }
}

/// What it is, face up.
fn face(p: &Painter, r: Rect, thing: &Thing, me: &'static pyr_poker::avatars::Avatar, t: f32) {
    let k = r.width() / 150.0;
    if let Thing::Card { who, finish } = thing {
        match album::whose(who) {
            Some(a) => album::card(p, r, a, *finish, t, 0.0),
            None => album::back(p, r, VIOLET, 0.0, t),
        }
        return;
    }
    let colour = tint(thing.rarity());
    look::shadow(p, r, 11.0 * k, 0.85);
    look::fill(p, r, 11.0 * k, 1, |_, y| mix(mix(colour, Color32::BLACK, 0.62), Color32::from_rgb(16, 10, 14), y));
    let win = Rect::from_min_max(r.min + vec2(7.0, 7.0) * k, pos2(r.right() - 7.0 * k, r.top() + r.height() * 0.70));
    match thing {
        Thing::Chips(n) => {
            look::fill(p, win, 7.0 * k, 1, |_, _| Color32::BLACK);
            let art = if *n < 60_000 { "store-chips0" } else if *n < 300_000 { "store-chips1" } else { "store-chips2" };
            let q = p.with_clip_rect(win.intersect(p.clip_rect()));
            sharp::draw(&q, art, (0, 1), Rect::from_center_size(win.center(), vec2(win.width(), win.width())), (0.5, 0.5), 0.0, Color32::WHITE);
            radial(&q, win.center_bottom(), win.width() * 0.7, looks::added(col::GOLD, 0.20), Color32::TRANSPARENT);
            look::metal(p, pos2(r.center().x, r.bottom() - 40.0 * k), Align2::CENTER_CENTER, &chips_text(*n), theme::display_font("anton", 25.0 * k), &look::GOLD, 0.6, look::gleam(t as f64, 5.0, 0.0));
            p.text(pos2(r.center().x, r.bottom() - 16.0 * k), Align2::CENTER_CENTER, "chips", theme::font(14.0 * k), look::QUIET);
        }
        Thing::Look { id, .. } => {
            look::fill(p, win, 7.0 * k, 8, |x, y| {
                let d = ((x - 0.5).powi(2) * 1.4 + (y - 0.6).powi(2)).sqrt() * 1.7;
                mix(mix(colour, Color32::BLACK, 0.62), Color32::from_rgb(8, 5, 8), d.min(1.0))
            });
            look_shown(&p.with_clip_rect(win.shrink(1.0).intersect(p.clip_rect())), win.shrink(2.0), id, me, 1.0, t);
            let c = progress::cosmetic(id);
            let name = super::lobby::fitted(p, c.map_or("A look", |c| c.name), theme::bold_font(16.0 * k), look::SAID, r.width() - 12.0 * k, 2);
            p.galley(pos2(r.center().x - name.size().x / 2.0, (win.bottom() + r.bottom()) / 2.0 - name.size().y / 2.0), name, look::SAID);
        }
        Thing::Card { .. } => {}
    }
    look::rim(p, r, 11.0 * k, 2.0, |_, out, _| mix(mix(colour, Color32::BLACK, 0.4), mix(colour, Color32::WHITE, 0.55), 0.5 - 0.5 * out.y));
}

#[cfg(test)]
mod tests {
    use super::*;
    use pyr_poker::store::{CHESTS, PACKS, open as unpack, seed};

    fn rares(of: &[Thing]) -> Vec<Rarity> {
        let mut all: Vec<Rarity> = of.iter().map(Thing::rarity).collect();
        all.sort();
        all
    }

    /// Everything's in its turn, whatever was in it: nothing's turned over before it's down, or before the one before it has been; it's all over in a time
    /// anybody'd sit through; and clicking gets there in as many clicks as there are things, and two.
    #[test]
    fn everything_comes_in_its_turn() {
        for g in (0..CHESTS.len()).map(Good::Chest).chain((0..PACKS.len()).map(Good::Pack)) {
            for n in 0..300u64 {
                let things = unpack(g.opened().unwrap(), seed(&pyr_poker::fair::seed_from(n), &pyr_poker::fair::seed_from(n + 1), n));
                let rare = rares(&things);
                let plan = Plan::new(g, &rare);
                assert!(plan.down.iter().all(|d| *d > plan.burst + 0.5));
                let last = plan.down.last().unwrap();
                assert!(plan.turned[0] > *last && plan.turned.windows(2).all(|w| w[1] >= w[0] + TURNS), "{plan:?}");
                assert!(plan.over > plan.turned.last().unwrap() + TURNS && plan.over < 13.0, "{} s", plan.over);
                let (mut t, mut clicks) = (0.0, 0);
                while t < plan.over {
                    let to = plan.next(t);
                    assert!(to > t);
                    (t, clicks) = (to, clicks + 1);
                }
                assert!(clicks <= things.len() + 3, "{clicks} clicks for {}", things.len());
                // Heard: the opening, each of them coming down, each of them turned over.
                assert_eq!(plan.sounds(g, &rare).len(), if matches!(g, Good::Lux(_)) { 1 } else { 2 } + 2 * things.len());
            }
        }
    }

    /// The rarest is the last of them, and takes the longest; what comes back for a look I had isn't told till it's been turned over.
    #[test]
    fn the_best_is_kept_for_last() {
        let mut st = Stage::new(Good::Chest(2), Purse::default());
        let things = vec![Thing::Look { id: "fire_whitegold".into(), back: 720 }, Thing::Chips(5), Thing::Card { who: "granite".into(), finish: Finish::Gold }, Thing::Card { who: "granite".into(), finish: Finish::Gold }];
        st.has_come(things, Ok(()));
        let all = st.things.clone().unwrap();
        assert_eq!(all.last().unwrap().0.rarity(), Rarity::Legendary);
        assert!(matches!(all[0].0, Thing::Chips(5)));
        // (Two of the same card: only the first of them's new.)
        assert_eq!(all.iter().filter(|(t, new)| matches!(t, Thing::Card { .. }) && *new).count(), 1);
        assert!(held(Rarity::Legendary) > held(Rarity::Epic) && held(Rarity::Epic) > held(Rarity::Rare));
        assert_eq!(st.unseen_lux(), 720);
        st.t = st.plan.over;
        assert_eq!((st.unseen_lux(), st.over()), (0, true));
    }

    /// On every page it's ever drawn on, a quarter of a small window to a whole big screen: what was in it is all on it, side by side, over the chest.
    #[test]
    fn theres_room_for_all_of_it() {
        for (w, h) in [(560.0, 420.0), (641.0, 485.0), (1_040.0, 742.0), (1_600.0, 1_000.0), (2_560.0, 1_400.0), (700.0, 1_300.0)] {
            let page = Rect::from_min_size(pos2(40.0, 60.0), vec2(w, h));
            for n in 1..=5 {
                for tall in [false, true] {
                    let (before, after, them) = places(page, n, tall);
                    assert!(page.contains_rect(before), "{w} by {h}: {before:?}");
                    assert!(after.height() < before.height() && after.center().y > before.center().y);
                    assert_eq!(them.len(), n);
                    assert!(them.iter().all(|r| page.shrink(8.0).contains_rect(*r) && r.width() > 70.0), "{w} by {h}, {n}: {them:?}");
                    assert!(them.windows(2).all(|p| p[0].right() < p[1].left()));
                    // (Room under them for what each is, and the buttons.)
                    assert!(page.bottom() - them[0].bottom() > 100.0, "{w} by {h}: {}", page.bottom() - them[0].bottom());
                }
            }
        }
    }

    /// What's under a card says what it's good for: how it's finished, and how many more make a finer one. (Nothing's finer than gold.)
    #[test]
    fn whats_said_under_a_card() {
        assert_eq!(of_a_card(Finish::Plain, 1, true), ("In your album", None));
        assert_eq!(of_a_card(Finish::Plain, 3, false), ("Plain", Some("3 of 4 for Foil".into())));
        assert_eq!(of_a_card(Finish::Foil, 6, false), ("Foil", Some("Four of a kind: make it Gold".into())));
        assert_eq!(of_a_card(Finish::Gold, 5, false), ("Gold", None));
    }

    /// Each has its film, and its picture.
    #[test]
    fn each_has_its_film() {
        for g in (0..3).map(Good::Chest).chain((0..3).map(Good::Pack)) {
            assert!(film(dress(g).0).is_some_and(|f| f.len() > 50_000 && &f[4..8] == b"ftyp"));
        }
        assert!(film("store-star").is_some() && film("store-chips0").is_none());
    }
}
