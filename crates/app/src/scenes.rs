//! (0.17.3) The Scenes editor: a share put together from screens, windows, cameras, pictures and words, as in OBS (the engine's
//! `video::scene` makes it). The scenes at the top, the one that's on in the middle, what's in it at the right. Everything's done on the
//! picture itself: dragged about (it catches on the edges and the middle), made bigger at its corners, cut off at its sides. What's changed
//! while it's shared is seen at once, and another scene fades in.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{self, Align, Align2, Color32, CursorIcon, Key as K, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use pyr_engine::state::AppState;
use pyr_engine::video::SourceKind;
use pyr_engine::video::codec::{PixelFormat, RawFrame};
use pyr_engine::video::scene::{self, CANVAS, Fill, Item, Look, MOST, Scene, Scenes, Told, What};

use crate::app::{Act, Dialog, PyrApp};
use crate::{icons, menu, theme};

/// How near an edge something's caught by it, in points on the screen.
const CATCH: f32 = 7.0;
/// The smallest anything's made, on the canvas.
const LEAST: f32 = 24.0;

/// What's kept of the editor while it's open.
#[derive(Default)]
pub struct Editor {
    look: Option<Look>,
    view: Option<Arc<(u32, u32, Vec<u8>)>>,
    tex: Option<egui::TextureHandle>,
    picked: Option<u64>,
    drag: Option<Drag>,
    /// The scenes as they were before each change, the last one last.
    before: Vec<Scenes>,
    /// As they were when what's going on now (a drag, a slider) began.
    began: Option<Scenes>,
    renaming: Option<(u64, String)>,
    read: bool,
}

impl Editor {
    /// It's closed: nothing's captured for it any more.
    pub fn close(&mut self) {
        (self.look, self.view, self.tex, self.drag, self.renaming) = (None, None, None, None, None);
    }

    pub fn open(&self) -> bool {
        self.look.is_some()
    }
}

struct Drag {
    /// Which way it's pulled: a corner, a side, or (0, 0) the whole of it.
    pull: (i8, i8),
    from: Pos2,
    was: Item,
}

/// What Pyr's window gives the engine for scenes, once.
pub fn set_up() {
    scene::tools(scene::Tools { picture: read_picture, font: include_bytes!("../assets/fonts/Inter-SemiBold.otf") });
}

fn read_picture(path: &std::path::Path) -> Option<RawFrame> {
    let d = crate::images::decode(&std::fs::read(path).ok()?, 2560, true).ok()?;
    let [w, h] = d.first.size;
    let data = d.first.pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
    Some(RawFrame { width: w as u32, height: h as u32, format: PixelFormat::Rgba, data })
}

fn folder(engine: &pyr_engine::Engine) -> PathBuf {
    engine.shared.config_dir.join("scenes")
}

fn file(engine: &pyr_engine::Engine) -> PathBuf {
    engine.shared.config_dir.join("scenes.json")
}

/// The scenes kept on this PC, read the first time they're wanted.
fn read(engine: &pyr_engine::Engine, st: &AppState, ed: &mut Editor) {
    if !std::mem::replace(&mut ed.read, true) {
        if let Some(s) = scene::load(&file(engine)) {
            scene::change(s);
        }
    }
    scene::no_cameras(st.settings.camera_off());
}

/// What a scene's shared as: as high as the quality picked.
fn source(st: &AppState) -> String {
    format!("{}{}", scene::SOURCE, st.settings.screen_preset.params().0)
}

fn icon_of(w: &What) -> menu::Icon {
    match w {
        What::Screen { window: true, .. } => icons::window,
        What::Screen { .. } => icons::monitor,
        What::Camera { .. } => |p, r, c| icons::camera(p, r, c, false),
        What::Picture { .. } => icons::image,
        What::Words { .. } => letters,
        What::Color { .. } => icons::palette_mono,
    }
}

fn letters(p: &egui::Painter, r: Rect, c: Color32) {
    p.text(r.center(), Align2::CENTER_CENTER, "T", theme::bold_font(r.height() * 0.95), c);
}

fn name_of(w: &What) -> String {
    match w {
        What::Screen { name, .. } | What::Camera { name, .. } => name.clone(),
        What::Picture { .. } => "Picture".into(),
        What::Words { text, .. } => text.replace('\n', " "),
        What::Color { .. } => "Colour".into(),
    }
}

/// A new thing, where one like it mostly goes.
fn thing(id: u64, what: What) -> Item {
    let at = match &what {
        What::Camera { .. } => [CANVAS.0 - 400.0 - 48.0, CANVAS.1 - 400.0 - 48.0, 400.0, 400.0],
        What::Screen { .. } | What::Color { .. } => [0.0, 0.0, CANVAS.0, CANVAS.1],
        What::Picture { .. } => [CANVAS.0 / 2.0 - 320.0, CANVAS.1 / 2.0 - 320.0, 640.0, 640.0],
        What::Words { text, plate, .. } => {
            let (h, k) = (110.0, scene::words_shape(text, *plate));
            [(CANVAS.0 - h * k) / 2.0, CANVAS.1 - h - 80.0, h * k, h]
        }
    };
    let mut i = Item { id, at, ..Default::default() };
    match &what {
        What::Camera { .. } => (i.fill, i.round, i.border, i.flip) = (Fill::Cover, 1.0, 6.0, true),
        What::Color { .. } => i.fill = Fill::Stretch,
        _ => {}
    }
    i.what = what;
    i
}

/// Something put on a place's edges and middle, or the canvas's: how far to move so that one of `mine` is on one of `lines`.
fn caught(mine: [f32; 3], lines: &[f32], near: f32) -> Option<(f32, f32)> {
    let all = mine.iter().flat_map(|m| lines.iter().map(move |l| (l - m, *l)));
    all.filter(|(d, _)| d.abs() <= near).min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
}

