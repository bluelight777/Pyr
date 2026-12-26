//! Apps made in the Studio, open in Pyr (0.17.0): one from the Library, or one somebody handed me to try. Each has a page of its
//! own, and goes on while another page is open, as a program does; its button is under the programs' in the rail.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, CornerRadius, Rect, RichText, Sense, Stroke, pos2, vec2};
use parking_lot::Mutex;
use pyr_engine::state::AppState;
use pyr_proto::made::Manifest;
use serde_json::Value;

use super::disk::Disk;
use super::running::{self, Running};
use crate::app::{Act, PyrApp};
use crate::plugins::{MADE, made};
use crate::{icons, theme};

/// An app that's open.
pub struct OpenApp {
    /// The Library's name for it; or, for one that's being tried, what it is (`running::digest`) after a ~.
    pub id: String,
    pub manifest: Manifest,
    /// What it goes by between those who play it together, and what the engine's been told it does.
    called: String,
    plays: Option<String>,
    /// (None: its files are being read.)
    running: Option<Running>,
    /// Since when it's been asked for what it has yet to save: its new version's here.
    leaving: Option<Instant>,
    wrong: Option<String>,
}

type Read = Result<(Vec<(String, Vec<u8>)>, Option<(PathBuf, Value)>), String>;

pub struct Apps {
    pub open: Vec<OpenApp>,
    came: Arc<Mutex<Vec<(String, Result<Running, String>)>>>,
    disk: Disk,
    /// Those that have been installed since the last frame: one of them that's open is the version before.
    pub installed: Vec<String>,
}

impl Default for Apps {
    fn default() -> Apps {
        Apps { open: Vec::new(), came: Arc::default(), disk: Disk::new(), installed: Vec::new() }
    }
}

impl OpenApp {
    /// (The graphics card was opened anew.)
    pub fn again(&self) {
        self.running.iter().for_each(Running::again);
    }
}

impl Apps {
    pub fn get(&self, id: &str) -> Option<&OpenApp> {
        self.open.iter().find(|a| a.id == id)
    }
}

/// The call I'm in, for [`in_it_with`]: whether its server passes on what apps say, and what each of the others has open.
struct Call {
    can: bool,
    open: Vec<(String, String)>,
}

fn call_of(st: &AppState, playing: impl FnOnce() -> Vec<(pyr_proto::control::SessionId, String)>) -> Option<Call> {
    let s = st.server(&st.call.as_ref()?.server_key)?;
    let who = |session| s.voice.get(&session).map(|v| s.member_name(&v.user_id));
    Some(Call { can: s.has(pyr_proto::control::PLAY_FEATURE), open: playing().into_iter().filter_map(|(session, app)| Some((who(session)?, app))).collect() })
}

/// Who's in an app with me, in words, or why nobody is; and more about that, for whoever points at it. `called`: what it goes by to the others.
fn in_it_with(called: &str, call: Option<Call>, with: &[String]) -> (String, &'static str) {
    if !with.is_empty() {
        return (format!("With {}", with.join(", ")), "");
    }
    let Some(call) = call else { return ("Join a call to play it together".into(), "") };
    if !call.can {
        return ("This server's Pyr is too old to play it together on".into(), "Whoever runs the server can update it.");
    }
    let its = |app: &str| app.split_once('@').map(|(n, _)| n.to_string());
    let mut other: Vec<&str> = call.open.iter().filter(|(_, app)| app != called && its(app).is_some() && its(app) == its(called)).map(|(who, _)| who.as_str()).collect();
    other.dedup();
    let have = match other[..] {
        [] => return ("Nobody else in the call has it open yet".into(), ""),
        [one] => format!("{one} has another version of it open"),
        [one, two] => format!("{one} and {two} have another version of it open"),
        [one, ..] => format!("{one} and {} others have another version of it open", other.len() - 1),
    };
    (have, "You can play together once you all have the same one.")
}

