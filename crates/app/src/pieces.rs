//! What Pyr's wearing, piece by piece (Settings → Appearance, and Skins → Yours): each piece of
//! the skin on or off, or worn from another skin, and looks put together this way and kept.

use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, vec2};
use pyr_engine::config::{PieceChange, Settings, SkinMix};
use pyr_engine::state::AppState;
use pyr_proto::skin::Piece;

use crate::app::{Act, PyrApp};
use crate::meter::{self, Style};
use crate::{icons, settings, theme};

/// Buttons on a card stand out from it.
fn on_card(ui: &mut egui::Ui) {
    let hovered = theme::mix(theme::ELEV2(), theme::TEXT(), 0.08);
    let w = &mut ui.visuals_mut().widgets;
    (w.inactive.bg_fill, w.inactive.weak_bg_fill) = (theme::ELEV2(), theme::ELEV2());
    (w.hovered.bg_fill, w.hovered.weak_bg_fill) = (hovered, hovered);
}

/// What the skin in use is called.
fn name_of(app: &PyrApp, id: &str) -> String {
    if id.is_empty() {
        return "Campfire".into();
    }
    if let Some(set) = crate::cursor_sets::find(id) {
        return set.name.into();
    }
    app.plugins.skins.get(id).map(|s| s.name.clone()).unwrap_or_else(|| id.to_string())
}

/// "Aurora, with Pyr's own sounds, cursor from Nebula".
fn mix_words(m: &SkinMix, name: impl Fn(&str) -> String) -> String {
    let mut bits = Vec::new();
    for p in Piece::ALL {
        let Some(c) = m.changes.get(p.key()) else { continue };
        let what = p.name().to_lowercase();
        if c.off {
            bits.push(format!("Pyr's own {what}"));
        } else if let Some(set) = crate::cursor_sets::find(&c.from) {
            bits.push(format!("the {} {what}", set.name));
        } else if !c.from.is_empty() {
            bits.push(format!("{} from {}", what, name(&c.from)));
        }
    }
    let skin = name(&m.skin);
    if bits.is_empty() { skin } else { format!("{skin}, with {}", bits.join(", ")) }
}

/// The skins a mix is made of that aren't on this PC.
fn missing(m: &SkinMix, here: impl Fn(&str) -> bool) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in std::iter::once(&m.skin).chain(m.changes.values().filter(|c| !c.off).map(|c| &c.from)) {
        if !id.is_empty() && !here(id) && !out.contains(id) {
            out.push(id.clone());
        }
    }
    out
}

/// A row of the visualizer's menu: one as it moves, its name, and what it's like. Whether it was picked.
fn look_row(ui: &mut egui::Ui, worn: bool, name: &str, about: &str, draw: impl FnOnce(&egui::Painter, Rect)) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
    let paint = ui.painter();
    if resp.hovered() || worn {
        paint.rect_filled(r, theme::r(8), if resp.hovered() { theme::HOVER() } else { theme::HOVER().gamma_multiply(0.5) });
    }
    let screen = Rect::from_min_size(r.min + vec2(6.0, 6.0), vec2(78.0, 32.0));
    paint.rect_filled(screen, theme::r(6), theme::SIDE_DARK());
    draw(paint, screen.shrink2(vec2(7.0, 6.0)));
    let x = screen.right() + 12.0;
    let room = Some(r.right() - x - if worn { 34.0 } else { 8.0 });
    crate::emoji::paint_text(paint, egui::pos2(x, r.center().y - 8.0), egui::Align2::LEFT_CENTER, name, theme::bold_font(13.5), theme::TEXT(), room);
    crate::emoji::paint_text(paint, egui::pos2(x, r.center().y + 9.0), egui::Align2::LEFT_CENTER, about, theme::font(11.5), theme::MUTED(), room);
    if worn {
        icons::tick(paint, Rect::from_center_size(egui::pos2(r.right() - 18.0, r.center().y), vec2(14.0, 14.0)), theme::EMBER2());
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, worn, name));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