/// `was`, pulled by `d` (on the canvas). `free`: its shape needn't stay.
fn pulled(was: &Item, pull: (i8, i8), d: Vec2, free: bool) -> Item {
    let mut i = was.clone();
    let [x, y, w, h] = was.at;
    let (px, py) = (pull.0 as f32, pull.1 as f32);
    match pull {
        (0, 0) => (i.at[0], i.at[1]) = (x + d.x, y + d.y),
        // A corner: bigger or smaller, the corner across from it where it is.
        (a, b) if a != 0 && b != 0 => {
            let (mut nw, mut nh) = ((w + d.x * px).max(LEAST), (h + d.y * py).max(LEAST));
            if !free {
                let k = if (nw / w - 1.0).abs() > (nh / h - 1.0).abs() { nw / w } else { nh / h };
                let k = k.max(LEAST / w.min(h));
                (nw, nh) = (w * k, h * k);
            }
            i.at = [if a < 0 { x + w - nw } else { x }, if b < 0 { y + h - nh } else { y }, nw, nh];
        }
        // A side: what's shown whole is cut off there, and other things are made wider or higher.
        _ => {
            let side = match pull {
                (-1, _) => 0,
                (_, -1) => 1,
                (1, _) => 2,
                _ => 3,
            };
            let (long, move_by) = if side % 2 == 0 { (w, d.x) } else { (h, d.y) };
            let inward = if side < 2 { move_by } else { -move_by };
            let across = side % 2;
            let cuts = was.fill == Fill::Whole && matches!(was.what, What::Screen { .. } | What::Camera { .. } | What::Picture { .. });
            // (Mirrored, its left is the picture's right.)
            let cut = if was.flip && across == 0 { 2 - side } else { side };
            let mut inward = inward.min(long - LEAST);
            if cuts {
                let whole = long / (1.0 - was.crop[across] - was.crop[across + 2]).max(0.05);
                inward = inward.max(-was.crop[cut] * whole);
                i.crop[cut] = was.crop[cut] + inward / whole;
            }
            if side < 2 {
                i.at[across] = was.at[across] + inward;
            }
            i.at[across + 2] = long - inward;
        }
    }
    i
}

/// A row of small choices, one of them on.
fn choices<T: PartialEq + Copy>(ui: &mut egui::Ui, on: &mut T, all: &[(T, &str, &str)]) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let w = (ui.available_width() - 4.0 * (all.len() - 1) as f32) / all.len() as f32;
        for (v, name, tip) in all {
            let (r, resp) = ui.allocate_exact_size(vec2(w, 26.0), Sense::click());
            let lit = *on == *v;
            let bg = if lit { theme::EMBER() } else if resp.hovered() { theme::HOVER() } else { theme::ELEV() };
            ui.painter().rect_filled(r, theme::r(6), bg);
            ui.painter().text(r.center(), Align2::CENTER_CENTER, name, theme::font(12.5), if lit { theme::on_ember() } else { theme::TEXT() });
            if resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(*tip).clicked() {
                *on = *v;
            }
        }
    });
}

fn small(ui: &mut egui::Ui, text: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(text).size(12.0).color(theme::readable(theme::MUTED(), theme::SIDE(), 4.5)));
}

/// A slider as wide as there's room for, by its name.
fn slider(ui: &mut egui::Ui, name: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, says: impl Fn(f32) -> String) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(vec2(72.0, 22.0), Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_width(72.0);
            ui.add(egui::Label::new(RichText::new(name).size(12.5).color(theme::TEXT())).selectable(false));
        });
        ui.spacing_mut().slider_width = (ui.available_width() - 52.0).max(40.0);
        ui.add(egui::Slider::new(v, range).show_value(false));
        ui.label(RichText::new(says(*v)).size(12.0).color(theme::MUTED()));
    });
}

fn percent(v: f32) -> String {
    format!("{:.0}%", v * 100.0)
}

