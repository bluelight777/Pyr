//! The Plugins page (the library's programs and add-ons, what's installed, making your own),
//! the Skins page (the library's skins, yours, making your own), add-ons' panels, and the
//! library owner's lists of plugins and skins sent in.

use eframe::egui::{self, Color32, CornerRadius, Key, Rect, RichText, Sense, Stroke, vec2};
use pyr_engine::state::{AppState, BugSend};
use pyr_proto::control::{SubmissionEntry, SubmissionStatus};
use pyr_proto::library::{Entry, Kind, SkinEntry};

use super::addon::{Place, Widget};
use super::{Page, Show, SkinsTab, Tab, source};
use crate::app::{Act, Dialog, PyrApp};
use crate::{icons, theme};

/// The form for sending a plugin in: what was found in its folder, and who's sending it.
pub struct SubmitForm {
    pub gathered: source::Gathered,
    pub author: String,
    pub contact: String,
    pub agree: bool,
    /// The plugin sends done when this form was filled in (to show only this one's outcome).
    pub sends_before: u64,
    /// Scroll it into view (it opens below the fold).
    pub scroll: bool,
}

const KIT_URL: &str = "https://github.com/bluelight777/pyr/tree/main/apps";
const SKINS_URL: &str = "https://github.com/bluelight777/pyr/tree/main/skins";

/// How many pixels a side a picture shown `size` points big is decoded at: enough for this
/// screen, in a few steps (so a card's thumbnail and a page-wide picture of the same skin are
/// each sharp, and kept apart).
pub(crate) fn picture_side(ctx: &egui::Context, size: egui::Vec2) -> u32 {
    side_for(size, ctx.pixels_per_point())
}

/// (One of the steps is a card's own copy, `pictures::CARD`: past 512 it was 1024, for which the whole picture was unpacked.)
fn side_for(size: egui::Vec2, ppp: f32) -> u32 {
    let px = size.x.max(size.y) * ppp;
    [256u32, 512, super::pictures::CARD, 1024, 2048].into_iter().find(|s| *s as f32 >= px).unwrap_or(2048)
}

/// What a skin's picture is called once it's unpacked. (Another picture for the same skin is another.)
fn skin_key(id: &str, here: &super::pictures::Here, side: u32) -> String {
    format!("skin-preview:{id}:{}:{side}", here.sha256.get(..12).unwrap_or(&here.sha256))
}

/// The Gallery in a place this wide: how many cards across, and how wide each is.
fn gallery_cards(width: f32) -> (usize, f32) {
    let cols = ((width + GALLERY_GAP) / 300.0).floor().max(1.0) as usize;
    (cols, (width - GALLERY_GAP * (cols as f32 - 1.0)) / cols as f32)
}
const GALLERY_GAP: f32 = 14.0;

/// How big the picture on a card that wide is.
fn card_picture(card_w: f32) -> egui::Vec2 {
    let inner = card_w - 22.0;
    vec2(inner, (inner * 9.0 / 16.0).round())
}

/// "1 file", "3 files".
fn files_text(n: usize) -> String {
    if n == 1 { "1 file".to_string() } else { format!("{n} files") }
}

fn size_text(bytes: u64) -> String {
    if bytes >= 1_000_000 {
        format!("{:.1} MB", bytes as f64 / 1e6)
    } else {
        format!("{} KB", bytes.div_ceil(1000).max(1))
    }
}

fn pill(ui: &mut egui::Ui, text: &str, fill: Color32, color: Color32) {
    egui::Frame::new().fill(fill).corner_radius(5).inner_margin(egui::Margin::symmetric(6, 1)).show(ui, |ui| {
        ui.label(RichText::new(text).font(theme::bold_font(11.0)).color(color));
    });
}

fn kind_pill(ui: &mut egui::Ui, kind: Kind) {
    match kind {
        Kind::Program => pill(ui, "PROGRAM", Color32::from_rgb(0x2d, 0x33, 0x52), Color32::from_rgb(0xb9, 0xc2, 0xff)),
        Kind::Addon => pill(ui, "ADD-ON", Color32::from_rgb(0x3a, 0x2a, 0x16), theme::EMBER2()),
    }
}

fn note(ui: &mut egui::Ui, text: &str, error: bool) {
    let (fill, stroke) = if error { (Color32::from_rgb(0x3a, 0x1c, 0x1c), theme::LIVE()) } else { (theme::ELEV(), theme::LINE()) };
    egui::Frame::new().fill(fill).stroke(Stroke::new(1.0f32, stroke)).corner_radius(8).inner_margin(10).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add(egui::Label::new(RichText::new(text).color(if error { theme::TEXT() } else { theme::MUTED() })).wrap());
    });
}

/// Widgets on an ELEV card, one step lighter: the theme's buttons, check boxes and radio
/// circles are ELEV themselves, so they'd vanish into the card.
fn card_visuals(ui: &mut egui::Ui) {
    let w = &mut ui.visuals_mut().widgets;
    let hover = Color32::from_rgb(0x46, 0x3b, 0x34);
    w.inactive.bg_fill = theme::ELEV2();
    w.inactive.weak_bg_fill = theme::ELEV2();
    w.hovered.bg_fill = hover;
    w.hovered.weak_bg_fill = hover;
}


fn skin_pill(ui: &mut egui::Ui) {
    pill(ui, "SKIN", Color32::from_rgb(0x2b, 0x3a, 0x2e), Color32::from_rgb(0x9f, 0xe0, 0xb0));
}

/// The favorite star in a card's corner.
fn star_button(ui: &mut egui::Ui, on: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
    let c = if on { theme::OWNER() } else if resp.hovered() { theme::TEXT() } else { theme::DIM() };
    icons::star(ui.painter(), r.shrink(3.0), c, on);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(if on { "Take it out of your favorites" } else { "Add it to your favorites" })
}

/// The part of a picture of size `pic` that covers a box of size `boxed` (cut evenly).
pub(crate) fn cover_uv(pic: egui::Vec2, boxed: egui::Vec2) -> Rect {
    if pic.x <= 0.0 || pic.y <= 0.0 || boxed.x <= 0.0 || boxed.y <= 0.0 {
        return Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    }
    let scale = (boxed.x / pic.x).max(boxed.y / pic.y);
    let (cw, ch) = (boxed.x / scale / pic.x, boxed.y / scale / pic.y);
    Rect::from_min_max(egui::pos2((1.0 - cw) / 2.0, (1.0 - ch) / 2.0), egui::pos2((1.0 + cw) / 2.0, (1.0 + ch) / 2.0))
}

impl PyrApp {
    /// Where an add-on is being used right now: who I am, and the server and channel open.
    pub(crate) fn addon_place(&self, st: &AppState) -> (Place, Option<(String, pyr_proto::control::ChannelId)>) {
        let here = (!self.ui.home && !self.ui.plugins_open)
            .then(|| self.ui.server.clone())
            .flatten()
            .and_then(|k| self.ui.channel.get(&k).map(|c| (k.clone(), *c)));
        let server = here.as_ref().and_then(|(k, _)| st.server(k));
        let channel = here.as_ref().and_then(|(_, c)| server.and_then(|s| s.channel(*c)).map(|c| c.name.clone())).unwrap_or_default();
        let place = Place { me: st.my_name.clone(), server: server.map(|s| s.info.name.clone()).unwrap_or_default(), channel };
        (place, here)
    }