impl PyrApp {
    /// Opens one from the Library, or goes to it if it's open.
    pub(crate) fn open_made(&mut self, ctx: &egui::Context, st: &AppState, id: &str) -> Result<(), String> {
        if self.apps.get(id).is_none() {
            let m = self.plugins.made.get(id).ok_or("it isn't installed")?.clone();
            if self.plugins.made_listed(id) == Some(false) {
                return Err(format!("{} was taken out of the Pyr Library, so Pyr won't open it. Remove it.", m.name()));
            }
            let dir = self.plugins.made_dir.clone();
            let (manifest, called) = (m.manifest.clone(), m.plays());
            self.begin_app(ctx, st, id.to_string(), manifest, called, move || {
                let saves = made::saves(&dir, &m.id);
                let saved = running::saved(&saves);
                Ok((made::files(&dir, &m)?, Some((saves, saved))))
            });
        }
        self.show_made(id);
        Ok(())
    }

    /// Opens one somebody's handed me, that isn't in the Library: what it saves is gone with it.
    pub(crate) fn try_made(&mut self, ctx: &egui::Context, st: &AppState, files: Vec<(String, Vec<u8>)>, manifest: Manifest) {
        let id = running::goes_by(&manifest.name, &files);
        if self.apps.get(&id).is_none() {
            if let Some((_, b)) = files.iter().find(|(p, _)| !p.is_empty() && *p == manifest.icon) {
                self.plugins.icons.insert(format!("{MADE}{id}"), crate::plugins::pictures::Here::by_itself(b.clone()));
            }
            self.begin_app(ctx, st, id.clone(), manifest, id.clone(), move || Ok((files, None)));
        }
        self.show_made(&id);
    }

    fn begin_app(&mut self, ctx: &egui::Context, st: &AppState, id: String, manifest: Manifest, called: String, read: impl FnOnce() -> Read + Send + 'static) {
        let (came, disk, ctx, around, m, its) = (self.apps.came.clone(), self.apps.disk.clone(), ctx.clone(), super::around(st), manifest.clone(), id.clone());
        let size = ctx.content_rect().size() - vec2(72.0, 48.0);
        self.apps.disk.does(move || {
            let r = read().map(|(files, saves)| Running::start(&ctx, &files, m, around, saves, disk, size));
            came.lock().push((its, r));
            ctx.request_repaint();
        });
        self.apps.open.push(OpenApp { id, manifest, called, plays: None, running: None, leaving: None, wrong: None });
    }

    pub(crate) fn show_made(&mut self, id: &str) {
        self.ui.plugins_open = true;
        self.ui.home = false;
        self.plugins.program_page = Some(format!("{MADE}{id}"));
    }

    pub(crate) fn close_made(&mut self, id: &str) {
        let Some(i) = self.apps.open.iter().position(|a| a.id == id) else { return };
        let mut a = self.apps.open.remove(i);
        if let Some(name) = a.plays.take() {
            self.engine.play_open(&name, false);
        }
        if let Some(r) = a.running.take() {
            r.close();
        }
        if self.plugins.program_page.as_deref() == Some(&format!("{MADE}{id}")) {
            self.plugins.program_page = None;
        }
    }

    /// Its new version's here: if the one before is open, that's closed and this one's opened, and Pyr goes on showing what it shows.
    fn open_anew(&mut self, ctx: &egui::Context, st: &AppState, id: &str) {
        let Some(a) = self.apps.open.iter_mut().find(|a| a.id == id) else { return };
        // (It's asked first for what it has yet to save, and stays till it has said it: opened over it at once, the new one began with what had been saved before.)
        if let (Some(r), None) = (&mut a.running, a.leaving) {
            r.leave();
            a.leaving = Some(Instant::now());
        }
        if a.running.as_ref().is_some_and(|r| !r.has_left()) && a.leaving.is_some_and(|t| t.elapsed() < Duration::from_millis(600)) {
            self.apps.installed.push(id.to_string());
            ctx.request_repaint_after(Duration::from_millis(15));
            return;
        }
        let shows = (self.ui.plugins_open, self.ui.home, self.plugins.program_page.clone());
        self.close_made(id);
        if let Err(e) = self.open_made(ctx, st, id) {
            return self.no(e);
        }
        (self.ui.plugins_open, self.ui.home, self.plugins.program_page) = shows;
    }