impl PyrApp {
    /// A picture was chosen for the scene that's on: a copy of it's kept with the scenes.
    pub(crate) fn scene_picture(&mut self, files: Vec<(String, Vec<u8>)>, acts: &mut Vec<Act>) {
        let dir = folder(&self.engine);
        let _ = std::fs::create_dir_all(&dir);
        let mut s = scene::scenes();
        let before = s.clone();
        for (name, bytes) in files {
            let id = s.new_id();
            let end = name.rsplit_once('.').map_or("png", |x| x.1).chars().filter(|c| c.is_ascii_alphanumeric()).take(5).collect::<String>();
            let path = dir.join(format!("{}-{id}.{end}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis())));
            let size = crate::images::decode(&bytes, 2560, true).map(|d| d.first.size);
            let ([w, h], Ok(())) = (size.unwrap_or([0, 0]), std::fs::write(&path, bytes)) else { continue };
            if w == 0 || h == 0 {
                acts.push(Act::Toast(format!("{name} isn't a picture Pyr can read."), true));
                continue;
            }
            let Some(on) = s.current_mut().filter(|c| c.items.len() < MOST) else { continue };
            let mut i = thing(id, What::Picture { path });
            let k = (CANVAS.0 * 0.5 / w as f32).min(CANVAS.1 * 0.6 / h as f32).min(1.0);
            let (w, h) = (w as f32 * k, h as f32 * k);
            i.at = [(CANVAS.0 - w) / 2.0, (CANVAS.1 - h) / 2.0, w, h];
            on.items.push(i);
            self.ui.scenes.picked = Some(id);
        }
        self.scenes_changed(before, s);
    }

    fn scenes_changed(&mut self, before: Scenes, now: Scenes) {
        if before == now {
            return;
        }
        let ed = &mut self.ui.scenes;
        if ed.before.len() >= 60 {
            ed.before.remove(0);
        }
        ed.before.push(before);
        if let Err(e) = scene::save(&file(&self.engine), &now) {
            tracing::warn!("scenes: they can't be kept: {e:#}");
        }
        scene::change(now);
    }

    /// Another scene, from anywhere in Pyr.
    pub(crate) fn switch_scene(&mut self, id: u64) {
        let now = Scenes { on: id, ..scene::scenes() };
        let _ = scene::save(&file(&self.engine), &now);
        scene::change(now);
    }

    /// What a new scene starts with. (No camera comes on by itself but in the ones that say so.)
    fn new_scene(st: &AppState, s: &mut Scenes, kind: u8) {
        let id = s.new_id();
        let mut items = Vec::new();
        let d = &st.devices;
        let mut add = |w: What| items.push(thing(id + 1 + items.len() as u64, w));
        let screen = d.screens.iter().find(|x| x.kind == SourceKind::Monitor).or(d.screens.first());
        if kind <= 1 {
            if let Some(x) = screen {
                add(What::Screen { source: x.id.clone(), name: x.name.clone(), window: false });
            }
        }
        if matches!(kind, 1 | 2) {
            let mine = d.cameras.iter().find(|c| Some(&c.0) == st.settings.camera_device.as_ref()).or(d.cameras.first());
            if let Some((source, name)) = mine {
                add(What::Camera { source: source.clone(), name: name.clone() });
            }
        }
        if kind == 3 {
            add(What::Color { color: [24, 20, 38] });
            add(What::Words { text: "Be right back".into(), color: [255; 3], plate: false });
        }
        match (kind, items.last_mut()) {
            (2, Some(i)) => (i.at, i.round, i.border) = ([0.0, 0.0, CANVAS.0, CANVAS.1], 0.0, 0.0),
            (3, Some(i)) => {
                let k = 190.0 / i.at[3];
                let (w, h) = (i.at[2] * k, i.at[3] * k);
                i.at = [(CANVAS.0 - w) / 2.0, (CANVAS.1 - h) / 2.0, w, h];
            }
            _ => {}
        }
        let name = ["Screen", "Screen + camera", "Camera", "Be right back", "Empty"][kind as usize];
        let nth = s.scenes.iter().filter(|x| x.name.starts_with(name)).count();
        let name = if nth == 0 { name.to_string() } else { format!("{name} {}", nth + 1) };
        s.scenes.push(Scene { id, name, items });
        s.on = id;
    }

    /// The editor's dialog (`room`: the most its contents can take up).
    pub(crate) fn scenes_dialog(&mut self, ui: &mut egui::Ui, st: &AppState, room: f32, acts: &mut Vec<Act>, close: &mut bool) {
        read(&self.engine, st, &mut self.ui.scenes);
        let mut s = scene::scenes();
        let shown = s.clone();
        // The first time: one with the main screen, and one for when I'm away. (Once it's known what screens there are.)
        if s.scenes.is_empty() && !st.devices.screens.is_empty() {
            Self::new_scene(st, &mut s, 3);
            Self::new_scene(st, &mut s, 0);
            s.scenes.reverse();
        }
        let content = ui.ctx().content_rect();
        let side = 268.0;
        // The canvas as big as there's room for, with what's in the scene beside it.
        let view_h = (room - 150.0).max(120.0);
        let view_w = (view_h * 16.0 / 9.0).min(content.width() - 64.0 - side - 16.0).clamp(260.0, 1180.0);
        let view_h = view_w * 9.0 / 16.0;
        let wide = view_w + 16.0 + side;
        ui.set_width(wide);
        let live = st.call.as_ref().is_some_and(|c| c.screen_on) && scene::live();
        ui.horizontal(|ui| {
            crate::dialogs::title(ui, "Scenes");
            ui.label(RichText::new("Put your screen, camera, pictures and text together, and share it as one.").size(13.0).color(theme::readable(theme::MUTED(), theme::SIDE(), 5.0)));
        });
        self.scene_tabs(ui, st, &mut s);
        ui.add_space(8.0);
        let told = self.ui.scenes.look.get_or_insert_with(Look::new).told();
        let mut done = false;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            done |= self.scene_canvas(ui, &mut s, vec2(view_w, view_h), &told, live);
            ui.allocate_ui_with_layout(vec2(side, view_h), Layout::top_down(Align::Min), |ui| {
                ui.set_width(side);
                egui::ScrollArea::vertical().id_salt("scene-side").max_height(view_h).auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_width(side - 10.0);
                    self.scene_things(ui, st, &mut s, &told);
                });
            });
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            let in_call = st.call.is_some();
            if live {
                if ui.add(theme::danger_button("Stop sharing").min_size(vec2(120.0, 34.0))).clicked() {
                    acts.push(Act::StopScreen);
                }
            } else {
                let go = ui.add_enabled(in_call && s.current().is_some_and(|c| c.items.iter().any(|i| i.shown)), theme::primary_button("Go Live").min_size(vec2(110.0, 34.0)));
                let go = if in_call { go } else { go.on_disabled_hover_text("Join a voice channel first") };
                if go.clicked() {
                    acts.push(Act::StartScreen(source(st)));
                }
            }
            if ui.button("Close").on_hover_text(if live { "What you share goes on" } else { "Your scenes are kept" }).clicked() {
                *close = true;
            }
            let mut sound = st.settings.share_audio;
            if !live && pyr_engine::can_share_sound(scene::SOURCE) && ui.checkbox(&mut sound, "Share sound").on_hover_text("Everything you hear, except this call").changed() {
                acts.push(Act::Settings(pyr_engine::config::Settings { share_audio: sound, ..st.settings.clone() }));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let cost = self.ui.scenes.look.as_ref().map(|l| l.cost()).unwrap_or_default();
                let says = if live { "Live".to_string() } else { st.settings.screen_preset.label().to_string() };
                ui.label(RichText::new(says).size(12.0).color(if live { theme::LIVE() } else { theme::DIM() })).on_hover_text(format!("{:.0} new pictures a second, {:.1} ms each to put together", cost.fps, cost.ms));
            });
        });
        self.scene_keys(ui, &mut s);
        // What's changed is seen at once, and kept (as one step back) when it's let go of.
        let busy = ui.input(|i| i.pointer.any_down()) || ui.ctx().wants_keyboard_input();
        if s != shown {
            self.ui.scenes.began.get_or_insert(shown);
            scene::change(s.clone());
        }
        if !busy || done || *close {
            if let Some(b) = self.ui.scenes.began.take() {
                self.scenes_changed(b, s);
            }
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
        if !*close {
            self.ui.dialog = Some(Dialog::Scenes);
        }
    }

    /// The scenes, one on; a click is another, a double click renames it, a right click has the rest.
    fn scene_tabs(&mut self, ui: &mut egui::Ui, st: &AppState, s: &mut Scenes) {
        let ed = &mut self.ui.scenes;
        let mut gone = None;
        let mut copy = None;
        egui::ScrollArea::horizontal().id_salt("scene-tabs").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let on = s.current().map(|c| c.id);
                let several = s.scenes.len() > 1;
                for sc in &mut s.scenes {
                    if let Some((_, name)) = ed.renaming.as_mut().filter(|r| r.0 == sc.id) {
                        let r = ui.add(egui::TextEdit::singleline(name).desired_width(120.0).char_limit(32).margin(egui::Margin::symmetric(10, 6)));
                        if r.lost_focus() {
                            if !name.trim().is_empty() {
                                sc.name = name.trim().to_string();
                            }
                            ed.renaming = None;
                        } else if !r.has_focus() {
                            r.request_focus();
                        }
                        continue;
                    }
                    let lit = on == Some(sc.id);
                    let ink = if lit { theme::on_ember() } else { theme::TEXT() };
                    let g = ui.painter().layout_no_wrap(sc.name.clone(), theme::bold_font(13.0), ink);
                    let (r, resp) = menu::own(ui, ("scene", sc.id), |ui| ui.allocate_exact_size(vec2(g.size().x + 26.0, 30.0), Sense::click()));
                    ui.painter().rect_filled(r, theme::r(8), if lit { theme::EMBER() } else if resp.hovered() { theme::HOVER() } else { theme::ELEV() });
                    ui.painter().galley(r.center() - g.size() / 2.0, g, ink);
                    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                    if resp.clicked() {
                        s.on = sc.id;
                        ed.picked = None;
                    }
                    if resp.double_clicked() {
                        ed.renaming = Some((sc.id, sc.name.clone()));
                    }
                    resp.context_menu(|ui| {
                        menu::style(ui);
                        if menu::item(ui, icons::pencil, "Rename").clicked() {
                            ed.renaming = Some((sc.id, sc.name.clone()));
                            ui.close();
                        }
                        if menu::item(ui, icons::copy, "Make a copy").clicked() {
                            copy = Some(sc.clone());
                            ui.close();
                        }
                        if several {
                            ui.separator();
                            if menu::danger_item(ui, icons::trash, "Delete").clicked() {
                                gone = Some(sc.id);
                                ui.close();
                            }
                        }
                    });
                }
                let plus = menu::own(ui, "a new scene", |ui| crate::app::icon_button(ui, 30.0, "A new scene", false, |p, r, c| icons::plus(p, r, c, 2.0)));
                egui::Popup::menu(&plus).show(|ui| {
                    menu::style(ui);
                    let rows: [(menu::Icon, &str, u8); 5] = [
                        (icons::monitor, "My screen", 0),
                        (icons::screen, "Screen + camera", 1),
                        (|p, r, c| icons::camera(p, r, c, false), "Just my camera", 2),
                        (icons::clock, "Be right back", 3),
                        (|p, r, c| icons::page(p, r, theme::ELEV2(), c), "Empty", 4),
                    ];
                    for (icon, name, kind) in rows {
                        let camera = !matches!(kind, 1 | 2) || !(st.devices.cameras.is_empty() || st.settings.camera_off());
                        if s.scenes.len() < MOST && camera && menu::item(ui, icon, name).clicked() {
                            Self::new_scene(st, s, kind);
                            ed.picked = None;
                            ui.close();
                        }
                    }
                });
            });
        });
        if let Some(mut c) = copy.filter(|_| s.scenes.len() < MOST) {
            let id = s.new_id();
            c.id = id;
            c.name = format!("{} copy", c.name);
            c.items.iter_mut().enumerate().for_each(|(n, i)| i.id = id + 1 + n as u64);
            s.on = id;
            s.scenes.push(c);
        }
        if let Some(id) = gone {
            s.scenes.retain(|x| x.id != id);
            if s.on == id {
                s.on = s.scenes[0].id;
            }
        }
    }

    /// The scene itself, to be moved about in. Whether something was let go of.
    fn scene_canvas(&mut self, ui: &mut egui::Ui, s: &mut Scenes, size: Vec2, told: &HashMap<u64, Told>, live: bool) -> bool {
        let ed = &mut self.ui.scenes;
        if let Some(v) = ed.look.as_ref().and_then(|l| l.view(ed.view.as_ref())) {
            let img = egui::ColorImage::from_rgba_unmultiplied([v.0 as usize, v.1 as usize], &v.2);
            match &mut ed.tex {
                Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                None => ed.tex = Some(ui.ctx().load_texture("scene-view", img, egui::TextureOptions::LINEAR)),
            }
            ed.view = Some(v);
        }
        let (area, resp) = menu::own(ui, "scene canvas", |ui| ui.allocate_exact_size(size, Sense::click_and_drag()));
        let p = ui.painter().clone();
        p.rect_filled(area, theme::r(8), Color32::BLACK);
        if let Some(t) = &ed.tex {
            p.image(t.id(), area, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        }
        let edge = if live { theme::LIVE() } else { theme::LINE() };
        p.rect_stroke(area, theme::r(8), Stroke::new(if live { 2.0f32 } else { 1.0f32 }, edge), StrokeKind::Outside);
        let k = area.width() / CANVAS.0;
        let on_screen = |a: [f32; 4]| Rect::from_min_size(area.min + vec2(a[0], a[1]) * k, vec2(a[2], a[3]) * k);
        let Some(sc) = s.current_mut() else {
            p.text(area.center(), Align2::CENTER_CENTER, "Looking for your screens…", theme::font(14.0), theme::MUTED());
            return false;
        };
        if sc.items.is_empty() {
            p.text(area.center(), Align2::CENTER_CENTER, "Nothing in this scene yet. Add something at the right.", theme::font(14.0), theme::MUTED());
        }
        // (Shown whole in a place of another shape, only where it is counts.)
        let place = |i: &Item| scene::place(i, told.get(&i.id).map_or((0, 0), |t| t.size));
        // What's the matter with what isn't there.
        for i in sc.items.iter().filter(|i| i.shown) {
            let Some(t) = told.get(&i.id) else { continue };
            if let Some(why) = t.trouble.as_ref().or((t.size.0 == 0).then_some(&String::from("Opening…"))) {
                let r = on_screen(i.at).intersect(area);
                p.rect_filled(r, theme::r(6), Color32::from_black_alpha(170));
                let g = p.layout(format!("{}\n{why}", name_of(&i.what)), theme::font(12.5), Color32::WHITE, (r.width() - 16.0).max(40.0));
                p.with_clip_rect(r).galley(r.center() - g.size() / 2.0, g, Color32::WHITE);
            }
        }
        let handles = [(-1i8, -1i8), (0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0)];
        let spot = |r: Rect, h: (i8, i8)| r.center() + vec2(h.0 as f32 * r.width() / 2.0, h.1 as f32 * r.height() / 2.0);
        let pointer = ui.input(|i| i.pointer.interact_pos()).filter(|_| resp.hovered() || resp.dragged());
        let handle_at = |i: &Item, at: Pos2| handles.into_iter().find(|h| spot(on_screen(place(i)), *h).distance(at) < 9.0);
        let top_at = |sc: &Scene, at: Pos2| sc.items.iter().rev().find(|i| i.shown && !i.locked && on_screen(place(i)).contains(at)).map(|i| i.id);
        let picked = |sc: &Scene, ed: &Editor| sc.items.iter().find(|i| Some(i.id) == ed.picked && i.shown).cloned();
        // Taken hold of: what's picked by its corners and sides, or what's under the pointer.
        let pressed = ui.input(|i| i.pointer.press_origin()).filter(|_| resp.drag_started_by(egui::PointerButton::Primary));
        if let Some(at) = pressed {
            let held = picked(sc, ed).filter(|i| !i.locked).and_then(|i| handle_at(&i, at).map(|h| (i.id, h)));
            // (What's picked stays so when it's taken hold of behind something else.)
            let under = picked(sc, ed).filter(|i| !i.locked && on_screen(place(i)).contains(at)).map(|i| i.id).or_else(|| top_at(sc, at));
            let taken = held.or(under.map(|id| (id, (0, 0))));
            ed.picked = taken.map(|t| t.0);
            ed.drag = taken.and_then(|(id, pull)| {
                let i = sc.items.iter_mut().find(|i| i.id == id)?;
                i.at = place(i);
                Some(Drag { pull, from: at, was: i.clone() })
            });
        }
        if resp.clicked() {
            ed.picked = pointer.and_then(|at| top_at(sc, at));
        }
        if resp.secondary_clicked() {
            ed.picked = pointer.and_then(|at| top_at(sc, at)).or(ed.picked);
        }
        let (free, loose) = ui.input(|i| (i.modifiers.shift, i.modifiers.command));
        let mut guides: Vec<[Pos2; 2]> = Vec::new();
        if let (Some(d), Some(at), true) = (&ed.drag, pointer, resp.dragged()) {
            let mut by = (at - d.from) / k;
            let mut now = pulled(&d.was, d.pull, by, free);
            if !loose {
                // The canvas's edges and middle, and those of the other things.
                let others: Vec<[f32; 4]> = sc.items.iter().filter(|i| i.id != d.was.id && i.shown).map(place).chain([[0.0, 0.0, CANVAS.0, CANVAS.1]]).collect();
                let lines = |n: usize| others.iter().flat_map(|o| [o[n], o[n] + o[n + 2] / 2.0, o[n] + o[n + 2]]).collect::<Vec<f32>>();
                for n in 0..2 {
                    let pull = if n == 0 { d.pull.0 } else { d.pull.1 };
                    if pull == 0 && d.pull != (0, 0) {
                        continue;
                    }
                    let (a, z) = (now.at[n], now.at[n] + now.at[n + 2]);
                    let mine = match pull {
                        0 => [a, (a + z) / 2.0, z],
                        -1 => [a; 3],
                        _ => [z; 3],
                    };
                    if let Some((move_by, line)) = caught(mine, &lines(n), CATCH / k) {
                        by[n] += move_by;
                        let to = area.min + vec2(line, line) * k;
                        guides.push(if n == 0 { [pos2(to.x, area.top()), pos2(to.x, area.bottom())] } else { [pos2(area.left(), to.y), pos2(area.right(), to.y)] });
                    }
                }
                now = pulled(&d.was, d.pull, by, free);
            }
            if let Some(i) = sc.items.iter_mut().find(|i| i.id == d.was.id) {
                *i = now;
            }
        }
        let let_go = ed.drag.is_some() && !resp.dragged();
        if let_go {
            ed.drag = None;
        }
        let p = p.with_clip_rect(area.expand(6.0));
        for g in guides {
            p.line_segment(g, Stroke::new(1.0f32, theme::EMBER2()));
        }
        let over = pointer.and_then(|at| top_at(sc, at)).filter(|id| ed.drag.is_none() && Some(*id) != ed.picked);
        if let Some(i) = over.and_then(|id| sc.items.iter().find(|i| i.id == id)) {
            p.rect_stroke(on_screen(place(i)), 0, Stroke::new(1.0f32, theme::EMBER().gamma_multiply(0.7)), StrokeKind::Middle);
        }
        if let Some(i) = picked(sc, ed) {
            let r = on_screen(place(&i));
            p.rect_stroke(r, 0, Stroke::new(1.5f32, theme::EMBER()), StrokeKind::Middle);
            if !i.locked {
                for h in handles {
                    // (Corners round, sides flat: they do something else.)
                    let c = spot(r, h);
                    if h.0 != 0 && h.1 != 0 {
                        p.circle(c, 5.0, Color32::WHITE, Stroke::new(1.5f32, theme::EMBER()));
                    } else {
                        let b = Rect::from_center_size(c, if h.0 == 0 { vec2(16.0, 6.0) } else { vec2(6.0, 16.0) });
                        p.rect(b, 3, Color32::WHITE, Stroke::new(1.5f32, theme::EMBER()), StrokeKind::Middle);
                    }
                }
                let pull = ed.drag.as_ref().map(|d| d.pull).or_else(|| pointer.and_then(|at| handle_at(&i, at)));
                let icon = match pull {
                    Some((0, 0)) => Some(CursorIcon::Grabbing),
                    Some((a, b)) if a * b > 0 => Some(CursorIcon::ResizeNwSe),
                    Some((a, b)) if a * b < 0 => Some(CursorIcon::ResizeNeSw),
                    Some((0, _)) => Some(CursorIcon::ResizeVertical),
                    Some(_) => Some(CursorIcon::ResizeHorizontal),
                    None => pointer.filter(|at| r.contains(*at)).map(|_| CursorIcon::Grab),
                };
                if let Some(c) = icon {
                    ui.ctx().set_cursor_icon(c);
                }
            }
        }
        let id = ed.picked;
        resp.context_menu(|ui| {
            menu::style(ui);
            thing_menu(ui, sc, id, told);
        });
        let_go
    }

    /// What's in the scene, what's in front first, and how the one that's picked looks.
    fn scene_things(&mut self, ui: &mut egui::Ui, st: &AppState, s: &mut Scenes, told: &HashMap<u64, Told>) {
        let new = s.new_id();
        let Some(sc) = s.current_mut() else { return };
        ui.horizontal(|ui| {
            ui.label(RichText::new("In this scene").font(theme::bold_font(13.5)).color(theme::TEXT()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let add = menu::own(ui, "add to the scene", |ui| ui.add_enabled(sc.items.len() < MOST, theme::primary_button("Add").min_size(vec2(58.0, 26.0))));
                if add.clicked() {
                    self.engine.refresh_devices();
                }
                egui::Popup::menu(&add).align(egui::RectAlign::BOTTOM_END).show(|ui| {
                    menu::style(ui);
                    if let Some(w) = add_menu(ui, st) {
                        match w {
                            Some(w) => {
                                sc.items.push(thing(new, w));
                                self.ui.scenes.picked = Some(new);
                            }
                            None => crate::images::pick_async(crate::images::PickFor::ScenePicture, true, ui.ctx()),
                        }
                        ui.close();
                    }
                });
            });
        });
        ui.add_space(4.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        let ed = &mut self.ui.scenes;
        let (mut from_to, mut gone) = (None, None);
        for n in (0..sc.items.len()).rev() {
            let lit = ed.picked == Some(sc.items[n].id);
            let many = sc.items.len();
            let i = &mut sc.items[n];
            let (r, resp) = menu::own(ui, ("scene thing", i.id), |ui| ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click_and_drag()));
            let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
            let bg = if lit { theme::ELEV2() } else if resp.hovered() { theme::HOVER() } else { Color32::TRANSPARENT };
            ui.painter().rect_filled(r, theme::r(6), bg);
            let ink = if i.shown { theme::TEXT() } else { theme::DIM() };
            icon_of(&i.what)(ui.painter(), Rect::from_center_size(pos2(r.left() + 17.0, r.center().y), vec2(16.0, 16.0)), if lit { theme::EMBER2() } else { ink });
            let mut job = egui::text::LayoutJob::simple_singleline(name_of(&i.what), theme::font(13.0), ink);
            job.wrap = egui::text::TextWrapping::truncate_at_width(r.width() - 34.0 - 56.0);
            let g = ui.painter().layout_job(job);
            ui.painter().galley(pos2(r.left() + 32.0, r.center().y - g.size().y / 2.0), g, ink);
            let trouble = told.get(&i.id).and_then(|t| t.trouble.clone());
            if trouble.is_some() {
                ui.painter().circle_filled(pos2(r.left() + 25.0, r.center().y + 7.0), 3.5, theme::LIVE());
            }
            // Its lock and its eye.
            for (x, nth) in [(r.right() - 16.0, 0), (r.right() - 42.0, 1)] {
                let b = Rect::from_center_size(pos2(x, r.center().y), vec2(24.0, 24.0));
                let c = ui.interact(b, resp.id.with(nth), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                let q = b.shrink(4.5);
                if nth == 0 {
                    icons::eye(ui.painter(), q, if c.hovered() { theme::TEXT() } else if i.shown { theme::MUTED() } else { theme::DIM() });
                    if !i.shown {
                        ui.painter().line_segment([q.left_bottom(), q.right_top()], Stroke::new(1.7f32, theme::MUTED()));
                    }
                    if c.on_hover_text(if i.shown { "Hide it (a camera goes off)" } else { "Show it" }).clicked() {
                        i.shown = !i.shown;
                    }
                } else if i.locked || resp.contains_pointer() || c.hovered() {
                    icons::lock(ui.painter(), q, if i.locked { theme::EMBER2() } else if c.hovered() { theme::TEXT() } else { theme::DIM() });
                    if c.on_hover_text(if i.locked { "Let it be moved again" } else { "Keep it where it is" }).clicked() {
                        i.locked = !i.locked;
                    }
                }
            }
            if resp.clicked() || resp.drag_started() || resp.secondary_clicked() {
                ed.picked = Some(i.id);
            }
            // Dragged up or down the list: in front of others, or behind them.
            if resp.dragged() {
                if let Some(at) = resp.interact_pointer_pos() {
                    let rows = ((at.y - r.center().y) / 34.0).round() as i32;
                    let to = (n as i32 - rows).clamp(0, many as i32 - 1) as usize;
                    if to != n {
                        from_to = Some((n, to));
                    }
                }
            }
            let id = i.id;
            if let Some(why) = trouble {
                resp.clone().on_hover_text(why);
            }
            resp.context_menu(|ui| {
                menu::style(ui);
                gone = gone.or(thing_menu(ui, sc, Some(id), told));
            });
        }
        if let Some((from, to)) = from_to.filter(|x| x.0 < sc.items.len()) {
            let i = sc.items.remove(from);
            sc.items.insert(to.min(sc.items.len()), i);
        }
        let Some(i) = sc.items.iter_mut().find(|i| Some(i.id) == ed.picked) else {
            if !sc.items.is_empty() {
                small(ui, "Drag things about in the picture. Pull a corner to make them bigger, or a side to cut them off. Right-click for more.");
            }
            return;
        };
        ui.add_space(8.0);
        ui.separator();
        ui.spacing_mut().item_spacing.y = 5.0;
        ui.label(RichText::new("How it looks").font(theme::bold_font(13.5)).color(theme::TEXT()));
        match &mut i.what {
            What::Words { text, color, plate } => {
                let (was, had) = (text.clone(), *plate);
                ui.add(egui::TextEdit::multiline(text).desired_rows(2).desired_width(f32::INFINITY).char_limit(300));
                ui.horizontal(|ui| {
                    ui.color_edit_button_srgb(color);
                    ui.checkbox(plate, "Dark box behind it");
                });
                if *text != was || *plate != had {
                    // (As high a line as it was, and as wide as that takes, from its middle.)
                    let lines = |t: &str| t.split('\n').count() as f32;
                    let h = i.at[3] * lines(text) / lines(&was);
                    let w = h * scene::words_shape(text, *plate);
                    i.at = [i.at[0] + (i.at[2] - w) / 2.0, i.at[1] + i.at[3] - h, w, h];
                }
            }
            What::Color { color } => {
                ui.color_edit_button_srgb(color);
            }
            _ => {}
        }
        if matches!(i.what, What::Screen { .. } | What::Camera { .. } | What::Picture { .. }) {
            small(ui, "Shape");
            // (Its place is a square for a circle, and its picture's own shape again after.)
            let was = if i.round >= 1.0 { 2 } else if i.round > 0.0 { 1 } else { 0 };
            let mut now = was;
            choices(ui, &mut now, &[(0, "Square", "Sharp corners"), (1, "Rounded", "Round corners"), (2, "Circle", "A circle, filled")]);
            if now != was {
                i.round = [0.0, 0.18, 1.0][now];
                let (cx, cy) = (i.at[0] + i.at[2] / 2.0, i.at[1] + i.at[3] / 2.0);
                let (sw, sh) = told.get(&i.id).map_or((16, 9), |t| if t.size.0 == 0 { (16, 9) } else { t.size });
                let h = i.at[3].min(i.at[2]);
                let w = if now == 2 { h } else if was == 2 { h * sw as f32 / sh as f32 } else { i.at[2] };
                let h = if was == 2 || now == 2 { h } else { i.at[3] };
                i.fill = if now == 2 { Fill::Cover } else if was == 2 { Fill::Whole } else { i.fill };
                i.at = [cx - w / 2.0, cy - h / 2.0, w, h];
            }
            if i.round > 0.0 && i.round < 1.0 {
                slider(ui, "Corners", &mut i.round, 0.02..=0.9, percent);
            }
            ui.checkbox(&mut i.flip, "Mirrored");
        }
        slider(ui, "Opacity", &mut i.opacity, 0.05..=1.0, percent);
        if !matches!(i.what, What::Words { .. }) {
            slider(ui, "Border", &mut i.border, 0.0..=40.0, |v| if v < 0.5 { "none".into() } else { format!("{v:.0}") });
            if i.border < 0.5 {
                i.border = 0.0;
            } else {
                ui.horizontal(|ui| {
                    ui.color_edit_button_srgb(&mut i.border_color);
                    ui.label(RichText::new("Border colour").size(12.5).color(theme::MUTED()));
                });
            }
        }
        if matches!(i.what, What::Screen { .. } | What::Camera { .. } | What::Picture { .. }) {
            let mut on = i.key.is_some();
            if ui.checkbox(&mut on, "Green screen").on_hover_text("Takes one colour out, so what's behind shows").changed() {
                i.key = on.then_some(scene::Key { color: [0, 200, 60], reach: 0.35 });
            }
            if let Some(k) = &mut i.key {
                ui.horizontal(|ui| {
                    ui.color_edit_button_srgb(&mut k.color);
                    ui.label(RichText::new("The colour that goes").size(12.5).color(theme::MUTED()));
                });
                slider(ui, "How much", &mut k.reach, 0.0..=1.0, percent);
            }
            if i.crop != [0.0; 4] && ui.button("Undo the cutting off").clicked() {
                uncut(i);
            }
        }
    }

    /// The arrows move what's picked, Delete takes it out, Ctrl+D doubles it, Ctrl+Z goes back.
    fn scene_keys(&mut self, ui: &mut egui::Ui, s: &mut Scenes) {
        if ui.ctx().wants_keyboard_input() {
            return;
        }
        let ed = &mut self.ui.scenes;
        let ctrl = |k: K| ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, k));
        if ctrl(K::Z) {
            if let Some(b) = ed.before.pop() {
                *s = b.clone();
                let _ = scene::save(&file(&self.engine), s);
                scene::change(b);
                ed.began = None;
            }
            return;
        }
        let (twice, gone) = (ctrl(K::D), ui.input(|i| i.key_pressed(K::Delete) || i.key_pressed(K::Backspace)));
        let step = if ui.input(|i| i.modifiers.shift) { 20.0 } else { 2.0 };
        let by = ui.input(|i| [(K::ArrowLeft, -1.0, 0.0), (K::ArrowRight, 1.0, 0.0), (K::ArrowUp, 0.0, -1.0), (K::ArrowDown, 0.0, 1.0)].iter().filter(|k| i.key_pressed(k.0)).fold(Vec2::ZERO, |a, k| a + vec2(k.1, k.2) * step));
        let new = s.new_id();
        let Some(sc) = s.current_mut() else { return };
        let Some(n) = sc.items.iter().position(|i| Some(i.id) == ed.picked) else { return };
        if !sc.items[n].locked {
            sc.items[n].at[0] += by.x;
            sc.items[n].at[1] += by.y;
        }
        if twice && sc.items.len() < MOST {
            let mut c = sc.items[n].clone();
            (c.id, c.at[0], c.at[1]) = (new, c.at[0] + 40.0, c.at[1] + 40.0);
            sc.items.push(c);
            ed.picked = Some(new);
        } else if gone {
            sc.items.remove(n);
            ed.picked = None;
        }
    }
}