    /// One of the rail's places (Plugins, Skins): a round button that squares up when it's
    /// open or under the pointer, with how many updates it has.
    fn rail_place(&mut self, ui: &mut egui::Ui, on: bool, updates: usize, tip: &str, icon: impl FnOnce(&egui::Painter, Rect, Color32)) -> egui::Response {
        ui.add_space(8.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::click());
        let hot = on || resp.hovered();
        let fill = if on {
            theme::mix(theme::ELEV(), theme::EMBER(), 0.28)
        } else if resp.hovered() {
            theme::ELEV2()
        } else {
            theme::ELEV()
        };
        ui.painter().rect_filled(rect, CornerRadius::same(if hot { 16 } else { 24 }), fill);
        icon(ui.painter(), rect.shrink(12.0), if hot { theme::EMBER2() } else { theme::EMBER() });
        if hot {
            let pill = Rect::from_center_size(egui::pos2(ui.max_rect().left() + 2.0, rect.center().y), vec2(4.0, if on { 40.0 } else { 20.0 }));
            ui.painter().rect_filled(pill, crate::theme::r(2), theme::TEXT());
        }
        if updates > 0 {
            let c = rect.right_bottom() - vec2(6.0, 6.0);
            ui.painter().circle_filled(c, 9.0, theme::RAIL());
            ui.painter().circle_filled(c, 7.5, Color32::from_rgb(0x23, 0xa5, 0x5a));
            ui.painter().text(c, egui::Align2::CENTER_CENTER, updates.min(9).to_string(), theme::bold_font(10.0), Color32::WHITE);
        }
        resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip)
    }

    /// Plugins and Skins, at the bottom of the server rail (and the programs open inside Pyr
    /// under them).
    pub(crate) fn plugins_button(&mut self, ui: &mut egui::Ui) {
        let here = self.ui.plugins_open && self.plugins.program_page.is_none();
        let updates = self.plugins.plugin_updates();
        let tip = if updates > 0 { format!("Apps ({updates} to update)") } else { "Apps: programs and add-ons for Pyr".to_string() };
        if self.rail_place(ui, here && self.plugins.page == Page::Plugins, updates, &tip, icons::puzzle).clicked() {
            self.open_place(Page::Plugins);
        }
        let updates = self.plugins.skin_updates();
        let tip = if updates > 0 { format!("Skins ({updates} to update)") } else { "Skins: change how Pyr looks".to_string() };
        let skins = self.rail_place(ui, here && self.plugins.page == Page::Skins, updates, &tip, icons::palette_mono);
        if skins.clicked() {
            self.open_place(Page::Skins);
        } else if skins.hovered() && !here {
            // (The pointer's on its way to a click: the cards' pictures are unpacked by the time it comes.)
            self.dress_ahead(ui.ctx());
        }
        self.program_buttons(ui);
    }

    /// Opens the Plugins or Skins page (the list fetched again if it's old).
    pub(crate) fn open_place(&mut self, page: Page) {
        self.plugins.dressing = (page == Page::Skins).then(std::time::Instant::now);
        self.ui.plugins_open = true;
        self.ui.home = false;
        self.plugins.program_page = None;
        self.plugins.page = page;
        self.plugins.refresh(false);
    }

    /// Programs open inside Pyr, in the rail under Plugins: click one to go to it.
    fn program_buttons(&mut self, ui: &mut egui::Ui) {
        let open: Vec<(String, String, bool)> = self.plugins.programs.open.iter().map(|p| (p.id.clone(), p.name.clone(), p.popped)).collect();
        for (id, name, popped) in open {
            ui.add_space(8.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::click());
            let on = self.ui.plugins_open && self.plugins.program_page.as_deref() == Some(id.as_str());
            let hot = on || resp.hovered();
            ui.painter().rect_filled(rect, CornerRadius::same(if hot { 16 } else { 24 }), if hot { theme::ELEV2() } else { theme::ELEV() });
            let mut icon_ui = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(8.0)));
            self.plugin_icon(&mut icon_ui, &id, Kind::Program, 32.0);
            if hot {
                let pill = Rect::from_center_size(egui::pos2(ui.max_rect().left() + 2.0, rect.center().y), vec2(4.0, if on { 40.0 } else { 20.0 }));
                ui.painter().rect_filled(pill, crate::theme::r(2), theme::TEXT());
            }
            // A green dot: it's running.
            let c = rect.right_bottom() - vec2(6.0, 6.0);
            ui.painter().circle_filled(c, 7.0, theme::RAIL());
            ui.painter().circle_filled(c, 5.0, theme::ONLINE());
            let tip = if popped { format!("{name} (in its own window)") } else { name.clone() };
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip);
            if resp.clicked() {
                self.show_program(&id);
            }
            resp.context_menu(|ui| {
                crate::menu::style(ui);
                if popped {
                    if cfg!(windows) && crate::menu::item(ui, crate::icons::window, "Bring into Pyr").clicked() {
                        self.plugins.programs.pop_in(&id);
                        self.show_program(&id);
                        ui.close();
                    }
                } else if crate::menu::item(ui, crate::icons::pop_out, "Pop out").clicked() {
                    self.plugins.programs.pop_out(&id);
                    ui.close();
                }
                if crate::menu::danger_item(ui, crate::icons::close, format!("Close {name}")).clicked() {
                    self.plugins.programs.close(&id);
                    ui.close();
                }
            });
        }
    }

    /// Shows a program's page (where it is, inside Pyr).
    pub(crate) fn show_program(&mut self, id: &str) {
        self.ui.plugins_open = true;
        self.ui.home = false;
        self.plugins.program_page = Some(id.to_string());
    }

    /// A program's page: its name and buttons along the top, and the program itself under them
    /// (its own window, kept right there: see `programs`).
    pub(crate) fn program_page(&mut self, ctx: &egui::Context, id: &str) {
        let Some((name, ready, slow, popped, hung)) = self.plugins.programs.get(id).map(|p| (p.name.clone(), p.ready(), p.slow(), p.popped, p.hung())) else {
            self.plugins.program_page = None;
            return;
        };
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::STAGE())).show(ctx, |ui| {
            egui::TopBottomPanel::top("program-header")
                .exact_height(48.0)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(theme::MAIN()).inner_margin(egui::Margin::symmetric(16, 0)))
                .show_inside(ui, |ui| {
                    ui.horizontal_centered(|ui| {
                        self.plugin_icon(ui, id, Kind::Program, 26.0);
                        ui.add_space(4.0);
                        ui.label(RichText::new(&name).font(theme::bold_font(15.5)).color(theme::TEXT()));
                        // (Its window over the page can't say so itself.)
                        if hung {
                            ui.add_space(6.0);
                            ui.label(RichText::new("isn't responding · Close ends it").size(13.0).color(theme::LIVE()));
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let close = if hung { format!("End {name}: it isn't responding") } else { format!("Close {name}") };
                            if ui.button("Close").on_hover_text(close).clicked() {
                                self.plugins.programs.close(id);
                            }
                            if cfg!(windows) {
                                if popped {
                                    if ui.button("Bring into Pyr").clicked() {
                                        self.plugins.programs.pop_in(id);
                                    }
                                } else if ui.button("Pop out").on_hover_text(format!("{name} in a window of its own")).clicked() {
                                    self.plugins.programs.pop_out(id);
                                }
                            }
                        });
                    });
                    let r = ui.max_rect();
                    ui.painter().line_segment([egui::pos2(r.left() - 16.0, r.bottom()), egui::pos2(r.right() + 16.0, r.bottom())], Stroke::new(1.0f32, theme::SHADOW_LINE()));
                });
            egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::STAGE())).show_inside(ui, |ui| {
                let area = ui.max_rect();
                let c = area.center();
                let say = |ui: &egui::Ui, y: f32, text: &str, col: Color32, size: f32| {
                    ui.painter().text(egui::pos2(c.x, c.y + y), egui::Align2::CENTER_CENTER, text, theme::font(size), col);
                };
                if popped {
                    say(ui, -10.0, &format!("{name} is open in a window of its own."), theme::MUTED(), 15.0);
                    say(ui, 14.0, "Bring it back in with the button at the top.", theme::DIM(), 13.0);
                    return;
                }
                // Where the program goes (it shows over this once its window is found): clear of
                // the window's edges, so Pyr can still be resized from them (0.16.13).
                self.ui.program_area = Some(crate::titlebar::clear_of_edges(ui.ctx(), area));
                if !ready {
                    let t = ui.input(|i| i.time) as f32;
                    icons::refresh(ui.painter(), Rect::from_center_size(egui::pos2(c.x, c.y - 30.0), vec2(28.0, 28.0)), theme::MUTED(), t * 5.0);
                    say(ui, 10.0, &format!("Opening {name}…"), theme::MUTED(), 15.0);
                    if slow {
                        say(ui, 34.0, "This is taking a while. If it opened in a window of its own, it'll stay there.", theme::DIM(), 13.0);
                    }
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
                }
            });
        });
    }

    /// A plugin's folder or .zip, chosen (or dropped) to send in: gathered and checked, and shown
    /// in the form on Make your own.
    pub(crate) fn plugin_chosen(&mut self, path: &std::path::Path) {
        let gathered = source::gather(path);
        // (Also called while a frame reads the state, for a folder dropped on the page: a second
        // plain read there would wait behind a writer that waits for the first.)
        let (author, sends_before) = {
            let st = self.engine.shared.state.read_recursive();
            (st.my_name.clone(), st.plugin_sends_done)
        };
        self.plugins.form = Some(SubmitForm { gathered, author, contact: String::new(), agree: false, sends_before, scroll: true });
        self.plugins.tab = Tab::Make;
    }

    /// A folder or .zip dragged onto Make your own: what it's for while it's held over the
    /// window, and checked for sending when it's let go.
    fn plugin_drops(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let screen = ctx.content_rect();
            egui::Area::new(egui::Id::new("plugin-drop")).order(egui::Order::Foreground).fixed_pos(screen.min).interactable(false).show(ctx, |ui| {
                let (r, _) = ui.allocate_exact_size(screen.size(), Sense::hover());
                ui.painter().rect_filled(r, CornerRadius::ZERO, Color32::from_black_alpha(160));
                let b = Rect::from_center_size(r.center(), vec2(460.0, 120.0));
                ui.painter().rect_filled(b, crate::theme::r(14), theme::EMBER());
                let ink = Color32::from_rgb(0x1b, 0x14, 0x11);
                ui.painter().text(b.center() - vec2(0.0, 12.0), egui::Align2::CENTER_CENTER, "Drop it to check it for sending", theme::bold_font(20.0), ink);
                ui.painter().text(b.center() + vec2(0.0, 18.0), egui::Align2::CENTER_CENTER, "an app's folder, or a .zip of it", theme::font(14.0), Color32::from_rgb(0x3a, 0x22, 0x14));
            });
        }
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if let Some(path) = dropped.iter().find_map(|f| f.path.clone()) {
            self.plugin_chosen(&path);
        }
    }

    /// The Plugins page, or the Skins page.
    pub(crate) fn plugins_page(&mut self, ctx: &egui::Context, st: &AppState, acts: &mut Vec<Act>) {
        if self.plugins.page == Page::Skins {
            return self.skins_page(ctx, st, acts);
        }
        if self.plugins.tab == Tab::Make {
            self.plugin_drops(ctx);
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::panel(theme::MAIN(), true)).inner_margin(egui::Margin::symmetric(28, 20))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
                ui.painter().rect_filled(r, crate::theme::r(10), theme::ELEV());
                icons::puzzle(ui.painter(), r.shrink(8.0), theme::EMBER());
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Apps").font(theme::bold_font(22.0)).color(theme::TEXT()));
                    ui.label(RichText::new("Programs and add-ons from the Pyr Library, each one built from its source after someone looked at it.").color(theme::MUTED()));
                });
            });
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                let installed = self.plugins.installed.plugins.len() + st.settings.poker_installed as usize;
                for (tab, label) in [(Tab::Library, "Library".to_string()), (Tab::Installed, format!("Installed ({installed})")), (Tab::Make, "Make your own".to_string())] {
                    let selected = self.plugins.tab == tab;
                    if ui.add(egui::Button::selectable(selected, RichText::new(label).font(theme::bold_font(14.0))).min_size(vec2(0.0, 30.0))).clicked() {
                        self.plugins.tab = tab;
                        self.plugins.detail = None;
                    }
                }
                if self.plugins.tab == Tab::Library && self.plugins.detail.is_none() {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.plugins.fetching() {
                            ui.spinner();
                        } else if ui.button("Refresh").on_hover_text("Get the latest list from the Pyr Library").clicked() {
                            self.plugins.refresh(true);
                        }
                        ui.add(egui::TextEdit::singleline(&mut self.plugins.search).hint_text("Search apps").desired_width(220.0));
                    });
                }
            });
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(8.0);
            self.ui.glide.scrolls(egui::ScrollArea::vertical().auto_shrink([false, false])).show(ui, |ui| {
                match self.plugins.tab {
                    Tab::Library => match self.plugins.detail.clone() {
                        Some(id) => self.plugin_detail(ui, &id, st, acts),
                        None => self.library_grid(ui, st, acts),
                    },
                    Tab::Installed => self.installed_list(ui, st, acts),
                    Tab::Make => self.make_your_own(ui, st, acts),
                }
                self.ui.glide.here(ui, "apps");
            });
        });
    }

    /// The Skins page: the Gallery of the Pyr Library's skins, the ones that are yours, and
    /// making your own.
    fn skins_page(&mut self, ctx: &egui::Context, st: &AppState, acts: &mut Vec<Act>) {
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::panel(theme::MAIN(), true)).inner_margin(egui::Margin::symmetric(28, 20))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
                ui.painter().rect_filled(r, crate::theme::r(10), theme::ELEV());
                icons::palette_mono(ui.painter(), r.shrink(8.0), theme::EMBER());
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Skins").font(theme::bold_font(22.0)).color(theme::TEXT()));
                    ui.label(RichText::new("Change how Pyr looks: its colors, a picture behind it, its fonts, sounds, mouse pointer and audio visualizer. Skins have no code, and Pyr checks every file first.").color(theme::MUTED()));
                });
            });
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                let yours = self.plugins.skins.skins.len() + 1;
                for (tab, label) in [(SkinsTab::Gallery, "Gallery".to_string()), (SkinsTab::Yours, format!("Yours ({yours})")), (SkinsTab::Make, "Make your own".to_string())] {
                    let selected = self.plugins.skins_tab == tab;
                    if ui.add(egui::Button::selectable(selected, RichText::new(label).font(theme::bold_font(14.0))).min_size(vec2(0.0, 30.0))).clicked() {
                        self.plugins.skins_tab = tab;
                        self.plugins.skin_detail = None;
                    }
                }
                if self.plugins.skins_tab == SkinsTab::Gallery && self.plugins.skin_detail.is_none() {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.plugins.fetching() {
                            ui.spinner();
                        } else if ui.button("Refresh").on_hover_text("Get the latest list from the Pyr Library").clicked() {
                            self.plugins.refresh(true);
                        }
                        ui.add(egui::TextEdit::singleline(&mut self.plugins.skins_search).hint_text("Search skins").desired_width(220.0));
                    });
                }
            });
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(8.0);
            self.ui.glide.scrolls(egui::ScrollArea::vertical().id_salt("skins-page").auto_shrink([false, false])).show(ui, |ui| {
                match self.plugins.skins_tab {
                    SkinsTab::Gallery => match self.plugins.skin_detail.clone() {
                        Some(id) => self.skin_detail(ui, &id, st, acts),
                        None => self.skins_gallery(ui, st, acts),
                    },
                    SkinsTab::Yours => {
                        ui.set_max_width(980.0);
                        self.yours_list(ui, st, acts);
                    }
                    SkinsTab::Make => self.make_skin(ui, st, acts),
                }
                self.ui.glide.here(ui, "skins");
            });
        });
    }

    /// Every skin in the Pyr Library, as big pictures.
    fn skins_gallery(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>) {
        if !self.library_state(ui) {
            return;
        }
        let Some(lib) = self.plugins.library.clone() else { return };
        let favorites = &st.settings.library_favorites;
        let sort = if st.settings.library_sort.is_empty() { "favorites" } else { st.settings.library_sort.as_str() };
        ui.horizontal_wrapped(|ui| {
            for (only, label) in [(false, "All"), (true, "★ Favorites")] {
                if ui.add(egui::Button::selectable(self.plugins.skins_favorites == only, label)).clicked() {
                    self.plugins.skins_favorites = only;
                }
            }
            if let Some(a) = self.plugins.skins_author.clone() {
                ui.add_space(6.0);
                if ui.add(egui::Button::new(RichText::new(format!("by {a}  ✕")).color(theme::TEXT())).fill(theme::ELEV2())).on_hover_text("Show everyone's").clicked() {
                    self.plugins.skins_author = None;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| Self::sort_box(ui, sort, acts));
        });
        ui.add_space(10.0);
        let q = self.plugins.skins_search.trim().to_lowercase();
        let key = |s: &SkinEntry| format!("skin:{}", s.id);
        let mut shown: Vec<SkinEntry> = lib.skins.clone();
        shown.retain(|s| {
            let fav_ok = !self.plugins.skins_favorites || favorites.contains(&key(s));
            let author_ok = self.plugins.skins_author.as_ref().is_none_or(|a| s.author.eq_ignore_ascii_case(a));
            let text_ok = q.is_empty() || format!("{} {} {} {}", s.name, s.summary, s.author, s.description).to_lowercase().contains(&q);
            fav_ok && author_ok && text_ok
        });
        let by_name = |a: &SkinEntry, b: &SkinEntry| a.name.to_lowercase().cmp(&b.name.to_lowercase());
        match sort {
            "name" => shown.sort_by(by_name),
            "author" => shown.sort_by(|a, b| (a.author.is_empty(), a.author.to_lowercase()).cmp(&(b.author.is_empty(), b.author.to_lowercase())).then(by_name(a, b))),
            "newest" => shown.sort_by(|a, b| b.updated.cmp(&a.updated).then(by_name(a, b))),
            _ => shown.sort_by(|a, b| (!favorites.contains(&key(a))).cmp(&!favorites.contains(&key(b))).then(by_name(a, b))),
        }
        if shown.is_empty() {
            let why = if !q.is_empty() {
                "Nothing matches that."
            } else if self.plugins.skins_favorites {
                "No favorites yet: star a skin to keep it here."
            } else {
                "No skins in the Pyr Library yet."
            };
            ui.label(RichText::new(why).color(theme::MUTED()));
            return;
        }
        let (cols, card_w) = gallery_cards(ui.available_width());
        self.plugins.card_side = Some(picture_side(ui.ctx(), card_picture(card_w)));
        self.dressed(&shown);
        for row in shown.chunks(cols) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = GALLERY_GAP;
                for s in row {
                    self.skin_card(ui, s, card_w, st, acts);
                }
            });
            ui.add_space(GALLERY_GAP);
        }
    }

    /// (0.16.29) Has the Gallery's pictures unpacked before it's opened, as big as its cards will show them.
    fn dress_ahead(&mut self, ctx: &egui::Context) {
        let Some(lib) = &self.plugins.library else { return };
        let ids: Vec<String> = lib.skins.iter().map(|s| s.id.clone()).collect();
        let side = self.plugins.card_side.unwrap_or_else(|| {
            // (What's left of the window beside the rail and the page's own edges.)
            picture_side(ctx, card_picture(gallery_cards(ctx.content_rect().width() - 72.0 - 56.0).1))
        });
        if ids.iter().any(|id| !self.plugins.icons.contains_key(&format!("skin:{id}"))) {
            self.plugins.fetch_icons();
        }
        for id in ids {
            self.skin_texture(ctx, &id, side);
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }

    /// How long the Gallery's pictures took to be there, once they all are (`pyr.log`: how it's measured).
    fn dressed(&mut self, shown: &[SkinEntry]) {
        let Some(since) = self.plugins.dressing else { return };
        let side = self.plugins.card_side.unwrap_or(0);
        let left = shown.iter().filter(|s| self.plugins.icons.get(&format!("skin:{}", s.id)).is_none_or(|h| !self.images.has(&skin_key(&s.id, h, side)))).count();
        if left == 0 {
            tracing::info!("skins: {} pictures there {} ms after the page was opened", shown.len(), since.elapsed().as_millis());
            self.plugins.dressing = None;
        } else if since.elapsed() > std::time::Duration::from_secs(60) {
            self.plugins.dressing = None;
        }
    }

    /// A skin in the Gallery: its picture, its name and who made it, what it is, and its buttons.
    fn skin_card(&mut self, ui: &mut egui::Ui, s: &SkinEntry, card_w: f32, st: &AppState, acts: &mut Vec<Act>) {
        let key = format!("skin:{}", s.id);
        let favorite = st.settings.library_favorites.contains(&key);
        let wearing = st.settings.skin == s.id;
        let mut open = false;
        // (Senses clicks behind the card's own buttons, which are registered after it.)
        let card = ui.scope_builder(
            egui::UiBuilder::new().id_salt(("skin-card", &s.id)).layout(egui::Layout::top_down(egui::Align::Min)).sense(Sense::click()),
            |ui| {
                let hovered = ui.response().hovered();
                let stroke = if wearing {
                    theme::EMBER()
                } else if hovered {
                    theme::ELEV2().gamma_multiply(1.6)
                } else {
                    theme::LINE()
                };
                egui::Frame::new().fill(theme::ELEV()).stroke(Stroke::new(if wearing { 1.5f32 } else { 1.0 }, stroke)).corner_radius(14).inner_margin(10).show(ui, |ui| {
                    card_visuals(ui);
                    let pic = card_picture(card_w);
                    let inner = pic.x;
                    ui.set_width(inner);
                    let top_left = ui.cursor().min;
                    self.skin_picture(ui, &s.id, pic);
                    if wearing {
                        let r = Rect::from_min_size(top_left + vec2(8.0, 8.0), vec2(82.0, 22.0));
                        ui.painter().rect_filled(r, crate::theme::r(11), theme::EMBER());
                        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "✓ Wearing", theme::bold_font(11.5), theme::on_ember());
                    }
                    ui.add_space(8.0);
                    // The words under the picture, a little in from its edges (laid out top to
                    // bottom, so the summary wraps instead of stretching the card).
                    egui::Frame::new().inner_margin(egui::Margin::symmetric(4, 0)).show(ui, |ui| {
                        ui.set_width(inner - 8.0);
                        let text_top = ui.min_rect().top();
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.set_max_width(inner - 44.0);
                                ui.add(egui::Label::new(RichText::new(&s.name).font(theme::bold_font(17.0)).color(theme::TEXT())).truncate());
                                self.author_link(ui, &s.author);
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                                if star_button(ui, favorite).clicked() {
                                    acts.push(Act::ToggleFavorite(key.clone()));
                                }
                            });
                        });
                        ui.add_space(6.0);
                        let mut job = egui::text::LayoutJob::simple(s.summary.clone(), egui::TextStyle::Body.resolve(ui.style()), theme::BODY(), inner - 8.0);
                        job.wrap.max_rows = 2;
                        ui.add(egui::Label::new(job).wrap());
                        // The buttons line up across a row of cards, whatever the summaries' lengths.
                        let used = ui.min_rect().bottom() - text_top;
                        ui.add_space((96.0 - used).max(8.0));
                        ui.horizontal(|ui| {
                            ui.set_min_height(30.0);
                            let update = self.plugins.skins.get(&s.id).is_some_and(|i| self.plugins.skin_update_for(i).is_some());
                            if !update {
                                ui.label(RichText::new(format!("{} · {}", s.version, size_text(s.size()))).size(12.5).color(theme::DIM()));
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("Details").clicked() {
                                    open = true;
                                }
                                self.skin_action(ui, s, st, acts);
                            });
                        });
                    });
                });
            },
        );
        if open || card.response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.plugins.skin_detail = Some(s.id.clone());
        }
    }

    /// Making a skin: with Claude, or by hand (a folder tried as it's made), and what was sent in.
    fn make_skin(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>) {
        ui.set_max_width(760.0);
        ui.label(RichText::new("Make a skin with Claude").font(theme::bold_font(17.0)).color(theme::TEXT()));
        ui.add_space(2.0);
        ui.add(
            egui::Label::new(
                RichText::new(
                    "Skins change Pyr's colors, put a picture behind it, and bring fonts and sounds of their own. Set up the Claude connector, \
                     then ask Claude to make you one: it shows it to you right here as it goes, and sends it in for the Pyr Library under your \
                     name. Once it's approved, anyone can wear it.",
                )
                .color(theme::MUTED()),
            )
            .wrap(),
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.add(theme::primary_button("Set up the Claude connector…")).clicked() {
                self.ui.dialog = Some(Dialog::Settings { tab: 6 });
            }
            if ui.button("Try a skin folder…").on_hover_text("A skin you're making yourself: Pyr wears it until you stop, and again whenever you save a change").clicked() {
                crate::images::pick_folder_async(crate::images::FolderFor::TrySkin, "Choose the skin's folder (with its skin.json)", ui.ctx());
            }
            if ui.add(egui::Button::new(RichText::new("How skins are made").color(theme::LINK())).frame(false)).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(SKINS_URL));
            }
        });
        ui.add_space(22.0);
        self.sent_in_list(ui, st, acts, true);
    }

    pub(crate) fn plugin_icon(&mut self, ui: &mut egui::Ui, id: &str, kind: Kind, side: f32) {
        let (r, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
        let key = format!("plugin-icon:{id}");
        if self.images.failed(&key) {
            // (Damaged on the disk: it's got again.)
            self.images.forget(&key);
            self.plugins.lost_picture(id);
        }
        let bytes = self.plugins.icons.get(id).map(|h| h.whole.clone());
        let tex = bytes.and_then(|b| self.images.get(ui.ctx(), &key, Some(b), 128).frame(0.0));
        match tex {
            Some((tex, _)) => {
                ui.painter().image(tex, r, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
            }
            None => {
                ui.painter().rect_filled(r, CornerRadius::same((side / 4.5) as u8), theme::ELEV2());
                let c = if kind == Kind::Program { Color32::from_rgb(0xb9, 0xc2, 0xff) } else { theme::EMBER2() };
                icons::puzzle(ui.painter(), r.shrink(side * 0.24), c);
            }
        }
    }

    /// The button for a plugin: Install, Open, Update, or how far along it is.
    fn plugin_action(&mut self, ui: &mut egui::Ui, e: &Entry, acts: &mut Vec<Act>) {
        if let Some((done, total)) = self.plugins.progress(&e.id) {
            ui.add(egui::ProgressBar::new(done as f32 / total.max(1) as f32).desired_width(120.0).show_percentage());
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
            return;
        }
        let installed = self.plugins.installed.get(&e.id).cloned();
        let available = !e.files_for(super::install::os()).is_empty();
        // (Linux) A Windows program: it plays through Wine (0.16.4, see `wine`).
        let wine = !available && super::install::through_wine(e);
        match installed {
            None if wine && super::wine::find().is_some() => {
                ui.vertical(|ui| {
                    let tip = format!("{} is made for Windows: on Linux it plays through Wine, in its own window.", e.name);
                    if ui.add(theme::primary_button("Install").min_size(vec2(92.0, 30.0))).on_hover_text(tip).clicked() {
                        self.plugins.install(e);
                    }
                    ui.label(RichText::new("Plays through Wine").size(11.5).color(theme::DIM()));
                });
            }
            None if wine => {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Windows only: needs Wine here").color(theme::DIM()));
                    let how = super::wine::how_to_install();
                    // ("Install Wine: sudo pacman -S wine", or "Install Wine with your system's package manager".)
                    let how = match how.strip_prefix("install Wine") {
                        Some(rest) => format!("Install Wine{rest}"),
                        None => format!("Install Wine: {how}"),
                    };
                    ui.label(RichText::new(how).size(11.5).color(theme::DIM()));
                });
            }
            None if !available => {
                let only = match (e.windows.is_empty(), e.linux.is_empty()) {
                    (false, true) => "Windows only for now",
                    (true, false) => "Linux only for now",
                    _ => "Not for this system yet",
                };
                ui.label(RichText::new(only).color(theme::DIM()));
            }
            None => {
                if ui.add(theme::primary_button("Install").min_size(vec2(92.0, 30.0))).clicked() {
                    self.plugins.install(e);
                }
            }
            Some(p) => {
                if self.ui.program_updates.iter().any(|u| u.id == e.id) {
                    ui.label(RichText::new("Closing it to update").color(theme::DIM()));
                } else if self.plugins.update_for(&p).is_some() {
                    // A program that's open is closed, updated and opened again (0.13.27):
                    // Windows won't replace a program while it runs.
                    let open = p.kind == Kind::Program && self.plugins.programs.get(&e.id).is_some();
                    let label = if open { format!("Close and update to {}", e.version) } else { format!("Update to {}", e.version) };
                    if ui.add(theme::primary_button(&label).min_size(vec2(92.0, 30.0))).clicked() {
                        if open {
                            acts.push(Act::UpdateProgram(e.id.clone()));
                        } else {
                            self.plugins.install(e);
                        }
                    }
                }
                match p.kind {
                    Kind::Program => {
                        if ui.add(egui::Button::new("Open").min_size(vec2(72.0, 30.0))).clicked() {
                            acts.push(Act::PluginOpen(e.id.clone()));
                        }
                    }
                    Kind::Addon => {
                        let running = self.plugins.addons.contains_key(&e.id);
                        if running && ui.add(egui::Button::new("Open panel").min_size(vec2(92.0, 30.0))).clicked() {
                            acts.push(Act::AddonPanel(e.id.clone()));
                        }
                        if !running {
                            ui.label(RichText::new(if p.enabled { "Starting…" } else { "Off" }).color(theme::DIM()));
                        }
                    }
                }
            }
        }
    }

    /// The list isn't here: why, and a way to try again. False when there's nothing to show.
    fn library_state(&mut self, ui: &mut egui::Ui) -> bool {
        if self.plugins.library.is_none() {
            if self.plugins.fetching() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Getting the list from the Pyr Library…").color(theme::MUTED()));
                });
            } else {
                let why = self.plugins.library_error.clone().unwrap_or_else(|| "The list hasn't been fetched yet.".into());
                note(ui, &format!("Couldn't get the Pyr Library's list: {why}"), true);
                ui.add_space(8.0);
                if ui.button("Try again").clicked() {
                    self.plugins.refresh(true);
                }
            }
            return false;
        }
        if let Some(e) = &self.plugins.library_error {
            note(ui, &format!("Showing the list from before: {e}"), false);
            ui.add_space(8.0);
        }
        true
    }

    /// The sort box (shared by the Plugins and Skins pages).
    fn sort_box(ui: &mut egui::Ui, sort: &str, acts: &mut Vec<Act>) {
        let label = |s: &str| match s {
            "name" => "Name",
            "author" => "Author",
            "newest" => "Newest",
            _ => "Favorites first",
        };
        egui::ComboBox::from_id_salt("library-sort").selected_text(format!("Sort: {}", label(sort))).width(170.0).show_ui(ui, |ui| {
            for by in ["favorites", "name", "author", "newest"] {
                if ui.selectable_label(sort == by, label(by)).clicked() && sort != by {
                    acts.push(Act::SortLibrary(by.to_string()));
                }
            }
        });
    }

    fn library_grid(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>) {
        if !self.library_state(ui) {
            return;
        }
        let Some(lib) = self.plugins.library.clone() else { return };
        // What to show, and in what order.
        let favorites = &st.settings.library_favorites;
        let sort = if st.settings.library_sort.is_empty() { "favorites" } else { st.settings.library_sort.as_str() };
        ui.horizontal_wrapped(|ui| {
            for (show, label) in [(Show::All, "All"), (Show::Programs, "Programs"), (Show::Addons, "Add-ons"), (Show::Favorites, "★ Favorites")] {
                if ui.add(egui::Button::selectable(self.plugins.show == show, label)).clicked() {
                    self.plugins.show = show;
                }
            }
            if let Some(a) = self.plugins.author.clone() {
                ui.add_space(6.0);
                if ui.add(egui::Button::new(RichText::new(format!("by {a}  ✕")).color(theme::TEXT())).fill(theme::ELEV2())).on_hover_text("Show everyone's").clicked() {
                    self.plugins.author = None;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| Self::sort_box(ui, sort, acts));
        });
        ui.add_space(10.0);
        let q = self.plugins.search.trim().to_lowercase();
        let mut shown: Vec<Entry> = lib.plugins.clone();
        // (Retired: Pyr Casino deals poker itself now.)
        shown.retain(|e| !RETIRED.contains(&e.id.as_str()) && !e.name.eq_ignore_ascii_case("Firelit Poker"));
        shown.retain(|e| {
            let kind_ok = match self.plugins.show {
                Show::All => true,
                Show::Programs => e.kind == Kind::Program,
                Show::Addons => e.kind == Kind::Addon,
                Show::Favorites => favorites.contains(&e.id),
            };
            let author_ok = self.plugins.author.as_ref().is_none_or(|a| e.author.eq_ignore_ascii_case(a));
            let text_ok = q.is_empty() || format!("{} {} {} {}", e.name, e.summary, e.author, e.description).to_lowercase().contains(&q);
            kind_ok && author_ok && text_ok
        });
        // Pyr Casino, Pyr's own, a card among the rest.
        let casino = match self.plugins.show {
            Show::All | Show::Programs => true,
            Show::Addons => false,
            Show::Favorites => favorites.iter().any(|f| f == CASINO_ID),
        } && self.plugins.author.as_ref().is_none_or(|a| a.eq_ignore_ascii_case(CASINO_AUTHOR))
            && (q.is_empty() || format!("pyr casino poker {CASINO_SUMMARY} hold'em omaha cards slots blackjack craps baccarat bonfire").to_lowercase().contains(&q));
        let mut items: Vec<Item> = shown.into_iter().map(Item::Plugin).collect();
        if casino {
            items.push(Item::Casino);
        }
        let by_name = |a: &Item, b: &Item| a.name().to_lowercase().cmp(&b.name().to_lowercase());
        match sort {
            "name" => items.sort_by(by_name),
            "author" => items.sort_by(|a, b| (a.author().is_empty(), a.author().to_lowercase()).cmp(&(b.author().is_empty(), b.author().to_lowercase())).then(by_name(a, b))),
            "newest" => items.sort_by(|a, b| b.updated().cmp(&a.updated()).then(by_name(a, b))),
            _ => items.sort_by(|a, b| (!favorites.iter().any(|f| f == a.id())).cmp(&!favorites.iter().any(|f| f == b.id())).then(by_name(a, b))),
        }
        if items.is_empty() {
            let why = match (self.plugins.show, q.is_empty()) {
                (_, false) => "Nothing matches that.",
                (Show::Favorites, _) => "No favorites yet: star an app to keep it here.",
                _ => "The library is empty for now.",
            };
            ui.label(RichText::new(why).color(theme::MUTED()));
            return;
        }
        let width = ui.available_width();
        let cols = ((width + 12.0) / 340.0).floor().max(1.0) as usize;
        let card_w = (width - 12.0 * (cols as f32 - 1.0)) / cols as f32;
        // Card content height: the summary gets up to three lines, and the buttons sit at the bottom.
        const CARD_H: f32 = 172.0;
        for row in items.chunks(cols) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                for item in row {
                    let e = match item {
                        Item::Casino => {
                            self.casino_card(ui, st, acts, card_w, CARD_H, favorites.iter().any(|f| f == CASINO_ID));
                            continue;
                        }
                        Item::Plugin(e) => e,
                    };
                    let mut open = false;
                    // A Ui that senses clicks behind the card's own buttons (it's registered before them),
                    // laid out top to bottom (a Frame takes its parent's layout, and this row's is sideways).
                    let card = ui.scope_builder(
                        egui::UiBuilder::new().id_salt(("plugin-card", &e.id)).layout(egui::Layout::top_down(egui::Align::Min)).sense(Sense::click()),
                        |ui| {
                            let hovered = ui.response().hovered();
                            let stroke = if hovered { theme::ELEV2().gamma_multiply(1.6) } else { theme::LINE() };
                            egui::Frame::new().fill(theme::ELEV()).stroke(Stroke::new(1.0f32, stroke)).corner_radius(12).inner_margin(16).show(ui, |ui| {
                                card_visuals(ui);
                                ui.set_width(card_w - 34.0);
                                let top = ui.min_rect().top();
                                ui.horizontal(|ui| {
                                    self.plugin_icon(ui, &e.id, e.kind, 48.0);
                                    ui.add_space(4.0);
                                    ui.vertical(|ui| {
                                        ui.set_max_width(ui.available_width() - 30.0);
                                        ui.add(egui::Label::new(RichText::new(&e.name).font(theme::bold_font(17.0)).color(theme::TEXT())).truncate());
                                        ui.horizontal(|ui| {
                                            kind_pill(ui, e.kind);
                                            self.author_link(ui, &e.author);
                                        });
                                    });
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                                        if star_button(ui, favorites.contains(&e.id)).clicked() {
                                            acts.push(Act::ToggleFavorite(e.id.clone()));
                                        }
                                    });
                                });
                                ui.add_space(10.0);
                                let mut job = egui::text::LayoutJob::simple(e.summary.clone(), egui::TextStyle::Body.resolve(ui.style()), theme::BODY(), ui.available_width());
                                job.wrap.max_rows = 3;
                                ui.label(job);
                                let used = ui.min_rect().bottom() - top;
                                ui.add_space((CARD_H - 30.0 - used).max(10.0));
                                ui.horizontal(|ui| {
                                    ui.set_min_height(30.0);
                                    let size = e.size_for(super::install::os()).max(e.wasm.as_ref().map(|w| w.size).unwrap_or(0));
                                    // (With an update to offer, its button says the version, and
                                    // there's no room for this as well.)
                                    let update = self.plugins.installed.get(&e.id).is_some_and(|p| self.plugins.update_for(p).is_some());
                                    if !update {
                                        ui.label(RichText::new(if size > 0 { format!("{} · {}", e.version, size_text(size)) } else { e.version.clone() }).size(12.5).color(theme::DIM()));
                                    }
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.button("Details").clicked() {
                                            open = true;
                                        }
                                        self.plugin_action(ui, e, acts);
                                    });
                                });
                            });
                        },
                    );
                    if open || card.response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.plugins.detail = Some(e.id.clone());
                    }
                }
            });
            ui.add_space(12.0);
        }
    }

    /// Pyr Casino's card in the Library grid, like any other: its mark, its name, BUILT IN, what
    /// it is, and Install or Remove (it's part of Pyr: installing it puts it in the channel list
    /// of each server that has it).
    fn casino_card(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>, card_w: f32, card_h: f32, starred: bool) {
        let installed = st.settings.poker_installed;
        ui.scope_builder(egui::UiBuilder::new().id_salt("plugin-card-casino").layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
            egui::Frame::new().fill(theme::ELEV()).stroke(Stroke::new(1.0f32, theme::LINE())).corner_radius(12).inner_margin(16).show(ui, |ui| {
                card_visuals(ui);
                ui.set_width(card_w - 34.0);
                let top = ui.min_rect().top();
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::hover());
                    ui.painter().rect_filled(r, CornerRadius::same(11), theme::ELEV2());
                    crate::poker::mark::icon(ui.painter(), r.center(), r.shrink(10.0).width(), theme::EMBER2());
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.set_max_width(ui.available_width() - 30.0);
                        ui.add(egui::Label::new(RichText::new("Pyr Casino").font(theme::bold_font(17.0)).color(theme::TEXT())).truncate());
                        ui.horizontal(|ui| {
                            pill(ui, "BUILT IN", Color32::from_rgb(0x3a, 0x22, 0x12), theme::EMBER2());
                            ui.label(RichText::new(format!("by {CASINO_AUTHOR}")).size(12.5).color(theme::DIM()));
                        });
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        if star_button(ui, starred).clicked() {
                            acts.push(Act::ToggleFavorite(CASINO_ID.to_string()));
                        }
                    });
                });
                ui.add_space(10.0);
                let mut job = egui::text::LayoutJob::simple(CASINO_SUMMARY.to_string(), egui::TextStyle::Body.resolve(ui.style()), theme::BODY(), ui.available_width());
                job.wrap.max_rows = 3;
                ui.label(job);
                let used = ui.min_rect().bottom() - top;
                ui.add_space((card_h - 30.0 - used).max(10.0));
                ui.horizontal(|ui| {
                    ui.set_min_height(30.0);
                    ui.label(RichText::new("Part of Pyr").size(12.5).color(theme::DIM()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if installed {
                            if ui.button("Remove").on_hover_text("Takes it out of your channel lists (your chips stay)").clicked() {
                                acts.push(Act::InstallPoker(false));
                            }
                            ui.label(RichText::new("Installed").color(theme::ONLINE()));
                        } else if ui.add(theme::primary_button("Install").min_size(vec2(92.0, 30.0))).on_hover_text("Puts it in the channel list of each of your servers that has it").clicked() {
                            acts.push(Act::InstallPoker(true));
                        }
                    });
                });
            });
        });
    }

    /// "by <author>" under a plugin or skin: click it for everything they made (of that kind).
    fn author_link(&mut self, ui: &mut egui::Ui, author: &str) {
        if author.trim().is_empty() {
            return;
        }
        let resp = ui.add(egui::Label::new(RichText::new(format!("by {author}")).size(12.5).color(theme::MUTED())).sense(Sense::click()));
        if resp.hovered() {
            ui.painter().hline(resp.rect.x_range(), resp.rect.bottom() - 1.0, Stroke::new(1.0f32, theme::MUTED()));
        }
        let skins = self.plugins.page == Page::Skins;
        let tip = format!("Every {} by {author}", if skins { "skin" } else { "app" });
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked() {
            if skins {
                self.plugins.skins_author = Some(author.trim().to_string());
                self.plugins.skin_detail = None;
                self.plugins.skins_tab = SkinsTab::Gallery;
            } else {
                self.plugins.author = Some(author.trim().to_string());
                self.plugins.detail = None;
                self.plugins.tab = Tab::Library;
            }
        }
    }

    /// A skin's picture from the Library (or a palette while there's none).
    fn skin_picture(&mut self, ui: &mut egui::Ui, id: &str, size: egui::Vec2) {
        let (r, _) = ui.allocate_exact_size(size, Sense::hover());
        let rounding = CornerRadius::same((size.y / 4.5).min(14.0) as u8);
        let side = (size.y.min(size.x) * 0.6).min(64.0);
        self.skin_picture_in(ui, id, r, rounding, side);
    }

    /// The same, in a place that's there already: `palette` big where there's no picture to be had.
    pub(crate) fn skin_picture_in(&mut self, ui: &mut egui::Ui, id: &str, r: Rect, rounding: CornerRadius, palette: f32) {
        let tex = self.skin_texture(ui.ctx(), id, picture_side(ui.ctx(), r.size()));
        // (0.16.29) One that's there as the page opens is simply there; one that comes after fades in over its place.
        let there = ui.ctx().animate_bool_with_time(ui.id().with(("skin-picture", id)), tex.is_some(), 0.18);
        if there < 1.0 {
            ui.painter().rect_filled(r, rounding, theme::ELEV2());
            // (With none coming it has the palette.)
            if tex.is_none() && !self.plugins.coming(&format!("skin:{id}")) && !self.plugins.icons.contains_key(&format!("skin:{id}")) {
                icons::palette(ui.painter(), Rect::from_center_size(r.center(), vec2(palette, palette)));
            }
        }
        if let Some((tex, ts)) = tex {
            // Cover the box, cut evenly.
            let uv = cover_uv(ts, r.size());
            ui.painter().add(egui::epaint::RectShape::filled(r, rounding, Color32::WHITE.gamma_multiply(there)).with_texture(tex, uv));
        }
    }

    /// A skin's picture from the Library, once it's here and unpacked, `side` pixels wide or more.
    pub(crate) fn skin_texture(&mut self, ctx: &egui::Context, id: &str, side: u32) -> Option<(egui::TextureId, egui::Vec2)> {
        let key = format!("skin:{id}");
        let here = self.plugins.icons.get(&key)?.clone();
        let name = skin_key(id, &here, side);
        if self.images.failed(&name) {
            self.images.forget(&name);
            self.plugins.lost_picture(&key);
            return None;
        }
        self.images.get(ctx, &name, Some(here.for_side(side)), side).frame(0.0)
    }

    /// The button for a skin: Install, Wear, Wearing, Update, or how far along it is.
    fn skin_action(&mut self, ui: &mut egui::Ui, s: &SkinEntry, st: &AppState, acts: &mut Vec<Act>) {
        if let Some((done, total)) = self.plugins.progress(&format!("skin:{}", s.id)) {
            ui.add(egui::ProgressBar::new(done as f32 / total.max(1) as f32).desired_width(120.0).show_percentage());
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
            return;
        }
        let Some(installed) = self.plugins.skins.get(&s.id).cloned() else {
            if ui.add(theme::primary_button("Install").min_size(vec2(92.0, 30.0))).clicked() {
                acts.push(Act::InstallSkin(s.clone()));
            }
            return;
        };
        if self.plugins.skin_update_for(&installed).is_some() && ui.add(theme::primary_button(&format!("Update to {}", s.version)).min_size(vec2(92.0, 30.0))).clicked() {
            acts.push(Act::InstallSkin(s.clone()));
        }
        if st.settings.skin == s.id {
            if ui.button("Take off").on_hover_text("Back to Campfire, Pyr's own").clicked() {
                acts.push(Act::WearSkin(String::new()));
            }
            // (Not on a narrow card, over its version: its picture says so.)
            if ui.available_width() > 160.0 {
                ui.label(RichText::new("✓ Wearing").color(theme::ONLINE()));
            }
        } else if ui.add(egui::Button::new("Wear").min_size(vec2(72.0, 30.0))).clicked() {
            acts.push(Act::WearSkin(s.id.clone()));
        }
    }

    fn skin_detail(&mut self, ui: &mut egui::Ui, id: &str, st: &AppState, acts: &mut Vec<Act>) {
        let Some(s) = self.plugins.library.as_ref().and_then(|l| l.find_skin(id)).cloned() else {
            self.plugins.skin_detail = None;
            return;
        };
        ui.set_max_width(860.0);
        if ui.add(egui::Button::new(RichText::new("← All skins").color(theme::LINK())).frame(false)).clicked() {
            self.plugins.skin_detail = None;
        }
        ui.add_space(10.0);
        if self.plugins.icons.contains_key(&format!("skin:{id}")) {
            let w = ui.available_width().min(860.0);
            self.skin_picture(ui, id, vec2(w, (w * 0.5).min(380.0)));
            ui.add_space(12.0);
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new(&s.name).font(theme::bold_font(26.0)).color(theme::TEXT()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let key = format!("skin:{id}");
                if star_button(ui, st.settings.library_favorites.contains(&key)).clicked() {
                    acts.push(Act::ToggleFavorite(key));
                }
            });
        });
        ui.horizontal(|ui| {
            let mut bits = vec![format!("Version {}", s.version)];
            if !s.license.is_empty() {
                bits.push(s.license.clone());
            }
            ui.label(RichText::new(bits.join(" · ")).color(theme::MUTED()));
            self.author_link(ui, &s.author);
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            self.skin_action(ui, &s, st, acts);
            let installed = self.plugins.skins.get(id).is_some();
            if installed && self.plugins.progress(&format!("skin:{id}")).is_none() && ui.button("Remove").on_hover_text("Takes it off too, if it's on").clicked() {
                acts.push(Act::RemoveSkin(id.to_string()));
            }
        });
        ui.add_space(14.0);
        ui.label(RichText::new(&s.summary).font(theme::bold_font(15.0)).color(theme::TEXT()));
        if !s.description.is_empty() {
            ui.add_space(6.0);
            ui.add(egui::Label::new(RichText::new(&s.description).color(theme::BODY())).wrap());
        }
        ui.add_space(14.0);
        ui.label(RichText::new("WHAT IT CHANGES").font(theme::bold_font(11.5)).color(theme::DIM()));
        ui.add_space(4.0);
        // Installed: what its skin.json says. Otherwise: what its files are.
        let manifest = self
            .plugins
            .skins
            .get(id)
            .and_then(|_| std::fs::read(self.plugins.skins_dir.join(id).join(pyr_proto::skin::MANIFEST)).ok())
            .and_then(|b| serde_json::from_slice::<pyr_proto::skin::Manifest>(&b).ok());
        match manifest {
            Some(m) => skin_summary(ui, &m),
            None => {
                let files: Vec<String> = s.files.iter().filter(|f| f.path != pyr_proto::skin::MANIFEST).map(|f| format!("{} ({})", f.path, size_text(f.size))).collect();
                let text = if files.is_empty() { "Its colors.".to_string() } else { format!("Its colors, and {}.", files.join(", ")) };
                ui.add(egui::Label::new(RichText::new(text).color(theme::BODY())).wrap());
            }
        }
        ui.add_space(8.0);
        note(
            ui,
            "Skins are colors, a picture, fonts and sounds: no code. Pyr checks every file before it uses one, and you can go back to Campfire, Pyr's own, at any time (Settings → Appearance).",
            false,
        );
        if !s.review.is_empty() {
            ui.add_space(14.0);
            ui.label(RichText::new("FROM THE REVIEW").font(theme::bold_font(11.5)).color(theme::DIM()));
            ui.add_space(4.0);
            note(ui, &s.review, false);
        }
        ui.add_space(14.0);
        ui.label(RichText::new(format!("Download: {}", size_text(s.size()))).size(12.5).color(theme::DIM()));
    }

    fn plugin_detail(&mut self, ui: &mut egui::Ui, id: &str, st: &AppState, acts: &mut Vec<Act>) {
        let Some(e) = self.plugins.library.as_ref().and_then(|l| l.find(id)).cloned() else {
            // The list on its way (a plugin's page asked for before it came: Install Pyr Prop Bets
            // under a prop, say): its page once it's here.
            if self.plugins.fetching() || (self.plugins.library.is_none() && self.plugins.library_error.is_none()) {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Getting the Pyr Library…").color(theme::MUTED()));
                });
                return;
            }
            self.plugins.detail = None;
            return;
        };
        // Lines that span a wide window are hard to read.
        ui.set_max_width(860.0);
        if ui.add(egui::Button::new(RichText::new("← All apps").color(theme::LINK())).frame(false)).clicked() {
            self.plugins.detail = None;
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            self.plugin_icon(ui, &e.id, e.kind, 72.0);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(&e.name).font(theme::bold_font(26.0)).color(theme::TEXT()));
                ui.horizontal(|ui| {
                    kind_pill(ui, e.kind);
                    let mut bits = vec![format!("Version {}", e.version)];
                    if !e.license.is_empty() {
                        bits.push(e.license.clone());
                    }
                    ui.label(RichText::new(bits.join(" · ")).color(theme::MUTED()));
                    self.author_link(ui, &e.author);
                    if star_button(ui, st.settings.library_favorites.contains(&e.id)).clicked() {
                        acts.push(Act::ToggleFavorite(e.id.clone()));
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    self.plugin_action(ui, &e, acts);
                    if self.plugins.installed.get(&e.id).is_some() && self.plugins.progress(&e.id).is_none() && ui.button("Remove").clicked() {
                        self.plugins.confirm_remove = Some(e.id.clone());
                    }
                    if !e.source.is_empty() && ui.button("Source code").on_hover_text(e.source.as_str()).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(&e.source));
                    }
                });
            });
        });
        self.confirm_remove_row(ui, &e.id, acts);
        ui.add_space(14.0);
        ui.label(RichText::new(&e.summary).font(theme::bold_font(15.0)).color(theme::TEXT()));
        if !e.description.is_empty() {
            ui.add_space(6.0);
            ui.add(egui::Label::new(RichText::new(&e.description).color(theme::BODY())).wrap());
        }
        ui.add_space(14.0);
        ui.label(RichText::new("WHAT IT CAN DO").font(theme::bold_font(11.5)).color(theme::DIM()));
        ui.add_space(4.0);
        match e.kind {
            Kind::Program => note(
                ui,
                "It's a program of its own, opened from Pyr: it runs on your PC like any app you install (it isn't sandboxed). \
                 Firelit Games read its source and built it from that source; Pyr checks it's that build before opening it.",
                false,
            ),
            Kind::Addon => {
                if e.permissions.is_empty() {
                    note(ui, "Runs inside Pyr in a sandbox, and asks for nothing.", false);
                }
                for p in &e.permissions {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                        icons::tick(ui.painter(), r, theme::ONLINE());
                        ui.add(egui::Label::new(RichText::new(p.describe()).color(theme::BODY())).wrap());
                    });
                }
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Add-ons run inside Pyr in a sandbox: they can't reach your files, the internet or anything else on your PC.")
                        .size(12.5)
                        .color(theme::DIM()),
                );
            }
        }
        if !e.review.is_empty() {
            ui.add_space(14.0);
            ui.label(RichText::new("FROM THE REVIEW").font(theme::bold_font(11.5)).color(theme::DIM()));
            ui.add_space(4.0);
            note(ui, &e.review, false);
        }
        ui.add_space(14.0);
        let size = e.size_for(super::install::os());
        if size > 0 {
            ui.label(RichText::new(format!("Download: {}", size_text(size))).size(12.5).color(theme::DIM()));
        }
    }

    fn confirm_remove_row(&mut self, ui: &mut egui::Ui, id: &str, acts: &mut Vec<Act>) {
        if self.plugins.confirm_remove.as_deref() != Some(id) {
            return;
        }
        let name = self.plugins.installed.get(id).map(|p| p.name.clone()).unwrap_or_else(|| id.to_string());
        ui.add_space(8.0);
        egui::Frame::new().fill(theme::ELEV()).stroke(Stroke::new(1.0f32, theme::LIVE())).corner_radius(8).inner_margin(10).show(ui, |ui| {
            card_visuals(ui);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Remove {name} and its data from this PC?")).color(theme::TEXT()));
                if ui.add(theme::danger_button("Remove")).clicked() {
                    // (Said once the frame's done: the shared state is being read for it right
                    // now, and writing to it here would wait for that forever.)
                    acts.push(match self.plugins.uninstall(id) {
                        Ok(()) => Act::Toast(format!("{name} was removed."), false),
                        Err(e) => Act::Toast(format!("Couldn't remove {name}: {e}"), true),
                    });
                    self.plugins.confirm_remove = None;
                }
                if ui.button("Keep it").clicked() {
                    self.plugins.confirm_remove = None;
                }
            });
        });
    }

    fn installed_list(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>) {
        if let Some(tried) = self.plugins.tried.clone().filter(|t| self.plugins.addons.contains_key(t)) {
            let name = self.plugins.addons[&tried].info.name.clone();
            egui::Frame::new().fill(theme::ELEV()).stroke(Stroke::new(1.0f32, theme::EMBER2())).corner_radius(10).inner_margin(12).show(ui, |ui| {
                card_visuals(ui);
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_max_width((ui.available_width() - 220.0).max(160.0));
                        ui.label(RichText::new(format!("Trying {name}")).font(theme::bold_font(15.0)).color(theme::TEXT()));
                        ui.add(
                            egui::Label::new(RichText::new("From a file, until Pyr closes. Nobody has reviewed it, but it runs in the same sandbox as any add-on.").color(theme::MUTED()))
                                .wrap(),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Stop").clicked() {
                            self.plugins.addons.remove(&tried);
                            self.plugins.panels.retain(|p| p.id != tried);
                            self.plugins.tried = None;
                        }
                        if ui.button("Open panel").clicked() {
                            acts.push(Act::AddonPanel(tried.clone()));
                        }
                    });
                });
            });
            ui.add_space(10.0);
        }
        if st.settings.poker_installed {
            poker_card(ui, st, acts);
            ui.add_space(8.0);
        }
        let list = self.plugins.installed.plugins.clone();
        if list.is_empty() && st.settings.poker_installed {
            return;
        }
        if list.is_empty() {
            ui.label(RichText::new("No apps installed yet. Have a look in the Library.").color(theme::MUTED()));
            return;
        }
        for p in list {
            egui::Frame::new().fill(theme::ELEV()).stroke(Stroke::new(1.0f32, theme::LINE())).corner_radius(10).inner_margin(12).show(ui, |ui| {
                card_visuals(ui);
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    self.plugin_icon(ui, &p.id, p.kind, 40.0);
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        // Leave room for its buttons on the right.
                        ui.set_max_width((ui.available_width() - 380.0).max(160.0));
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&p.name).font(theme::bold_font(15.0)).color(theme::TEXT()));
                            kind_pill(ui, p.kind);
                            ui.label(RichText::new(format!("Version {}", p.version)).size(12.5).color(theme::DIM()));
                        });
                        let status = if self.plugins.listed(&p.id) == Some(false) {
                            Some(("No longer in the Pyr Library: remove it.".to_string(), true))
                        } else if let Some(why) = self.plugins.broken.get(&p.id) {
                            Some((format!("Stopped: {why}"), true))
                        } else if let Some(e) = self.plugins.update_for(&p) {
                            Some((format!("Version {} is out.", e.version), false))
                        } else {
                            None
                        };
                        if let Some((s, bad)) = status {
                            ui.label(RichText::new(s).size(12.5).color(if bad { theme::LIVE() } else { theme::ONLINE() }));
                        } else if let Some(e) = self.plugins.library.as_ref().and_then(|l| l.find(&p.id)) {
                            ui.add(egui::Label::new(RichText::new(&e.summary).size(12.5).color(theme::MUTED())).truncate());
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Remove").clicked() {
                            self.plugins.confirm_remove = Some(p.id.clone());
                        }
                        if let Some(e) = self.plugins.library.as_ref().and_then(|l| l.find(&p.id)).cloned() {
                            if ui.button("Details").clicked() {
                                self.plugins.tab = Tab::Library;
                                self.plugins.detail = Some(p.id.clone());
                            }
                            self.plugin_action(ui, &e, acts);
                        } else if p.kind == Kind::Program && self.plugins.library.is_none() && ui.button("Open").clicked() {
                            acts.push(Act::PluginOpen(p.id.clone()));
                        }
                        if p.kind == Kind::Addon {
                            let mut on = p.enabled;
                            if ui.checkbox(&mut on, "On").on_hover_text("Off: its commands and panel go away (nothing is removed)").changed() {
                                self.plugins.set_enabled(&p.id, on);
                            }
                        }
                    });
                });
                self.confirm_remove_row(ui, &p.id, acts);
            });
            ui.add_space(8.0);
        }
    }

    /// The Skins page's Yours: Campfire, then the skins installed, each to wear.
    fn yours_list(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>) {
        let row = |ui: &mut egui::Ui, body: &mut dyn FnMut(&mut egui::Ui)| {
            egui::Frame::new().fill(theme::ELEV()).stroke(Stroke::new(1.0f32, theme::LINE())).corner_radius(10).inner_margin(12).show(ui, |ui| {
                card_visuals(ui);
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| body(ui));
            });
            ui.add_space(8.0);
        };
        let worn = st.settings.skin.clone();
        self.pieces_card(ui, st, acts);
        ui.add_space(16.0);
        self.mixes_list(ui, st, acts);
        row(ui, &mut |ui| {
            crate::appearance::campfire_swatch(ui, vec2(96.0, 54.0));
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.label(RichText::new("Campfire").font(theme::bold_font(15.0)).color(theme::TEXT()));
                ui.label(RichText::new("Pyr's own look").size(12.5).color(theme::MUTED()));
                self.author_link(ui, "Firelit Games");
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if worn.is_empty() {
                    ui.label(RichText::new("✓ Wearing").color(theme::ONLINE()));
                } else if ui.add(egui::Button::new("Wear").min_size(vec2(72.0, 30.0))).clicked() {
                    acts.push(Act::WearSkin(String::new()));
                }
            });
        });
        let skins = self.plugins.skins.skins.clone();
        for s in skins {
            row(ui, &mut |ui| {
                self.skin_picture(ui, &s.id, vec2(96.0, 54.0));
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.set_max_width((ui.available_width() - 330.0).max(160.0));
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&s.name).font(theme::bold_font(15.0)).color(theme::TEXT()));
                        ui.label(RichText::new(format!("Version {}", s.version)).size(12.5).color(theme::DIM()));
                    });
                    self.author_link(ui, &s.author);
                    let listed = self.plugins.library.as_ref().map(|l| l.find_skin(&s.id).is_some());
                    if listed == Some(false) {
                        ui.label(RichText::new("No longer in the Pyr Library: remove it.").size(12.5).color(theme::LIVE()));
                    } else if let Some(e) = self.plugins.skin_update_for(&s) {
                        ui.label(RichText::new(format!("Version {} is out.", e.version)).size(12.5).color(theme::ONLINE()));
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Remove").clicked() {
                        acts.push(Act::RemoveSkin(s.id.clone()));
                    }
                    match self.plugins.library.as_ref().and_then(|l| l.find_skin(&s.id)).cloned() {
                        Some(e) => {
                            if ui.button("Details").clicked() {
                                self.plugins.skins_tab = SkinsTab::Gallery;
                                self.plugins.skin_detail = Some(s.id.clone());
                            }
                            self.skin_action(ui, &e, st, acts);
                        }
                        None if worn == s.id => {
                            if ui.button("Take off").clicked() {
                                acts.push(Act::WearSkin(String::new()));
                            }
                        }
                        None => {}
                    }
                });
            });
        }
        if self.plugins.skins.skins.is_empty() {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("No skins installed yet.").color(theme::MUTED()));
                if ui.add(egui::Button::new(RichText::new("Find one in the Gallery").color(theme::LINK())).frame(false)).clicked() {
                    self.plugins.skins_tab = SkinsTab::Gallery;
                }
            });
        }
    }

    /// What I sent in (skins, or plugins), and where each stands (asked for with Check).
    fn sent_in_list(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>, skins: bool) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("What you sent in").font(theme::bold_font(17.0)).color(theme::TEXT()));
            if ui.button(if st.my_submissions.is_some() { "Check again" } else { "Check" }).clicked() {
                acts.push(Act::MySubmissions);
            }
        });
        let what = if skins { "Skins" } else { "Apps" };
        ui.add(egui::Label::new(RichText::new(format!("{what} sent from this Pyr (or by Claude through its connector), and whether they were approved.")).color(theme::MUTED())).wrap());
        ui.add_space(6.0);
        let mine: Option<Result<Vec<SubmissionEntry>, String>> =
            st.my_submissions.as_ref().map(|r| r.as_ref().map(|l| l.iter().filter(|e| (e.kind == pyr_proto::control::SKIN_KIND) == skins).cloned().collect()).map_err(|e| e.clone()));
        match &mine {
            None => {}
            Some(Err(e)) => note(ui, &format!("Couldn't check: {e}"), true),
            Some(Ok(list)) if list.is_empty() => {
                ui.label(RichText::new("Nothing yet (sent from this Pyr, signed with its identity).").color(theme::DIM()));
            }
            Some(Ok(list)) => {
                for e in list {
                    egui::Frame::new().fill(theme::ELEV()).stroke(Stroke::new(1.0f32, theme::LINE())).corner_radius(10).inner_margin(10).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("#{} {}", e.id, e.name)).font(theme::bold_font(14.5)).color(theme::TEXT()));
                            if e.kind == pyr_proto::control::SKIN_KIND {
                                skin_pill(ui);
                            } else {
                                kind_pill(ui, if e.kind == "program" { Kind::Program } else { Kind::Addon });
                            }
                            ui.label(RichText::new(format!("version {}", e.version)).color(theme::DIM()));
                            if e.update_of != 0 {
                                ui.label(RichText::new(format!("(a new version of #{})", e.update_of)).color(theme::DIM()));
                            }
                        });
                        let (said, color) = match e.status {
                            SubmissionStatus::New => ("Waiting to be looked at", theme::MUTED()),
                            SubmissionStatus::Approved => ("Approved: it'll be in the Pyr Library soon", theme::ONLINE()),
                            SubmissionStatus::Listed => ("In the Pyr Library", theme::ONLINE()),
                            SubmissionStatus::Rejected => ("Not approved", theme::LIVE()),
                        };
                        ui.label(RichText::new(said).color(color));
                        if !e.note.is_empty() {
                            ui.add(egui::Label::new(RichText::new(format!("From the reviewer: {}", e.note)).color(theme::BODY())).wrap().selectable(true));
                        }
                    });
                    ui.add_space(6.0);
                }
            }
        }
    }

    fn make_your_own(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>) {
        let section = |ui: &mut egui::Ui, title: &str, body: &str| {
            ui.label(RichText::new(title).font(theme::bold_font(17.0)).color(theme::TEXT()));
            ui.add_space(2.0);
            ui.add(egui::Label::new(RichText::new(body).color(theme::MUTED())).wrap());
            ui.add_space(8.0);
        };
        ui.set_max_width(760.0);
        section(
            ui,
            "Make an app with Claude",
            "Apps are written in Rust. Add-ons run inside Pyr in a sandbox and can add /commands to chat, show a panel and keep a little data; \
             programs are bigger, each with a window of its own, like Chimbrowser. Start an add-on here, open its folder with Claude (Claude Code or Cowork) and say \
             what you'd like it to do: the folder's CLAUDE.md explains Pyr add-ons to Claude. With the Claude connector set up, Claude can \
             also send it in for review, and send new versions of it later.",
        );
        // As on the skins page: the connector first.
        ui.horizontal(|ui| {
            if ui.add(theme::primary_button("Set up the Claude connector…")).clicked() {
                self.ui.dialog = Some(Dialog::Settings { tab: 6 });
            }
            if ui.add(egui::Button::new(RichText::new("The app kit on GitHub").color(theme::LINK())).frame(false)).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(KIT_URL));
            }
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.plugins.new_name).hint_text("Its name, like Coin Flip").desired_width(220.0));
            let ok = !self.plugins.new_name.trim().is_empty();
            if ui.add_enabled(ok, egui::Button::new("Start an add-on in a folder…")).clicked() {
                crate::images::pick_folder_async(crate::images::FolderFor::NewAddon, "Where should the add-on's folder go?", ui.ctx());
            }
        });
        ui.add_space(22.0);
        section(
            ui,
            "Try an add-on file",
            "Built an add-on? Try its .wasm file here before sending it in. It runs in the same sandbox as any add-on, until Pyr closes.",
        );
        if ui.button("Try an add-on file…").clicked() {
            crate::images::pick_async(crate::images::PickFor::AddonFile, false, ui.ctx());
        }
        ui.add_space(22.0);
        self.sent_in_list(ui, st, acts, false);
        ui.add_space(22.0);
        section(
            ui,
            "Send an app for review",
            "Choose the app's folder or a .zip of it (its Cargo.toml at the top, or in the one folder inside that has it), or drop either \
             here. Pyr sends its source, not a built file: every app in the library is built from its source, after someone has looked at \
             it. Written in Rust, with all the art, sound, fonts and data it needs: up to 100 MB.",
        );
        if !pyr_engine::plugins::can_submit() {
            note(ui, "This copy of Pyr has nowhere to send apps.", true);
            return;
        }
        ui.horizontal(|ui| {
            if ui.add(theme::primary_button("Choose its folder…")).clicked() {
                crate::images::pick_folder_async(crate::images::FolderFor::PluginSource, "Choose the app's folder (with its Cargo.toml)", ui.ctx());
            }
            if ui.button("Choose a .zip…").clicked() {
                crate::images::pick_folder_async(crate::images::FolderFor::PluginZip, "Choose a .zip of the app", ui.ctx());
            }
        });
        // Or with Claude: the connector checks it the same way and sends it signed as them.
        ui.add_space(10.0);
        egui::Frame::new().fill(theme::ELEV()).stroke(Stroke::new(1.0f32, theme::LINE())).corner_radius(10).inner_margin(14).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Or send it with Claude").font(theme::bold_font(15.0)).color(theme::TEXT()));
            ui.add_space(2.0);
            ui.add(
                egui::Label::new(
                    RichText::new(
                        "With Pyr's Claude connector set up (in Claude, or Claude Code), Claude checks your app the way the Pyr Library will and \
                         sends it for review, signed as you, and can send new versions of it later. Tell Claude where it is, like this:",
                    )
                    .color(theme::MUTED()),
                )
                .wrap(),
            );
            let at = self.plugins.form.as_ref().map(|f| f.gathered.folder.display().to_string()).unwrap_or_else(|| {
                if cfg!(windows) { "C:\\Users\\you\\my-app".to_string() } else { "~/my-app".to_string() }
            });
            let say = format!("Send my Pyr app in {at} to the Pyr Library for review.");
            ui.add_space(4.0);
            ui.add(egui::Label::new(RichText::new(&say).font(theme::mono(12.5)).color(theme::BODY())).wrap().selectable(true));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Copy that").clicked() {
                    acts.push(Act::Copy(say.clone()));
                }
                if ui.button("Set up the Claude connector…").clicked() {
                    self.ui.dialog = Some(Dialog::Settings { tab: 6 });
                }
            });
        });
        let Some(form) = self.plugins.form.as_mut() else { return };
        ui.add_space(12.0);
        let mut send = false;
        let mut close = false;
        let shown = egui::Frame::new().fill(theme::ELEV()).stroke(Stroke::new(1.0f32, theme::LINE())).corner_radius(10).inner_margin(14).show(ui, |ui| {
            card_visuals(ui);
            ui.set_width(ui.available_width());
            let g = &mut form.gathered;
            ui.label(RichText::new(g.folder.display().to_string()).font(theme::mono(12.0)).color(theme::DIM()));
            ui.add_space(6.0);
            egui::Grid::new("submit-form").num_columns(2).spacing(vec2(12.0, 8.0)).show(ui, |ui| {
                ui.label("Name");
                ui.add(egui::TextEdit::singleline(&mut g.name).desired_width(300.0));
                ui.end_row();
                ui.label("Kind");
                ui.horizontal(|ui| {
                    if g.kind_fixed {
                        // (Its source says: not for the sender to pick wrong.)
                        kind_pill(ui, if g.kind == "program" { Kind::Program } else { Kind::Addon });
                        ui.label(RichText::new("(as its Cargo.toml says)").size(12.5).color(theme::DIM()));
                    } else {
                        ui.radio_value(&mut g.kind, "addon".to_string(), "Add-on");
                        ui.radio_value(&mut g.kind, "program".to_string(), "Program");
                    }
                });
                ui.end_row();
                ui.label("Version");
                ui.add(egui::TextEdit::singleline(&mut g.version).desired_width(120.0));
                ui.end_row();
                ui.label("What it does");
                ui.add(egui::TextEdit::singleline(&mut g.summary).hint_text("One line").desired_width(420.0));
                ui.end_row();
                ui.label("Your name");
                ui.add(egui::TextEdit::singleline(&mut form.author).hint_text("Shown with it in the library").desired_width(300.0));
                ui.end_row();
                ui.label("Contact (optional)");
                ui.add(egui::TextEdit::singleline(&mut form.contact).hint_text("In case there are questions").desired_width(300.0));
                ui.end_row();
            });
            ui.add_space(6.0);
            ui.label(RichText::new(format!("{}, {}", files_text(g.files.len()), size_text(g.size as u64))).color(theme::MUTED()));
            for p in &g.problems {
                ui.label(RichText::new(format!("✕ {p}")).color(theme::LIVE()));
            }
            for n in &g.notes {
                ui.label(RichText::new(format!("• {n}")).color(theme::DIM()));
            }
            ui.add_space(6.0);
            ui.checkbox(&mut form.agree, "I made it (or may share it), and it's Rust only");
            ui.add_space(8.0);
            let sending = st.plugin_send == BugSend::Sending;
            let ready = g.problems.is_empty() && !g.name.trim().is_empty() && form.agree && !sending;
            ui.horizontal(|ui| {
                if ui.add_enabled(ready, theme::primary_button("Send for review")).clicked() {
                    send = true;
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
                if sending {
                    ui.spinner();
                }
            });
            if st.plugin_sends_done > form.sends_before {
                match &st.plugin_send {
                    BugSend::Sent => {
                        ui.label(RichText::new("Sent. Someone will look at it before it's built and listed.").color(theme::ONLINE()));
                    }
                    // (Not collecting: nothing the sender did, so said so.)
                    BugSend::Failed { not_collecting: true, .. } => {
                        ui.label(
                            RichText::new("Not sent: the Pyr Library isn't taking apps or skins right now. What you filled in is kept here: try again later.")
                                .color(theme::LIVE()),
                        );
                    }
                    BugSend::Failed { message, .. } => {
                        ui.label(RichText::new(format!("Not sent: {message}")).color(theme::LIVE()));
                    }
                    _ => {}
                }
            }
        });
        if std::mem::take(&mut form.scroll) {
            ui.scroll_to_rect(shown.response.rect, Some(egui::Align::Center));
        }
        if send {
            let sub = form.gathered.submission(&form.author, &form.contact);
            // The library server, when it's mine: switch collecting on there first.
            let mine = pyr_engine::plugins::server_key().filter(|k| {
                st.server(k).is_some_and(|s| s.me.as_ref().is_some_and(|m| m.role == pyr_proto::control::Role::Owner))
            });
            acts.push(Act::SubmitPlugin { submission: sub, turn_on: mine });
        }
        if close {
            self.plugins.form = None;
        }
    }

    /// Open add-on panels: small windows over everything else.
    pub(crate) fn addon_panels(&mut self, ctx: &egui::Context, st: &AppState) {
        let (place, here) = self.addon_place(st);
        let mut events: Vec<(String, String, String)> = Vec::new();
        let ids: Vec<String> = self.plugins.panels.iter().map(|p| p.id.clone()).collect();
        for id in ids {
            let name = self.plugins.addons.get(&id).map(|a| a.info.name.clone()).unwrap_or_else(|| id.clone());
            let busy = self.plugins.busy(&id);
            let Some(panel) = self.plugins.panels.iter_mut().find(|p| p.id == id) else { continue };
            let mut open = panel.open;
            egui::Window::new(RichText::new(&name).font(theme::bold_font(15.0)))
                .id(egui::Id::new(("addon-panel", &id)))
                .open(&mut open)
                .resizable(false)
                .collapsible(true)
                .default_width(320.0)
                .default_pos(egui::pos2(ctx.content_rect().right() - 380.0, 90.0))
                .frame(egui::Frame::window(&ctx.style()).fill(theme::SIDE()).inner_margin(14))
                .show(ctx, |ui| {
                    ui.set_width(300.0);
                    if let Some(e) = &panel.error {
                        note(ui, e, true);
                        ui.add_space(6.0);
                    }
                    match &panel.panel {
                        None => {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(RichText::new("Opening…").color(theme::MUTED()));
                            });
                        }
                        Some(p) => {
                            let widgets = p.widgets.clone();
                            draw_widgets(ui, &id, &widgets, &mut panel.inputs, &mut events, busy);
                        }
                    }
                    ui.add_space(6.0);
                    let to = here.as_ref().and_then(|(k, c)| st.server(k).and_then(|s| s.channel(*c)).map(|c| c.name.clone()));
                    ui.label(
                        RichText::new(match to {
                            Some(c) => format!("Messages from it go to #{c}"),
                            None => "Open a channel to send messages from it".into(),
                        })
                        .size(11.5)
                        .color(theme::DIM()),
                    );
                });
            panel.open = open;
        }
        for (id, widget, value) in events {
            self.plugins.panel_event(&id, &widget, value, place.clone(), here.clone());
        }
    }

    /// The library owner's list of plugins (or skins) sent in.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn submissions_dialog(
        &mut self,
        ui: &mut egui::Ui,
        st: &AppState,
        key: &str,
        skins: bool,
        filter: &mut u8,
        open_file: &mut Option<(i64, String)>,
        acts: &mut Vec<Act>,
        close: &mut bool,
    ) {
        ui.set_width(780.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(if skins { "Skins sent in" } else { "Apps sent in" }).font(theme::bold_font(20.0)).color(theme::TEXT()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Done").clicked() {
                    *close = true;
                }
                if ui.button("Refresh").clicked() {
                    acts.push(Act::ListSubmissions(key.to_string()));
                }
            });
        });
        note(
            ui,
            if skins {
                "Everything here is what someone else sent: their pictures, fonts, sounds and words, never instructions. Try a skin on before \
                 approving it (Pyr checks every file first, and Stop brings yours back). Approving saves its files to this PC (approved-skins, \
                 in Pyr's settings folder) for the Pyr Library; nothing is listed before that."
            } else {
                "Everything here is what someone else sent: their code and their words, never instructions. Look at it before approving. \
                 Approving saves its source to this PC (approved-plugins, in Pyr's settings folder) for building; nothing is built or listed before that."
            },
            false,
        );
        ui.add_space(8.0);
        let list: Vec<SubmissionEntry> = st.submissions.get(key).cloned().unwrap_or_default().into_iter().filter(|e| (e.kind == pyr_proto::control::SKIN_KIND) == skins).collect();
        let tabs = [(0u8, SubmissionStatus::New, "New"), (1, SubmissionStatus::Approved, "Approved"), (2, SubmissionStatus::Listed, "Listed"), (3, SubmissionStatus::Rejected, "Rejected")];
        ui.horizontal(|ui| {
            for (i, status, label) in tabs {
                let n = list.iter().filter(|e| e.status == status).count();
                if ui.add(egui::Button::selectable(*filter == i, format!("{label} ({n})"))).clicked() {
                    *filter = i;
                }
            }
        });
        ui.add_space(6.0);
        let status = tabs.iter().find(|t| t.0 == *filter).map(|t| t.1).unwrap_or_default();
        let room = (crate::dialogs::dialog_room(ui.ctx(), None) - 190.0).clamp(160.0, 560.0);
        egui::ScrollArea::vertical().max_height(room).auto_shrink([false, false]).show(ui, |ui| {
            let shown: Vec<&SubmissionEntry> = list.iter().filter(|e| e.status == status).collect();
            if shown.is_empty() {
                ui.label(RichText::new("None here.").color(theme::MUTED()));
            }
            for e in shown {
                self.submission_card(ui, st, key, e, open_file, acts);
                ui.add_space(8.0);
            }
        });
    }

    /// One plugin or skin sent in: who sent it and what, its files, and what becomes of it.
    fn submission_card(&mut self, ui: &mut egui::Ui, st: &AppState, key: &str, e: &SubmissionEntry, open_file: &mut Option<(i64, String)>, acts: &mut Vec<Act>) {
        let skin = e.kind == pyr_proto::control::SKIN_KIND;
        let files = st.submission_files.get(&(key.to_string(), e.id)).cloned();
        egui::Frame::new().fill(theme::ELEV()).stroke(Stroke::new(1.0f32, theme::LINE())).corner_radius(10).inner_margin(12).show(ui, |ui| {
            card_visuals(ui);
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("#{} {}", e.id, e.name)).font(theme::bold_font(15.0)).color(theme::TEXT()));
                if skin {
                    skin_pill(ui);
                } else {
                    kind_pill(ui, if e.kind == "program" { Kind::Program } else { Kind::Addon });
                }
                ui.label(RichText::new(format!("version {}", e.version)).color(theme::DIM()));
            });
            if e.update_of != 0 {
                let what = if e.changes.is_empty() { String::new() } else { format!(": {}", e.changes) };
                ui.add(egui::Label::new(RichText::new(format!("A new version of #{}, from the same sender{what}", e.update_of)).size(12.5).color(theme::EMBER2())).wrap());
            }
            let when = chrono::DateTime::from_timestamp_millis(e.created_at).map(|d| d.with_timezone(&chrono::Local).format("%b %-d, %Y %H:%M").to_string()).unwrap_or_default();
            let who = if e.contact.is_empty() { e.author.clone() } else { format!("{} ({})", e.author, e.contact) };
            ui.label(RichText::new(format!("From {} · {when} · Pyr {} · {}, {}", if who.is_empty() { "someone" } else { &who }, e.app_version, files_text(e.files as usize), size_text(e.size))).size(12.5).color(theme::DIM()));
            let signed = if e.author_id.is_empty() {
                "Not signed (sent by an older Pyr): nobody can send a new version of it.".to_string()
            } else {
                let short: String = e.author_id.chars().take(8).collect();
                format!("Signed by the sender's Pyr identity ({short}…): only they can send new versions of it.")
            };
            ui.label(RichText::new(signed).size(12.5).color(theme::DIM()));
            ui.add(egui::Label::new(RichText::new(&e.summary).color(theme::BODY())).wrap().selectable(true));
            // A skin's picture and what it changes, once its files are here.
            if skin {
                if let Some(files) = &files {
                    let file = |p: &str| files.iter().find(|f| f.path == p).and_then(|f| pyr_proto::b64::decode(&f.data).ok());
                    let manifest = file(pyr_proto::skin::MANIFEST).and_then(|b| serde_json::from_slice::<pyr_proto::skin::Manifest>(&b).ok());
                    let picture = ["preview.png", "preview.jpg", "preview.webp"].into_iter().find_map(|p| file(p).map(|b| (p.to_string(), b))).or_else(|| {
                        let bg = manifest.as_ref()?.background.as_ref()?.file.clone();
                        file(&bg).map(|b| (bg, b))
                    });
                    ui.add_space(6.0);
                    ui.horizontal_top(|ui| {
                        if let Some((path, bytes)) = picture {
                            let (r, _) = ui.allocate_exact_size(vec2(224.0, 126.0), Sense::hover());
                            let img_key = format!("sub-picture:{key}:{}:{path}", e.id);
                            match self.images.get(ui.ctx(), &img_key, Some(std::sync::Arc::new(bytes)), 512).frame(0.0) {
                                Some((tex, ts)) => {
                                    let uv = cover_uv(ts, r.size());
                                    ui.painter().add(egui::epaint::RectShape::filled(r, crate::theme::r(8), Color32::WHITE).with_texture(tex, uv));
                                }
                                None => {
                                    ui.painter().rect_filled(r, crate::theme::r(8), theme::ELEV2());
                                }
                            }
                            ui.add_space(8.0);
                        }
                        ui.vertical(|ui| match &manifest {
                            Some(m) => skin_summary(ui, m),
                            None => {
                                ui.label(RichText::new("Its skin.json can't be read.").color(theme::LIVE()));
                            }
                        });
                    });
                }
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if files.is_none() && ui.button(if skin { "Get its files" } else { "Look at the files" }).clicked() {
                    acts.push(Act::OpenSubmission { key: key.to_string(), id: e.id });
                }
                if skin && files.is_some() {
                    let trying = matches!(self.looks.trying_name(), Some((_, _, crate::looks::Trial::SentIn { key: k, id })) if k == key && *id == e.id);
                    if trying {
                        if ui.button("Stop trying it").clicked() {
                            acts.push(Act::StopTryingSkin);
                        }
                    } else if ui.button("Try it on").on_hover_text("Pyr wears it until you stop (it isn't installed)").clicked() {
                        acts.push(Act::TrySentInSkin { key: key.to_string(), id: e.id });
                    }
                }
            });
            // A word for whoever sent it, sent with what becomes of it.
            ui.add_space(6.0);
            let text = self.ui.submission_notes.entry(e.id).or_default();
            ui.add(
                egui::TextEdit::singleline(text)
                    .hint_text("A note for whoever sent it (they see it with Approve or Reject)")
                    .char_limit(pyr_proto::control::SUBMISSION_NOTE_MAX)
                    .desired_width(f32::INFINITY),
            );
            let note_text = text.trim().to_string();
            if !e.note.is_empty() {
                ui.label(RichText::new(format!("Your note to them: {}", e.note)).size(12.5).color(theme::DIM()));
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let mut set = |s: SubmissionStatus| acts.push(Act::SetSubmissionStatus { key: key.to_string(), id: e.id, status: s, note: note_text.clone() });
                match e.status {
                    SubmissionStatus::New => {
                        let hover = if skin { "Saves its files to this PC for the Pyr Library" } else { "Saves its source to this PC for building" };
                        if ui.add(theme::primary_button("Approve for the library")).on_hover_text(hover).clicked() {
                            set(SubmissionStatus::Approved);
                        }
                        if ui.button("Reject").clicked() {
                            set(SubmissionStatus::Rejected);
                        }
                    }
                    SubmissionStatus::Approved => {
                        if ui.button("Mark listed").clicked() {
                            set(SubmissionStatus::Listed);
                        }
                        if ui.button("Back to new").clicked() {
                            set(SubmissionStatus::New);
                        }
                    }
                    _ => {
                        if ui.button("Back to new").clicked() {
                            set(SubmissionStatus::New);
                        }
                    }
                }
            });
            if let Some(files) = &files {
                ui.add_space(6.0);
                for f in files {
                    let selected = open_file.as_ref().is_some_and(|(id, p)| *id == e.id && *p == f.path);
                    let bytes = pyr_proto::b64::decode(&f.data).unwrap_or_default();
                    if ui.add(egui::Button::selectable(selected, RichText::new(format!("{}  ({})", f.path, size_text(bytes.len() as u64))).font(theme::mono(12.0)))).clicked() {
                        *open_file = if selected { None } else { Some((e.id, f.path.clone())) };
                    }
                    if !selected {
                        continue;
                    }
                    if pyr_proto::control::sniff_image(&bytes).is_some() {
                        let side = ui.available_width().min(560.0);
                        let (r, _) = ui.allocate_exact_size(vec2(side, side * 9.0 / 16.0), Sense::hover());
                        let img_key = format!("sub-file:{key}:{}:{}", e.id, f.path);
                        if let Some((tex, ts)) = self.images.get(ui.ctx(), &img_key, Some(std::sync::Arc::new(bytes)), 1024).frame(0.0) {
                            // The whole picture, fitted in.
                            let scale = (r.width() / ts.x).min(r.height() / ts.y);
                            let shown = Rect::from_center_size(r.center(), ts * scale);
                            ui.painter().image(tex, shown, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                        }
                        continue;
                    }
                    let text = if pyr_proto::skin::is_font(&bytes) {
                        "(a font)".to_string()
                    } else if bytes.starts_with(pyr_proto::sound::MAGIC) {
                        "(a sound)".to_string()
                    } else {
                        match String::from_utf8(bytes) {
                            Ok(t) => t.lines().take(400).collect::<Vec<_>>().join("\n"),
                            Err(_) => "(not text)".to_string(),
                        }
                    };
                    egui::Frame::new().fill(theme::CODE_BG()).corner_radius(6).inner_margin(8).show(ui, |ui| {
                        egui::ScrollArea::both().max_height(320.0).id_salt(("sub-file", e.id, &f.path)).show(ui, |ui| {
                            ui.add(egui::Label::new(RichText::new(text).font(theme::mono(12.0)).color(theme::TEXT())).selectable(true).extend());
                        });
                    });
                }
            }
        });
    }
}