    /// Pyr's going: the project that's open is closed, and every app that was made in the Studio, and what they've to write is on the disk before it's gone.
    pub(crate) fn close_what_was_made(&mut self) {
        self.studio.close();
        for id in self.apps.open.iter().map(|a| a.id.clone()).collect::<Vec<_>>() {
            self.close_made(&id);
        }
        super::last::write_all();
    }

    /// Each frame: those that are open go on, whether their page is on the screen or not.
    pub(crate) fn apps_step(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let engine = self.engine.clone();
        let st = engine.state();
        self.tries_step(ctx, &st, acts);
        // (Looked at first: the last one closed before it had come up went on running, with nobody to see it.)
        for (id, r) in std::mem::take(&mut *self.apps.came.lock()) {
            match (self.apps.open.iter_mut().find(|a| a.id == id), r) {
                (Some(a), Ok(r)) => a.running = Some(r),
                (Some(a), Err(e)) => a.wrong = Some(e),
                // (Closed before it was there.)
                (None, Ok(r)) => r.close(),
                (None, Err(_)) => {}
            }
        }
        for id in std::mem::take(&mut self.apps.installed) {
            self.open_anew(ctx, &st, &id);
        }
        if self.apps.open.is_empty() {
            return;
        }
        let around = super::around(&st);
        let page = self.plugins.program_page.clone().filter(|_| self.ui.plugins_open);
        let front = super::window_up(ctx);
        let mut asked = Vec::new();
        for a in &mut self.apps.open {
            let seen = front && page.as_deref().and_then(|p| p.strip_prefix(MADE)) == Some(a.id.as_str());
            if let Some(r) = &mut a.running {
                r.around(around.clone());
                r.watched(seen);
                asked.extend(r.step().into_iter().map(|q| (a.manifest.name.clone(), a.called.clone(), q)));
            }
            super::together(&engine, &st, &mut a.plays, a.running.as_mut().map(|r| (a.called.as_str(), r)));
        }
        for (name, called, q) in asked {
            self.app_asked(q, &name, Some(&called), false, acts);
        }
    }

    /// Those that are open, in the rail.
    pub(crate) fn app_buttons(&mut self, ui: &mut egui::Ui) {
        let open: Vec<(String, String)> = self.apps.open.iter().map(|a| (a.id.clone(), a.manifest.name.clone())).collect();
        for (id, name) in open {
            ui.add_space(8.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::click());
            let on = self.ui.plugins_open && self.plugins.program_page.as_deref() == Some(&format!("{MADE}{id}"));
            let hot = on || resp.hovered();
            ui.painter().rect_filled(rect, CornerRadius::same(if hot { 16 } else { 24 }), if hot { theme::ELEV2() } else { theme::ELEV() });
            self.made_icon(ui.painter(), ui.ctx(), rect.shrink(8.0), &id);
            if hot {
                let pill = Rect::from_center_size(pos2(ui.max_rect().left() + 2.0, rect.center().y), vec2(4.0, if on { 40.0 } else { 20.0 }));
                ui.painter().rect_filled(pill, theme::r(2), theme::TEXT());
            }
            let c = rect.right_bottom() - vec2(6.0, 6.0);
            ui.painter().circle_filled(c, 7.0, theme::RAIL());
            ui.painter().circle_filled(c, 5.0, theme::ONLINE());
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(&name);
            if resp.clicked() {
                self.show_made(&id);
            }
            resp.context_menu(|ui| {
                crate::menu::style(ui);
                if crate::menu::danger_item(ui, icons::close, format!("Close {name}")).clicked() {
                    self.close_made(&id);
                    ui.close();
                }
            });
        }
    }