/// All of it again, as big as it is.
fn uncut(i: &mut Item) {
    let [l, t, r, b] = i.crop;
    let (w, h) = (i.at[2] / (1.0 - l - r).max(0.05), i.at[3] / (1.0 - t - b).max(0.05));
    i.at = [i.at[0] - l * w, i.at[1] - t * h, w, h];
    i.crop = [0.0; 4];
}

/// What's in a thing's menu. (Which one was taken out.)
fn thing_menu(ui: &mut egui::Ui, sc: &mut Scene, id: Option<u64>, told: &HashMap<u64, Told>) -> Option<u64> {
    let n = sc.items.iter().position(|i| Some(i.id) == id)?;
    let last = sc.items.len() - 1;
    let size = told.get(&sc.items[n].id).map_or((0, 0), |t| t.size);
    let i = &mut sc.items[n];
    let mut went = false;
    let mut row = |ui: &mut egui::Ui, icon: menu::Icon, text: &str| {
        let c = menu::item(ui, icon, text).clicked();
        went |= c;
        c
    };
    if row(ui, |p, r, c| icons::fullscreen(p, r, c, false), "Fill the picture") {
        (i.at, i.crop) = ([0.0, 0.0, CANVAS.0, CANVAS.1], [0.0; 4]);
    }
    if row(ui, icons::compact, "Put it in the middle") {
        i.at = scene::place(i, size);
        (i.at[0], i.at[1]) = ((CANVAS.0 - i.at[2]) / 2.0, (CANVAS.1 - i.at[3]) / 2.0);
    }
    if i.crop != [0.0; 4] && row(ui, icons::cut, "Undo the cutting off") {
        uncut(i);
    }
    if menu::check_item(ui, icons::lock, i.locked, "Keep it where it is", false).clicked() {
        i.locked = !i.locked;
        ui.close();
    }
    ui.separator();
    if n < last && row(ui, icons::forward, "Bring to the front") {
        let i = sc.items.remove(n);
        sc.items.push(i);
    } else if n > 0 && row(ui, icons::reply, "Send to the back") {
        let i = sc.items.remove(n);
        sc.items.insert(0, i);
    }
    ui.separator();
    let gone = menu::danger_item(ui, icons::trash, "Take it out").clicked();
    if went || gone {
        ui.close();
    }
    gone.then(|| sc.items.retain(|i| Some(i.id) != id))?;
    id
}