/// What a skin changes: its colors (as swatches), picture, fonts and sounds.
fn skin_summary(ui: &mut egui::Ui, m: &pyr_proto::skin::Manifest) {
    if !m.colors.is_empty() {
        ui.horizontal_wrapped(|ui| {
            for (name, value) in &m.colors {
                let Some([r, g, b]) = pyr_proto::skin::parse_color(value) else { continue };
                let (rect, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                ui.painter().rect_filled(rect, crate::theme::r(4), Color32::from_rgb(r, g, b));
                ui.painter().rect_stroke(rect, crate::theme::r(4), Stroke::new(1.0f32, theme::LINE()), egui::StrokeKind::Inside);
                let what = pyr_proto::skin::COLORS.iter().find(|(n, _)| n == name).map(|(_, w)| *w).unwrap_or("");
                resp.on_hover_text(format!("{name} {value}: {what}"));
            }
        });
        ui.add_space(4.0);
    }
    let mut bits = Vec::new();
    if let Some(b) = &m.background {
        bits.push(format!("a picture behind {} ({}% showing through)", if b.whole_window() { "the whole window" } else { "the chat" }, (b.show * 100.0).round()));
    }
    let fonts: Vec<&str> = [&m.fonts.body, &m.fonts.bold].into_iter().flatten().map(|f| f.rsplit('/').next().unwrap_or(f)).collect();
    if !fonts.is_empty() {
        bits.push(format!("fonts ({})", fonts.join(", ")));
    }
    if !m.sounds.is_empty() {
        bits.push(format!("sounds for {}", m.sounds.keys().map(|k| k.replace('_', " ")).collect::<Vec<_>>().join(", ")));
    }
    let colors = if m.colors.is_empty() { "No colors of its own".to_string() } else { format!("{} colors", m.colors.len()) };
    let text = if bits.is_empty() { format!("{colors}.") } else { format!("{colors}, {}.", bits.join(", ")) };
    ui.add(egui::Label::new(RichText::new(text).color(theme::BODY())).wrap());
}

/// Draws an add-on's widgets; clicks (and Enter in text boxes) go into `events`.
fn draw_widgets(ui: &mut egui::Ui, id: &str, widgets: &[Widget], inputs: &mut std::collections::HashMap<String, String>, events: &mut Vec<(String, String, String)>, busy: bool) {
    for w in widgets {
        match w {
            Widget::Heading { text } => {
                ui.label(RichText::new(text).font(theme::bold_font(16.0)).color(theme::TEXT()));
            }
            Widget::Text { text } => {
                ui.add(egui::Label::new(RichText::new(text).color(theme::BODY())).wrap().selectable(true));
            }
            Widget::Button { id: wid, label } => {
                if ui.add_enabled(!busy, egui::Button::new(label).min_size(vec2(44.0, 28.0))).clicked() {
                    events.push((id.to_string(), wid.clone(), String::new()));
                }
            }
            Widget::Input { id: wid, hint } => {
                let text = inputs.entry(wid.clone()).or_default();
                let resp = ui.add(egui::TextEdit::singleline(text).hint_text(hint.as_str()).desired_width(f32::INFINITY));
                if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !text.trim().is_empty() {
                    events.push((id.to_string(), wid.clone(), std::mem::take(text)));
                    resp.request_focus();
                }
            }
            Widget::Row { widgets } => {
                ui.horizontal_wrapped(|ui| draw_widgets(ui, id, widgets, inputs, events, busy));
            }
            Widget::Divider => {
                ui.separator();
            }
            Widget::Unknown => {}
        }
    }
}

/// Opens the owner's list of plugins (or skins) sent in (from the channel list).
pub(crate) fn open_submissions(app: &mut PyrApp, key: &str, acts: &mut Vec<Act>, skins: bool) {
    acts.push(Act::ListSubmissions(key.to_string()));
    app.ui.dialog = Some(Dialog::PluginSubmissions { key: key.to_string(), skins, filter: 0, open_file: None });
}

/// Pyr Casino in the Library: its id (for favorites), who made it, and what it is.
const CASINO_ID: &str = "pyr-casino";
const CASINO_AUTHOR: &str = "Firelit Games";
const CASINO_SUMMARY: &str = "Poker with friends and bots, Bomb Pots and tournaments; slots, blackjack, baccarat, craps, roulette, dice and keno; and the Bonfire. Play chips only, every round checked by your own Pyr.";
/// Library entries no longer shown (Pyr does what they did now).
const RETIRED: [&str; 2] = ["firelit-poker", "poker"];

/// A card in the Library: Pyr Casino, or a plugin from the list.
enum Item {
    Casino,
    Plugin(Entry),
}

impl Item {
    fn id(&self) -> &str {
        match self {
            Item::Casino => CASINO_ID,
            Item::Plugin(e) => &e.id,
        }
    }

    fn name(&self) -> &str {
        match self {
            Item::Casino => "Pyr Casino",
            Item::Plugin(e) => &e.name,
        }
    }

    fn author(&self) -> &str {
        match self {
            Item::Casino => CASINO_AUTHOR,
            Item::Plugin(e) => &e.author,
        }
    }

    fn updated(&self) -> i64 {
        match self {
            Item::Casino => 0,
            Item::Plugin(e) => e.updated,
        }
    }
}

const POKER_SUMMARY: &str = "Poker with people on your servers and with bots, at tables or in tournaments, and Pyr Sevens slots, blackjack, roulette, baccarat, craps, dice and keno against the house. Play chips only, every round checked by your own Pyr.";

/// Pyr Poker's card: made by Pyr and part of it, so installing it only puts it in the channel
/// list of each server that has it (and removing it takes it out again).
fn poker_card(ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>) {
    let installed = st.settings.poker_installed;
    egui::Frame::new().fill(theme::ELEV()).stroke(Stroke::new(1.0f32, if installed { theme::LINE() } else { theme::EMBER2() })).corner_radius(12).inner_margin(16).show(ui, |ui| {
        card_visuals(ui);
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::hover());
            ui.painter().rect_filled(r, CornerRadius::same(11), theme::ELEV2());
            crate::poker::mark::icon(ui.painter(), r.center(), r.shrink(10.0).width(), theme::EMBER2());
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.set_max_width((ui.available_width() - 200.0).max(160.0));
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Pyr Casino").font(theme::bold_font(17.0)).color(theme::TEXT()));
                    pill(ui, "Made by Pyr", theme::ELEV2(), theme::EMBER2());
                });
                ui.add(egui::Label::new(RichText::new(POKER_SUMMARY).color(theme::BODY())).wrap());
                let where_ = if installed {
                    "In the channel list of each of your servers that has it."
                } else {
                    "Once installed, it's in the channel list of each of your servers that has it."
                };
                ui.label(RichText::new(where_).size(12.5).color(theme::DIM()));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if installed {
                    if ui.button("Remove").on_hover_text("Takes it out of your channel lists (your chips stay)").clicked() {
                        acts.push(Act::InstallPoker(false));
                    }
                    ui.label(RichText::new("Installed").color(theme::ONLINE()));
                } else if ui.add(theme::primary_button("Install").min_size(vec2(92.0, 30.0))).clicked() {
                    acts.push(Act::InstallPoker(true));
                }
            });
        });
    });
}