    /// The icon of something made in the Studio: its own, or a window (an app) or a puzzle piece (a plugin) on a patch of the
    /// skin's color.
    pub(crate) fn made_icon(&mut self, p: &egui::Painter, ctx: &egui::Context, r: Rect, id: &str) {
        let key = format!("{MADE}{id}");
        let bytes = self.plugins.icons.get(&key).map(|h| h.whole.clone());
        let round = CornerRadius::same((r.width() / 4.5) as u8);
        if let Some((tex, size)) = bytes.and_then(|b| self.images.get(ctx, &format!("made-icon:{id}"), Some(b), 128).frame(0.0)) {
            p.add(egui::epaint::RectShape::filled(r, round, Color32::WHITE).with_texture(tex, crate::plugins::ui::cover_uv(size, r.size())));
            return;
        }
        p.rect_filled(r, round, theme::mix(theme::ELEV2(), theme::EMBER(), 0.22));
        let its = self.plugins.library.as_ref().and_then(|l| l.find_made(id)).map(|m| (m.what, m.manifest.icon.clone()));
        let its = its.or_else(|| self.plugins.made.get(id).map(|m| (m.what, m.manifest.icon.clone())));
        let (what, named) = its.or_else(|| self.apps.get(id).map(|a| (Default::default(), a.manifest.icon.clone()))).unwrap_or_default();
        super::little::its_icon(p, r.shrink(r.width() * 0.26), what, &named, theme::EMBER2());
    }

