//! A page of Pyr's drawn pieces, to check them by eye (development only: `PYR_DEV_GALLERY=cards`
//! opens it instead of Pyr; `classic`: the classic faces). Every card face in two colors and in
//! four, at the sizes they're drawn at; every back; my back standing in for an empty one; cards
//! turning over.

use eframe::egui::{self, Color32, Rect, RichText, pos2, vec2};
use pyr_poker::cards::Card;

use crate::poker::cards;

pub fn run(which: String) -> eframe::Result<()> {
    let options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1560.0, 1000.0]).with_title("Pyr gallery"), ..Default::default() };
    eframe::run_native(
        "Pyr gallery",
        options,
        Box::new(move |cc| {
            crate::theme::install(&cc.egui_ctx);
            Ok(Box::new(Gallery { which }))
        }),
    )
}

struct Gallery {
    which: String,
}

impl eframe::App for Gallery {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        crate::casino::look::move_light(ctx, ctx.content_rect());
        // (`win`: a big win of 300 times, over and over; `win@6,1200` held there, of twelve hundred.)
        if let Some(at) = self.which.strip_prefix("win") {
            use crate::casino::{Celebration, bigwin};
            let clock = ctx.input(|i| i.time) as f32;
            let mut parts = at.trim_start_matches('@').split(',').map(|v| v.parse::<f32>().ok());
            let (t, m) = (parts.next().flatten().unwrap_or(clock % 16.0), parts.next().flatten().unwrap_or(300.0) as u64);
            let cel = Celebration { amount: 250 * m, since: std::time::Instant::now(), plan: bigwin::Plan::new(m * 100, false), skipped: None, slot: true, heard: 0.0, closing: None };
            egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::from_rgb(0x2a, 0x14, 0x30))).show(ctx, |ui| bigwin::draw(ui.painter(), ctx, ui.max_rect(), &cel, t, clock));
            ctx.request_repaint();
            return;
        }
        // (`letters`: what's been won, as it's said at every table and every game.)
        if self.which == "letters" {
            use crate::casino::glow_text;
            let rgb = Color32::from_rgb;
            let (white, gold, black) = (Color32::WHITE, crate::casino::col::GOLD2, Color32::from_black_alpha(160));
            egui::CentralPanel::default().frame(egui::Frame::new().fill(rgb(0x12, 0x40, 0x2c))).show(ctx, |ui| {
                let p = ui.painter().clone();
                let all = [
                    ("BANKER WINS 7", white, rgb(0xd0, 0x30, 0x30)), ("PLAYER WINS 9", white, rgb(0x30, 0x70, 0xe0)), ("TIE", white, rgb(0x30, 0xb0, 0x60)), ("SEVEN OUT", gold, black),
                    ("17", white, black), ("+1,250", gold, rgb(0xff, 0x7a, 0x1a)), ("A BLAZE: +5,000", gold, rgb(0xff, 0x6a, 0x1a)), ("SUPER TOTAL 12,500", gold, rgb(0x90, 0x40, 0xe0)),
                    ("NATURAL", rgb(0x6a, 0xe8, 0x8a), black), ("LOST", rgb(0xe0, 0x5a, 0x4a), black), ("8.40\u{d7}", rgb(0x6a, 0xa8, 0xff), rgb(0x6a, 0xa8, 0xff)), ("BOARD 48,000", gold, black),
                    ("GONZ WINS!", gold, rgb(0xff, 0x7a, 0x1a)), ("Nobody threw an ember this time", white, black), ("CRYSTAL", rgb(0xd0, 0x90, 0xff), rgb(0xa0, 0x40, 0xff)), ("\u{d7}25", rgb(0xff, 0x7a, 0x4a), black),
                ];
                for (i, (text, colour, glow)) in all.iter().enumerate() {
                    let at = pos2(60.0 + 480.0 * (i % 3) as f32, 70.0 + 150.0 * (i / 3) as f32);
                    glow_text(&p, at, egui::Align2::LEFT_CENTER, text, crate::theme::bold_font(40.0), *colour, *glow);
                    glow_text(&p, at + vec2(0.0, 54.0), egui::Align2::LEFT_CENTER, text, crate::theme::bold_font(20.0), *colour, *glow);
                    glow_text(&p, at + vec2(230.0, 54.0), egui::Align2::LEFT_CENTER, text, crate::theme::bold_font(20.0), colour.gamma_multiply(0.4), glow.gamma_multiply(0.4));
                }
            });
            return;
        }
        // (`emotes`: all of them, as they are in the menu, on the bar, and over a seat, four at a time.)
        if self.which == "emotes" {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::from_rgb(0x10, 0x3e, 0x30))).show(ctx, crate::casino::emotes::gallery);
            ctx.request_repaint();
            return;
        }
        // (`menus`: what drops down from the casino's buttons, a few of them open.)
        if self.which == "menus" {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::from_rgb(0x14, 0x4a, 0x30))).show(ctx, crate::casino::menus::gallery);
            ctx.request_repaint();
            return;
        }
        // (`boom`: its bang, over and over; `boom@0.4` held there.)
        if let Some(at) = self.which.strip_prefix("boom") {
            let clock = ctx.input(|i| i.time) as f32;
            let t = at.trim_start_matches('@').parse().unwrap_or(clock % 4.0);
            egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::from_rgb(0x14, 0x4a, 0x30))).show(ctx, |ui| {
                let area = ui.max_rect();
                let (c, a) = (area.center(), area.width() * 0.38);
                crate::poker::bomb::scorch(ui.painter(), c, a, a * 0.5);
                crate::poker::bomb::boom(ui.painter(), area, c, a, t);
            });
            ctx.request_repaint();
            return;
        }
        // (`wheel`: the Bomb Pot's, over and over; `wheel@7.1,40` held there, on forty times.)
        if let Some(at) = self.which.strip_prefix("wheel") {
            use crate::poker::bomb::Wheel;
            let clock = ctx.input(|i| i.time) as f32;
            let mut parts = at.trim_start_matches('@').split(',').map(|v| v.parse::<f32>().ok());
            let (t, m) = (parts.next().flatten().unwrap_or(clock % 10.0), parts.next().flatten().unwrap_or(8.0) as u32);
            egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::from_rgb(0x14, 0x4a, 0x30))).show(ctx, |ui| {
                Wheel { multiplier: m, spun_ms: 12_345, buy_in: 1_000, prize: 1_000 * u64::from(m), window: 9.0 }.draw(ui.painter(), ui.max_rect(), t, clock, 1.0 / 60.0);
            });
            ctx.request_repaint();
            return;
        }
        // (`level`, `tier`: the moment a level's reached, over and over; `level@2.1` held there.)
        if let Some((name, at)) = Some(self.which.split_once('@').unwrap_or((&self.which, ""))).filter(|w| matches!(w.0, "level" | "tier")) {
            use crate::casino::{levels::Burst, rise};
            let (tier, clock) = (name == "tier", ctx.input(|i| i.time) as f32);
            let whole = if tier { rise::TIER } else { rise::LEVEL };
            let mut parts = at.split(',');
            let t = parts.next().and_then(|v| v.parse().ok()).unwrap_or(clock % (whole + 0.6));
            let level = parts.next().and_then(|v| v.parse().ok()).unwrap_or(if tier { 40 } else { 13 });
            let b = Burst { level, tier_up: tier, chips: pyr_poker::levels::pays(level), since: std::time::Instant::now(), heard: true };
            egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::from_rgb(0x2a, 0x18, 0x1a))).show(ctx, |ui| {
                let (p, area) = (ui.painter().clone(), ui.max_rect());
                if tier { rise::tier_up(&p, area, &b, t, clock) } else { rise::level_up(&p, area, &b, t, clock) }
            });
            ctx.request_repaint();
            return;
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::from_rgb(0x14, 0x5c, 0x3a)).inner_margin(16)).show(ctx, |ui| cards_page(ui, cards::Faces::from_kept(&self.which)));
        // (Pictures arrive a moment after they're asked for; and the light moves.)
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }
}