/// What there is to add. (`Some(None)`: a picture, to be chosen.)
fn add_menu(ui: &mut egui::Ui, st: &AppState) -> Option<Option<What>> {
    let mut got = None;
    let d = &st.devices;
    let short = |n: &str| if n.chars().count() > 42 { format!("{}…", n.chars().take(41).collect::<String>()) } else { n.to_string() };
    for (label, icon, window) in [("Screen", icons::monitor as menu::Icon, false), ("Window", icons::window, true)] {
        menu::sub(ui, icon, label, |ui| {
            menu::style(ui);
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                let all: Vec<_> = d.screens.iter().filter(|s| (s.kind == SourceKind::Window) == window).collect();
                if all.is_empty() {
                    ui.label(RichText::new("Looking…").color(theme::MUTED()));
                }
                for s in all {
                    if menu::item(ui, icon, short(&s.name)).clicked() {
                        got = Some(Some(What::Screen { source: s.id.clone(), name: s.name.clone(), window }));
                    }
                }
            });
        });
    }
    if !st.settings.camera_off() {
        menu::sub(ui, |p, r, c| icons::camera(p, r, c, false), "Camera", |ui| {
            menu::style(ui);
            for (source, name) in &d.cameras {
                if menu::item(ui, |p, r, c| icons::camera(p, r, c, false), short(name)).clicked() {
                    got = Some(Some(What::Camera { source: source.clone(), name: name.clone() }));
                }
            }
        });
    }
    if menu::item(ui, icons::image, "Picture…").clicked() {
        got = Some(None);
    }
    if menu::item(ui, letters, "Text").clicked() {
        got = Some(Some(What::Words { text: "Your text".into(), color: [255; 3], plate: true }));
    }
    if menu::item(ui, icons::palette_mono, "Colour").clicked() {
        got = Some(Some(What::Color { color: [40, 44, 60] }));
    }
    got
}