impl PyrApp {
    /// The card with the pieces, and what can be done with them together.
    pub(crate) fn pieces_card(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>) {
        let s = &st.settings;
        let skin = name_of(self, &s.skin);
        let changed = s.skin_changes.contains_key(&s.skin);
        let trying = self.looks.trying_name().is_some();
        egui::Frame::new().fill(theme::ELEV()).stroke(Stroke::new(1.0f32, theme::LINE())).corner_radius(12).inner_margin(egui::Margin::symmetric(14, 12)).show(ui, |ui| {
            on_card(ui);
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.set_min_height(30.0);
                ui.label(RichText::new(&skin).font(theme::bold_font(17.0)).color(theme::TEXT()));
                if changed {
                    ui.label(RichText::new("your way").size(13.0).color(theme::MUTED()));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if changed && !trying {
                        if ui.button("Save as my mix…").on_hover_text("Keep this look under a name, to come back to").clicked() {
                            self.ui.mix_name = Some(String::new());
                        }
                        if ui.button(format!("Reset to {skin}")).on_hover_text("Every piece as the skin has it").clicked() {
                            acts.push(Act::ResetPieces);
                        }
                    }
                });
            });
            settings::note(
                ui,
                if trying { "You're trying another skin, whole. Your pieces come back when you stop." } else { "Turn off any piece to have Pyr's own there, or swap it for another skin's." },
            );
            self.mix_name_row(ui, s, acts);
            ui.add_space(4.0);
            ui.add_enabled_ui(!trying, |ui| {
                for p in Piece::ALL {
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0f32, theme::LINE()));
                    self.piece_row(ui, p, s, &skin, acts);
                    if p == Piece::Cursor {
                        self.cursor_size_row(ui, s, acts);
                    }
                }
            });
        });
    }

    fn mix_name_row(&mut self, ui: &mut egui::Ui, s: &Settings, acts: &mut Vec<Act>) {
        let Some(mut name) = self.ui.mix_name.take() else { return };
        let mut open = true;
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let field = ui.add(egui::TextEdit::singleline(&mut name).hint_text("Name this look").char_limit(40).desired_width(220.0));
            if name.is_empty() && ui.memory(|m| m.focused().is_none()) {
                field.request_focus();
            }
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let trimmed = name.trim().to_string();
            let taken = s.skin_mixes.iter().any(|m| m.name == trimmed);
            let save = ui.add_enabled(!trimmed.is_empty(), theme::primary_button(if taken { "Replace" } else { "Save" })).clicked();
            if (save || enter) && !trimmed.is_empty() {
                acts.push(Act::KeepMix(trimmed));
                open = false;
            }
            if ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                open = false;
            }
        });
        if open {
            self.ui.mix_name = Some(name);
        }
    }

    fn piece_row(&mut self, ui: &mut egui::Ui, p: Piece, s: &Settings, skin: &str, acts: &mut Vec<Act>) {
        let change = s.piece(p);
        let own = self.plugins.skin_has(&s.skin, p);
        let borrowed = !change.from.is_empty();
        let has = own || borrowed;
        let my_pointer = p == Piece::Cursor && s.own_cursor;
        let voices = p == Piece::Visualizer;
        let quiet = voices && !s.voice_meters_on();
        let on = has && !change.off && !my_pointer && !quiet;
        let said = if quiet {
            "Off: voices don't show".to_string()
        } else if voices {
            // (Whose it is, and which look.)
            let look = Style::now(s).name();
            if change.off || !has { format!("{look}, Pyr's own") } else if borrowed { format!("{look}, from {}", name_of(self, &change.from)) } else { format!("{look}, {skin}'s") }
        } else if my_pointer {
            "Your own pointer, whatever the skin".to_string()
        } else if change.off || !has {
            "Pyr's own".to_string()
        } else if let Some(set) = crate::cursor_sets::find(&change.from) {
            set.name.to_string()
        } else if borrowed {
            format!("From {}", name_of(self, &change.from))
        } else {
            format!("{skin}'s")
        };
        ui.push_id(p.key(), |ui| {
            ui.horizontal(|ui| {
                ui.set_min_height(44.0);
                self.piece_picture(ui, p, s);
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.add_space(4.0);
                    ui.label(RichText::new(p.name()).font(theme::bold_font(14.5)).color(theme::TEXT()));
                    ui.label(RichText::new(said).size(12.5).color(if borrowed && on { theme::EMBER2() } else { theme::MUTED() }));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // (The room's kept where there's nothing to turn off, so the rows line up.)
                    let (r, resp) = ui.allocate_exact_size(vec2(44.0, 24.0), if has && !my_pointer { Sense::click() } else { Sense::hover() });
                    if has && !my_pointer {
                        let can = ui.is_enabled();
                        let resp = if can { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
                        settings::paint_switch(ui, r, on, can && resp.hovered(), resp.id.with("switch"));
                        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, can, on, p.name()));
                        if can && resp.clicked() {
                            if quiet {
                                // (Turned off in Settings: back on, as the skin has it.)
                                acts.push(Act::Settings(Settings { voice_meter: Style::look_of(&s.voice_meter).setting().into(), ..s.clone() }));
                            }
                            acts.push(Act::ChangePiece(p, PieceChange { off: !quiet && !change.off, ..change.clone() }));
                        }
                    }
                    ui.add_space(6.0);
                    if voices {
                        self.visualizer_menu(ui, s, skin, own, acts);
                    } else if p == Piece::Cursor {
                        self.cursor_menu(ui, s, skin, own, acts);
                    } else {
                        self.swap_menu(ui, p, s, skin, own, acts);
                    }
                });
            });
        });
    }

    /// How big the skin's pointer is: it changes as the slider moves, and is kept when it's let go.
    fn cursor_size_row(&mut self, ui: &mut egui::Ui, s: &Settings, acts: &mut Vec<Act>) {
        let Some(as_it_is) = self.looks.pointer_shown() else { return };
        ui.horizontal(|ui| {
            ui.set_min_height(40.0);
            ui.add_space(70.0);
            ui.label(RichText::new("Size").size(13.0).color(theme::MUTED()));
            let mut size = self.looks.sizing.unwrap_or(s.cursor_size);
            let was = size;
            let slider = ui.add(egui::Slider::new(&mut size, Settings::CURSOR_SIZE).step_by(10.0).suffix("%"));
            if size != was {
                self.looks.sizing = Some(size);
            }
            let held = slider.dragged() || slider.is_pointer_button_down_on() || slider.has_focus();
            if let Some(size) = self.looks.sizing.filter(|_| !held) {
                self.looks.sizing = None;
                self.looks.pointer_size = size;
                if size != s.cursor_size {
                    acts.push(Act::CursorSize(size));
                }
            }
            if size != 100 && !held && ui.button("Reset").on_hover_text("The size the skin has it").clicked() {
                acts.push(Act::CursorSize(100));
            }
            // As it is on the screen, pixel for pixel.
            let shown = as_it_is.size_vec2() / ui.ctx().pixels_per_point();
            let (r, _) = ui.allocate_exact_size(vec2(shown.x, shown.y.max(30.0)), Sense::hover());
            ui.painter().image(as_it_is.id(), Rect::from_center_size(r.center(), shown), Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        });
    }

    /// The visualizers there are, each as it moves: the skin's, Pyr's looks, those other skins here bring, and none.
    fn visualizer_menu(&mut self, ui: &mut egui::Ui, s: &Settings, skin: &str, own: bool, acts: &mut Vec<Act>) {
        let p = Piece::Visualizer;
        let ids: Vec<(String, String)> = self.plugins.skins.skins.iter().map(|k| (k.id.clone(), k.name.clone())).collect();
        ui.menu_button("Swap", |ui| {
            crate::menu::style(ui);
            ui.set_width(296.0);
            let change = s.piece(p);
            let on = s.voice_meters_on();
            let skins = (own || !change.from.is_empty()) && !change.off;
            let demo = self.meters.demo(ui.input(|i| i.time));
            // Wearing one while they're turned off turns them on.
            let wear = |change: PieceChange, acts: &mut Vec<Act>| {
                if !on {
                    acts.push(Act::Settings(Settings { voice_meter: Style::look_of(&s.voice_meter).setting().into(), ..s.clone() }));
                }
                acts.push(Act::ChangePiece(p, change));
            };
            let theirs = |ui: &mut egui::Ui, worn: bool, name: &str, v: &pyr_proto::skin::Visualizer| {
                let about = if v.colors.is_empty() { Style::look_of(&v.style).name().to_string() } else { format!("{}, in its own colors", Style::look_of(&v.style).name()) };
                look_row(ui, worn, name, &about, |paint, r| meter::paint_skins(paint, r, v, &demo))
            };
            if let Some(v) = self.plugins.skin_visualizer(&s.skin) {
                crate::menu::header(ui, "This skin's");
                if theirs(ui, on && skins && change.from.is_empty(), skin, &v) {
                    wear(PieceChange::default(), acts);
                    ui.close();
                }
            }
            crate::menu::header(ui, "Pyr's own");
            for look in Style::LOOKS {
                let worn = on && !skins && Style::look_of(&s.voice_meter) == look;
                if look_row(ui, worn, look.name(), look.brief(), |paint, r| meter::paint(paint, r, look, &demo, false)) {
                    acts.push(Act::Settings(look.picked(s)));
                    ui.close();
                }
            }
            let others: Vec<(String, String, pyr_proto::skin::Visualizer)> = ids.into_iter().filter(|(id, _)| *id != s.skin).filter_map(|(id, name)| self.plugins.skin_visualizer(&id).map(|v| (id, name, v))).collect();
            if !others.is_empty() {
                crate::menu::header(ui, "From your skins");
                egui::ScrollArea::vertical().max_height(190.0).show(ui, |ui| {
                    for (id, name, v) in &others {
                        if theirs(ui, on && skins && change.from == *id, name, v) {
                            wear(PieceChange { off: false, from: id.clone() }, acts);
                            ui.close();
                        }
                    }
                });
            }
            ui.separator();
            let none = look_row(ui, !on, "None", Style::Off.brief(), |paint, r| {
                paint.line_segment([r.left_center() + vec2(8.0, 0.0), r.right_center() - vec2(8.0, 0.0)], Stroke::new(2.0f32, theme::DIM()));
            });
            if none && on {
                acts.push(Act::Settings(Settings { voice_meter: Style::off_setting(&s.voice_meter), ..s.clone() }));
                ui.close();
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
        });
    }

    /// The pointers there are: my own, the skin's, Pyr's 24, each with its arrow and its hand, and those other skins here
    /// bring. Pointed at, one of Pyr's is the pointer there and then.
    fn cursor_menu(&mut self, ui: &mut egui::Ui, s: &Settings, skin: &str, own: bool, acts: &mut Vec<Act>) {
        use crate::cursor_sets::{ACROSS, ALL};
        let p = Piece::Cursor;
        let ids: Vec<(String, String)> = self.plugins.skins.skins.iter().map(|k| (k.id.clone(), k.name.clone())).collect();
        ui.menu_button("Swap", |ui| {
            crate::menu::style(ui);
            let cell = vec2(92.0, 70.0);
            let gap = 4.0;
            ui.set_width(ACROSS as f32 * cell.x + (ACROSS - 1) as f32 * gap);
            let change = s.piece(p);
            let wear = |from: String, acts: &mut Vec<Act>| {
                acts.push(Act::ChangePiece(p, PieceChange { off: false, from }));
                if s.own_cursor {
                    acts.push(Act::OwnCursor(false));
                }
            };
            crate::menu::header(ui, "Pyr's cursors");
            let side = 37.0;
            let sheet = self.looks.sets_picture(ui.ctx(), side);
            let rows = ALL.len().div_ceil(ACROSS);
            let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), rows as f32 * (cell.y + gap)), Sense::hover());
            for (i, set) in ALL.iter().enumerate() {
                let (x, y) = (i % ACROSS, i / ACROSS);
                let r = Rect::from_min_size(all.min + vec2(x as f32 * (cell.x + gap), y as f32 * (cell.y + gap)), cell);
                let resp = ui.interact(r, ui.id().with(("cursor-set", i)), Sense::click());
                let worn = change.from == set.id() && !change.off && !s.own_cursor;
                let paint = ui.painter();
                let hot = resp.hovered();
                paint.rect_filled(r, theme::r(8), if hot { theme::HOVER() } else { theme::mix(ui.visuals().window_fill, theme::TEXT(), 0.035) });
                if worn {
                    paint.rect_stroke(r, theme::r(8), Stroke::new(1.5f32, theme::EMBER()), egui::StrokeKind::Inside);
                }
                if let Some(t) = &sheet {
                    let (w, h) = (1.0 / (2 * ACROSS) as f32, 1.0 / rows as f32);
                    for k in 0..2 {
                        let uv = Rect::from_min_size(egui::pos2((2 * x + k) as f32 * w, y as f32 * h), vec2(w, h));
                        // (On whole pixels, as it was made.)
                        let ppp = ui.ctx().pixels_per_point();
                        let whole = |v: f32| (v * ppp).round() / ppp;
                        let at = Rect::from_min_size(egui::pos2(whole(r.center().x - 38.0 + 39.0 * k as f32), whole(r.top() + 7.0)), vec2(whole(side), whole(side)));
                        paint.image(t.id(), at, uv, Color32::WHITE);
                    }
                }
                paint.text(egui::pos2(r.center().x, r.bottom() - 12.0), egui::Align2::CENTER_CENTER, set.name, theme::font(11.5), if hot || worn { theme::TEXT() } else { theme::MUTED() });
                resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, worn, set.name));
                // (Its arrow over its arrow, its hand over its hand.)
                if hot && let Some(q) = ui.input(|i| i.pointer.hover_pos()) {
                    self.looks.try_pointer = Some(set.id());
                    ui.ctx().set_cursor_icon(if q.x < r.center().x { egui::CursorIcon::Default } else { egui::CursorIcon::PointingHand });
                    ui.ctx().request_repaint();
                }
                if resp.clicked() {
                    wear(set.id(), acts);
                    ui.close();
                }
            }
            ui.separator();
            let plain = s.own_cursor || change.off || (change.from.is_empty() && !own);
            if crate::menu::check(ui, plain, "My normal cursor", false).clicked() {
                if !s.own_cursor {
                    acts.push(Act::ChangePiece(p, PieceChange { off: own, from: String::new() }));
                }
                ui.close();
            }
            if own && crate::menu::check(ui, !plain && change.from.is_empty(), format!("{skin}'s"), false).clicked() {
                wear(String::new(), acts);
                ui.close();
            }
            // (However many there are: the rest of the menu keeps its place in the window.)
            let room = (ui.ctx().content_rect().height() - 470.0).clamp(68.0, 200.0);
            egui::ScrollArea::vertical().id_salt("others-cursors").max_height(room).show(ui, |ui| {
                for (id, name) in ids.iter().filter(|(id, _)| *id != s.skin) {
                    if self.plugins.skin_has(id, p) && crate::menu::check(ui, !plain && change.from == *id, name.clone(), false).clicked() {
                        wear(id.clone(), acts);
                        ui.close();
                    }
                }
            });
        });
    }

    /// Every skin here that has the piece, to wear it from.
    fn swap_menu(&mut self, ui: &mut egui::Ui, p: Piece, s: &Settings, skin: &str, own: bool, acts: &mut Vec<Act>) {
        let ids: Vec<(String, String)> = self.plugins.skins.skins.iter().map(|k| (k.id.clone(), k.name.clone())).collect();
        ui.menu_button("Swap", |ui| {
            ui.set_min_width(190.0);
            let change = s.piece(p);
            let mut put = |ui: &mut egui::Ui, label: String, from: &str| {
                let on = change.from == from && !change.off;
                if ui.add(egui::Button::selectable(on, label)).clicked() {
                    acts.push(Act::ChangePiece(p, PieceChange { off: false, from: from.to_string() }));
                    ui.close();
                }
            };
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                put(ui, if own { format!("{skin}'s") } else { "Pyr's own".into() }, "");
                let mut any = false;
                for (id, name) in &ids {
                    if *id != s.skin && self.plugins.skin_has(id, p) {
                        if !any {
                            ui.separator();
                        }
                        any = true;
                        put(ui, name.clone(), id);
                    }
                }
                if !any {
                    ui.label(RichText::new(format!("No other skin you have\nbrings {}.", p.name().to_lowercase())).size(12.5).color(theme::DIM()));
                }
            });
        });
    }

    /// A piece as it is now, small.
    fn piece_picture(&mut self, ui: &mut egui::Ui, p: Piece, s: &Settings) {
        let (r, _) = ui.allocate_exact_size(vec2(56.0, 36.0), Sense::hover());
        let paint = ui.painter();
        let round = theme::r(8);
        paint.rect_filled(r, round, theme::MAIN());
        let mid = r.center();
        match p {
            // (As it moves: a made-up voice's.)
            Piece::Visualizer => match Style::now(s) {
                Style::Off => {
                    paint.line_segment([mid - vec2(14.0, 0.0), mid + vec2(14.0, 0.0)], Stroke::new(2.0f32, theme::DIM()));
                }
                look => {
                    let demo = self.meters.demo(ui.input(|i| i.time));
                    meter::paint(paint, r.shrink2(vec2(7.0, 8.0)), look, &demo, true);
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
                }
            },
            Piece::Colors => {
                for (i, c) in [theme::SIDE(), theme::ELEV2(), theme::EMBER(), theme::EMBER2(), theme::TEXT()].into_iter().enumerate() {
                    let at = mid + vec2((i as f32 - 2.0) * 9.0, 0.0);
                    paint.circle(at, 5.5, c, Stroke::new(1.0f32, theme::LINE()));
                }
            }
            Piece::Background => match self.looks.picture() {
                Some(t) => {
                    let [w, h] = t.size();
                    let uv = crate::plugins::ui::cover_uv(vec2(w as f32, h as f32), r.size());
                    paint.add(egui::epaint::RectShape::filled(r, round, Color32::WHITE).with_texture(t.id(), uv));
                }
                None => {
                    paint.line_segment([mid + vec2(-8.0, 6.0), mid + vec2(8.0, -6.0)], Stroke::new(1.5f32, theme::DIM()));
                }
            },
            Piece::Fonts => {
                paint.text(mid, egui::Align2::CENTER_CENTER, "Aa", theme::bold_font(18.0), theme::TEXT());
            }
            Piece::Sounds => icons::speaker(paint, Rect::from_center_size(mid, vec2(20.0, 20.0)), theme::TEXT()),
            Piece::Shapes => {
                paint.rect_filled(Rect::from_center_size(mid - vec2(12.0, 0.0), vec2(18.0, 18.0)), theme::r(6), theme::EMBER());
                paint.rect(Rect::from_center_size(mid + vec2(11.0, 0.0), vec2(20.0, 14.0)), theme::r(6), theme::ELEV2(), Stroke::new(1.0f32, theme::DIM()), egui::StrokeKind::Inside);
            }
            Piece::Cursor => {
                let all: Vec<_> = self.looks.pointers().take(2).collect();
                if all.is_empty() {
                    // The one everybody knows.
                    let k = 1.15;
                    let pts = [(0.0, 0.0), (0.0, 14.0), (3.4, 10.8), (5.8, 16.0), (8.2, 15.0), (5.8, 9.8), (10.2, 9.6)];
                    let at = |(x, y): (f32, f32)| mid + vec2((x - 5.0) * k, (y - 8.0) * k);
                    paint.add(egui::Shape::convex_polygon([pts[0], pts[1], pts[2], pts[5], pts[6]].map(at).to_vec(), theme::TEXT(), Stroke::NONE));
                    paint.add(egui::Shape::convex_polygon([pts[2], pts[3], pts[4], pts[5]].map(at).to_vec(), theme::TEXT(), Stroke::NONE));
                }
                let n = all.len() as f32;
                for (i, t) in all.into_iter().enumerate() {
                    let size = t.size_vec2();
                    let k = crate::looks::PREVIEW / size.max_elem().max(1.0);
                    let at = mid + vec2((i as f32 - (n - 1.0) / 2.0) * 26.0, 0.0);
                    paint.image(t.id(), Rect::from_center_size(at, size * k), Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                }
            }
        }
        paint.rect_stroke(r, round, Stroke::new(1.0f32, theme::LINE()), egui::StrokeKind::Inside);
    }

    /// The looks kept, each to wear again.
    pub(crate) fn mixes_list(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>) {
        for m in &st.settings.skin_mixes {
            egui::Frame::new().fill(theme::ELEV()).stroke(Stroke::new(1.0f32, theme::LINE())).corner_radius(10).inner_margin(12).show(ui, |ui| {
                on_card(ui);
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.set_min_height(40.0);
                    let gone = missing(m, |id| self.plugins.skins.get(id).is_some() || crate::cursor_sets::find(id).is_some());
                    ui.vertical(|ui| {
                        ui.set_max_width((ui.available_width() - 200.0).max(160.0));
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&m.name).font(theme::bold_font(15.0)).color(theme::TEXT()));
                            ui.label(RichText::new("your mix").size(12.5).color(theme::DIM()));
                        });
                        ui.add(egui::Label::new(RichText::new(mix_words(m, |id| name_of(self, id))).size(12.5).color(theme::MUTED())).wrap());
                        if !gone.is_empty() {
                            ui.label(RichText::new(format!("Needs {}, which you don't have now.", gone.join(" and "))).size(12.5).color(theme::LIVE()));
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Delete").on_hover_text("Only the mix: the skins in it stay").clicked() {
                            acts.push(Act::DropMix(m.name.clone()));
                        }
                        if st.settings.wearing_mix(m) {
                            ui.label(RichText::new("✓ Wearing").color(theme::ONLINE()));
                        } else if ui.add_enabled(gone.is_empty(), egui::Button::new("Wear").min_size(vec2(72.0, 30.0))).clicked() {
                            acts.push(Act::WearMix(m.name.clone()));
                        }
                    });
                });
            });
            ui.add_space(8.0);
        }
    }

    /// For those who'd rather keep the pointer they know.
    pub(crate) fn own_cursor_row(&self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>) {
        let mut own = st.settings.own_cursor;
        if settings::toggle_row(ui, &mut own, "Always use my normal cursor", "Nothing here changes your mouse pointer, whichever skin you wear or try.") {
            acts.push(Act::OwnCursor(own));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mix_says_what_it_is_and_what_it_misses() {
        let mut s = Settings { skin: "aurora".into(), ..Default::default() };
        s.change_piece(Piece::Cursor, PieceChange { off: false, from: "nebula".into() });
        s.change_piece(Piece::Sounds, PieceChange { off: true, from: String::new() });
        s.keep_mix("Night");
        let m = &s.skin_mixes[0];
        assert_eq!(mix_words(m, |id| id.to_uppercase()), "AURORA, with Pyr's own sounds, cursor from NEBULA");
        assert_eq!(missing(m, |id| id == "aurora"), vec!["nebula".to_string()]);
        assert!(missing(m, |_| true).is_empty());
        s.change_piece(Piece::Cursor, PieceChange { off: false, from: "cursor:gold".into() });
        s.keep_mix("Rich");
        assert_eq!(mix_words(s.skin_mixes.iter().find(|m| m.name == "Rich").unwrap(), |id| id.to_uppercase()), "AURORA, with Pyr's own sounds, the Gold cursor");
    }
}