fn label(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).strong().size(14.0).color(Color32::WHITE));
}

fn cards_page(ui: &mut egui::Ui, faces: cards::Faces) {
    // My back is Jade here: the empty backs below must come out green.
    cards::set_mine("back_jade", false, faces);
    let p = ui.painter().clone();
    let row = |ui: &mut egui::Ui, w: f32, cards: &[(u8, u8)], four: bool| {
        let h = w * 1.4;
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h + 8.0), egui::Sense::hover());
        for (i, &(rank, suit)) in cards.iter().enumerate() {
            let c = Rect::from_min_size(pos2(r.left() + i as f32 * (w + 8.0), r.top()), vec2(w, h));
            cards::face(&p, c, Card::new(rank, suit), four, false);
        }
    };
    label(ui, "On the board (105), one of each house and a number of each");
    row(ui, 105.0, &[(12, 3), (11, 2), (10, 1), (9, 0), (8, 3), (7, 2), (6, 1), (5, 0), (4, 3), (0, 2)], false);
    label(ui, "Every card, two colors (72 wide)");
    for suit in [3u8, 2, 1, 0] {
        let all: Vec<(u8, u8)> = (0..13).map(|r| (r, suit)).collect();
        row(ui, 72.0, &all, false);
    }
    label(ui, "Four colors, at my hand's size (96), and the court cards and aces");
    row(ui, 96.0, &[(9, 0), (10, 1), (11, 2), (12, 3), (12, 2), (12, 0), (8, 1), (6, 0), (2, 1), (12, 1)], true);
    label(ui, "Small: shown at a seat (40), and a hand's history (31)");
    let small: Vec<(u8, u8)> = vec![(12, 3), (11, 2), (8, 1), (0, 0), (9, 2), (5, 3)];
    row(ui, 40.0, &small, false);
    row(ui, 31.0, &small, true);
    label(ui, "Backs: Ember, Midnight, Jade, Gilded, Inferno, Aurora; then empty (mine: Jade); then turning over");
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 140.0), egui::Sense::hover());
    let mut x = r.left();
    for d in ["back_ember", "back_midnight", "back_jade", "back_gold", "back_inferno", "back_aurora", "back_crown", "back_prism", "back_phoenix", ""] {
        cards::back(&p, Rect::from_min_size(pos2(x, r.top()), vec2(96.0, 134.0)), d);
        x += 104.0;
    }
    for k in [0.15f32, 0.35, 0.65, 0.85] {
        let w = (1.0 - 2.0 * k).abs().max(0.04) * 96.0;
        let c = Rect::from_center_size(pos2(x + 48.0, r.top() + 67.0), vec2(w, 134.0));
        if k < 0.5 {
            cards::back(&p, c, "back_ember");
        } else {
            cards::face(&p, c, Card::new(11, 2), false, false);
        }
        x += 104.0;
    }
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), egui::Sense::hover());
    let mut x = r.left();
    for d in ["back_ember", "back_midnight", "back_jade", "back_gold", "back_inferno", "back_aurora", "back_crown", "back_prism", "back_phoenix", ""] {
        cards::back(&p, Rect::from_min_size(pos2(x, r.top()), vec2(32.0, 45.0)), d);
        x += 40.0;
    }
}