/// While a scene's shared: another one, and the editor (in the share button's menu).
pub(crate) fn share_rows(ui: &mut egui::Ui, acts: &mut Vec<Act>) {
    let s = scene::scenes();
    let on = s.current().map(|c| c.id);
    menu::header(ui, "Scenes");
    for sc in &s.scenes {
        if menu::check(ui, Some(sc.id) == on, &sc.name, false).clicked() {
            acts.push(Act::SceneOn(sc.id));
            ui.close();
        }
    }
    if menu::item(ui, icons::pencil, "Edit scenes…").clicked() {
        acts.push(Act::OpenScenes);
        ui.close();
    }
    ui.separator();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cam() -> Item {
        Item { at: [100.0, 100.0, 400.0, 200.0], what: What::Camera { source: "x".into(), name: "x".into() }, ..Default::default() }
    }

    #[test]
    fn corners_make_it_bigger_and_sides_cut_it_off() {
        // From the top left corner: the bottom right one stays, and so does its shape.
        let i = pulled(&cam(), (-1, -1), vec2(-200.0, 0.0), false);
        assert_eq!(i.at, [-100.0, 0.0, 600.0, 300.0]);
        assert_eq!(pulled(&cam(), (1, 1), vec2(100.0, 0.0), true).at, [100.0, 100.0, 500.0, 200.0]);
        // A quarter off its left; pulled back out, only as far as there's more of it.
        let i = pulled(&cam(), (-1, 0), vec2(100.0, 0.0), false);
        assert_eq!((i.at, i.crop), ([200.0, 100.0, 300.0, 200.0], [0.25, 0.0, 0.0, 0.0]));
        let back = pulled(&i, (-1, 0), vec2(-500.0, 0.0), false);
        assert_eq!((back.at, back.crop[0]), (cam().at, 0.0));
        let mut again = i;
        uncut(&mut again);
        assert_eq!(again.at, cam().at);
        // Mirrored, its left is the picture's right. What fills its place isn't cut.
        assert_eq!(pulled(&Item { flip: true, ..cam() }, (-1, 0), vec2(100.0, 0.0), false).crop, [0.0, 0.0, 0.25, 0.0]);
        let c = pulled(&Item { fill: Fill::Cover, ..cam() }, (1, 0), vec2(50.0, 0.0), false);
        assert_eq!((c.at[2], c.crop), (450.0, [0.0; 4]));
        // Never so small there's nothing to take hold of.
        assert!(pulled(&cam(), (1, 1), vec2(-900.0, -900.0), false).at[3] >= LEAST);
    }

    #[test]
    fn it_catches_on_the_nearest_line() {
        assert_eq!(caught([95.0, 200.0, 305.0], &[0.0, 100.0, 300.0], 10.0).map(|c| c.1), Some(100.0));
        assert_eq!(caught([50.0, 60.0, 70.0], &[0.0, 100.0], 10.0), None);
    }
}