    /// An app's page: its name, who's in it with me, and it.
    pub(crate) fn made_page(&mut self, ctx: &egui::Context, st: &AppState, id: &str) {
        let Some(a) = self.apps.get(id) else {
            self.plugins.program_page = None;
            return;
        };
        let (name, author, together, trying) = (a.manifest.name.clone(), a.manifest.author.clone(), a.manifest.uses("together"), id.starts_with('~'));
        let with: Vec<String> = a.running.as_ref().map(|r| r.others().iter().map(|p| p.name.clone()).collect()).unwrap_or_default();
        let (words, why) = if together { in_it_with(&a.called, call_of(st, || self.engine.playing()), &with) } else { Default::default() };
        let (mut close, mut again) = (false, false);
        let covered = self.covers_apps(ctx, st);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::STAGE())).show(ctx, |ui| {
            egui::TopBottomPanel::top("made-header").exact_height(48.0).show_separator_line(false).frame(egui::Frame::new().fill(theme::MAIN()).inner_margin(egui::Margin::symmetric(16, 0))).show_inside(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
                    self.made_icon(&ui.painter().clone(), ctx, r, id);
                    ui.add_space(4.0);
                    ui.label(RichText::new(&name).font(theme::bold_font(15.5)).color(theme::TEXT()));
                    if !author.trim().is_empty() {
                        ui.label(RichText::new(format!("by {author}")).size(13.0).color(theme::DIM()));
                    }
                    if trying {
                        super::pages::pill(ui, "Trying it", theme::mix(theme::ELEV2(), theme::EMBER(), 0.3), theme::TEXT());
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close = ui.button("Close").clicked();
                        again = crate::app::icon_button(ui, 28.0, "Start it again", false, |p, r, c| icons::refresh(p, r, c, 0.0)).clicked();
                        if together {
                            ui.add_space(6.0);
                            let said = ui.label(RichText::new(&words).size(13.0).color(if with.is_empty() { theme::DIM() } else { theme::BODY() }));
                            if !why.is_empty() {
                                said.on_hover_text(why);
                            }
                            let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                            icons::people(ui.painter(), r, if with.is_empty() { theme::DIM() } else { theme::ONLINE() });
                        }
                    });
                });
                let r = ui.max_rect();
                ui.painter().line_segment([pos2(r.left() - 16.0, r.bottom()), pos2(r.right() + 16.0, r.bottom())], Stroke::new(1.0f32, theme::SHADOW_LINE()));
            });
            egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::STAGE())).show_inside(ui, |ui| {
                let area = ui.max_rect();
                let Some(a) = self.apps.open.iter_mut().find(|a| a.id == id) else { return };
                let over = a.wrong.clone().or(a.running.as_ref().and_then(|r| r.over.clone()));
                // (Its files aren't as they came, and the Library has them: got again, with what it saved as it was.)
                let mend = a.running.is_none() && !trying && self.plugins.library.as_ref().is_some_and(|l| l.find_made(id).is_some());
                match (&mut a.running, over) {
                    (_, Some(why)) => {
                        let words = if mend { format!("{name} can't be opened: {why}") } else { format!("{name} stopped: {why}") };
                        ui.painter().text(area.center() - vec2(0.0, 24.0), egui::Align2::CENTER_CENTER, words, theme::font(15.0), theme::MUTED());
                        let b = Rect::from_center_size(area.center() + vec2(0.0, 14.0), vec2(128.0, 34.0));
                        if self.plugins.progress(&format!("{MADE}{id}")).is_some() {
                            crate::films::spinner(ui, b.center(), 14.0);
                        } else if mend {
                            if ui.put(b, theme::primary_button("Get it again")).clicked() {
                                self.plugins.again_made(id);
                            }
                        } else {
                            again |= ui.put(b, theme::primary_button("Start it again")).clicked();
                        }
                    }
                    (Some(r), None) => {
                        r.on_its_own_page(ui.ctx());
                        r.show(ui, crate::titlebar::clear_of_edges(ui.ctx(), area), CornerRadius::ZERO, covered);
                    }
                    (None, None) => crate::films::spinner(ui, area.center(), 20.0),
                }
            });
        });
        if close {
            self.close_made(id);
        } else if again {
            // (Tried ones have only the files they came with: they're read out of what's running.)
            match self.apps.open.iter_mut().find(|a| a.id == id).and_then(|a| a.running.as_mut()) {
                Some(r) => r.from_the_start(ctx),
                None if !trying => {
                    self.close_made(id);
                    if let Err(e) = self.open_made(ctx, st, id) {
                        self.no(e);
                    }
                }
                None => {}
            }
        }
    }

    /// Whether something of Pyr's is over an app's page, and has the pointer and the keys.
    fn covers_apps(&self, ctx: &egui::Context, _st: &AppState) -> bool {
        self.ui.dialog.is_some() || self.ui.viewer.is_some() || self.studio.link.is_some() || egui::Popup::is_any_open(ctx) || self.plugins.scripts.open.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nobody in it with me: it says why. (Someone with another version of it open was "nobody", and an old server too.)
    #[test]
    fn it_says_why_nobodys_in_it_with_me() {
        let call = |can: bool, open: &[(&str, &str)]| Some(Call { can, open: open.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect() });
        let said = |call, with: &[&str]| in_it_with("trivia@1.1", call, &with.iter().map(|w| w.to_string()).collect::<Vec<_>>()).0;
        assert_eq!(said(None, &[]), "Join a call to play it together");
        assert_eq!(said(call(true, &[]), &[]), "Nobody else in the call has it open yet");
        assert_eq!(said(call(true, &[("Mara", "polls@1.1"), ("Mara", "trivia-2@1.0")]), &[]), "Nobody else in the call has it open yet", "that's not it at all");
        assert_eq!(said(call(true, &[("Mara", "trivia@1.0")]), &[]), "Mara has another version of it open");
        assert_eq!(said(call(true, &[("Mara", "trivia@1.0"), ("Otto", "trivia@0.9")]), &[]), "Mara and Otto have another version of it open");
        assert_eq!(said(call(true, &[("Mara", "trivia@1.0"), ("Otto", "trivia@0.9"), ("Ida", "trivia@1.0")]), &[]), "Mara and 2 others have another version of it open");
        assert_eq!(said(call(true, &[("Mara", "trivia@1.1")]), &["Mara"]), "With Mara");
        assert!(said(call(false, &[]), &[]).contains("too old"));
        // One that isn't in the Library: whatever has its name is told apart from what's another thing.
        let files = |s: &str| vec![("index.html".to_string(), s.as_bytes().to_vec())];
        let (a, b, c) = (running::goes_by("Trivia Night", &files("1")), running::goes_by("trivia night ", &files("2")), running::goes_by("Polls", &files("1")));
        let now = |mine: &str, theirs: &str| in_it_with(mine, call(true, &[("Mara", theirs)]), &[]).0;
        assert!(now(&a, &b).starts_with("Mara has another") && now(&a, &c).starts_with("Nobody"));
        assert!(!a.contains("rivia") && a.len() <= pyr_proto::play::MAX_APP && a != b);
        assert_eq!(a, running::goes_by("Trivia Night", &files("1")));
    }
}
