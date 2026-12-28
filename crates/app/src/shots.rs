//! Pictures of Pyr as it's asked to look (feature `shots` only, never in a release), to look a
//! change over without touching the mouse.
//!
//! `PYR_SHOTS=<file.json>` is a list of steps; each sets the window up, waits, and saves a picture
//! beside the file. The window has to be on the screen, but needs no focus.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui;
use serde_json::Value;

use crate::app::{Dialog, PyrApp};

#[derive(Default)]
pub struct Shots {
    steps: Option<Vec<Value>>,
    at: usize,
    set: Option<Instant>,
    asked: bool,
    dir: PathBuf,
    /// Clicks still to make, in Pyr's own window (the mouse isn't touched): where, and which button (none:
    /// only pointed at).
    clicks: Vec<(egui::Pos2, Option<egui::PointerButton>)>,
    /// Of the first: moved to, pressed, let go. (Moved and pressed at once, it's a drag.)
    part: u8,
    next: Option<Instant>,
    /// What's done with the mouse and the keys after the clicks, a frame's worth at a time.
    does: std::collections::VecDeque<Vec<egui::Event>>,
    /// This step's about the icon's menu: its clicks go there, and it's what the picture's of.
    menu: bool,
}

/// The picture of the icon's menu, once its window has it.
static MENU: std::sync::Mutex<Option<std::sync::Arc<egui::ColorImage>>> = std::sync::Mutex::new(None);

/// From that window, each time it's laid out.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn menu_taken(ctx: &egui::Context) {
    if let Some(p) = ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None })) {
        *MENU.lock().unwrap() = Some(p);
    }
}

/// What a dropped file's path goes after, among what's done.
const DROP: &str = "drop:";

/// `do`: one after another, `["drag", x, y, x, y, ...]` (pressed at the first place, let go at the last; "hold":
/// not let go), `["type", words]`, `["paste", words]`, `["drop", file]` (where the mouse is), `["key", name]` ("ctrl+" before it), `["wait", frames]`.
fn doing(v: &Value) -> std::collections::VecDeque<Vec<egui::Event>> {
    use egui::{Event, PointerButton, pos2};
    let mut out = std::collections::VecDeque::new();
    for d in v.as_array().into_iter().flatten() {
        let (what, words) = (d[0].as_str().unwrap_or_default(), d[1].as_str().unwrap_or_default());
        match what {
            "drag" | "hold" => {
                let n: Vec<f32> = d.as_array().into_iter().flatten().skip(1).filter_map(|x| Some(x.as_f64()? as f32)).collect();
                let at: Vec<egui::Pos2> = n.chunks_exact(2).map(|c| pos2(c[0], c[1])).collect();
                let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
                let (Some(&first), Some(&last)) = (at.first(), at.last()) else { continue };
                out.extend([vec![Event::PointerMoved(first)], vec![button(first, true)]]);
                for w in at.windows(2) {
                    out.extend((1..=8).map(|i| vec![Event::PointerMoved(w[0].lerp(w[1], i as f32 / 8.0))]));
                }
                if what == "drag" {
                    out.push_back(vec![button(last, false)]);
                }
            }
            "type" => out.extend(words.chars().map(|c| vec![Event::Text(c.into())])),
            "paste" => out.push_back(vec![Event::Paste(words.into())]),
            "drop" => out.push_back(vec![Event::Paste(format!("{DROP}{words}"))]),
            "key" => {
                let (ctrl, name) = words.strip_prefix("ctrl+").map_or((false, words), |n| (true, n));
                let modifiers = if ctrl { egui::Modifiers::CTRL | egui::Modifiers::COMMAND } else { Default::default() };
                if let Some(key) = egui::Key::from_name(name) {
                    out.extend([true, false].map(|pressed| vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }]));
                }
            }
            _ => out.extend((0..d[1].as_u64().unwrap_or(10)).map(|_| Vec::new())),
        }
        out.push_back(Vec::new());
    }
    out
}

impl Shots {
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub fn click(&mut self, raw: &mut egui::RawInput) {
        if self.menu == (raw.viewport_id == egui::ViewportId::ROOT) {
            return;
        }
        let Some(&(at, button)) = self.clicks.first() else {
            if let Some(e) = self.does.pop_front().filter(|_| self.set.is_some()) {
                if let Some(m) = e.iter().find_map(|e| if let egui::Event::Key { modifiers, .. } = e { Some(*modifiers) } else { None }) {
                    raw.modifiers = m;
                }
                for e in e {
                    match e {
                        egui::Event::Paste(t) if t.starts_with(DROP) => raw.dropped_files.push(egui::DroppedFile { path: Some(t[DROP.len()..].into()), ..Default::default() }),
                        e => raw.events.push(e),
                    }
                }
            }
            return;
        };
        if self.next.is_some_and(|t| Instant::now() < t) {
            return;
        }
        raw.events.push(egui::Event::PointerMoved(at));
        if let (Some(button), true) = (button, self.part > 0) {
            raw.events.push(egui::Event::PointerButton { pos: at, button, pressed: self.part == 1, modifiers: Default::default() });
        }
        self.part = if button.is_none() { 0 } else { (self.part + 1) % 3 };
        if self.part == 0 {
            self.clicks.remove(0);
        }
        self.next = Some(Instant::now() + Duration::from_millis(if self.part == 0 { 400 } else { 60 }));
    }
}

pub fn step(app: &mut PyrApp, ctx: &egui::Context) {
    let Some(file) = std::env::var_os("PYR_SHOTS").map(PathBuf::from) else { return };
    let mut s = std::mem::take(&mut app.ui.shots);
    ctx.request_repaint_after(Duration::from_millis(30));
    run(app, &mut s, ctx, &file);
    app.ui.shots = s;
}

fn run(app: &mut PyrApp, s: &mut Shots, ctx: &egui::Context, file: &PathBuf) {
    if s.steps.is_none() {
        // (Once the server's here, with its people.)
        if app.engine.state().servers.first().is_none_or(|v| v.members.len() < 2) && ctx.input(|i| i.time) < 20.0 {
            return;
        }
        let text = std::fs::read_to_string(file).unwrap_or_default();
        s.steps = Some(serde_json::from_str(&text).unwrap_or_else(|e| {
            eprintln!("shots: {e}");
            Vec::new()
        }));
        s.dir = file.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    }
    let Some(now) = s.steps.as_ref().and_then(|v| v.get(s.at)).cloned() else {
        app.engine.shutdown();
        std::process::exit(0);
    };
    let Some(since) = s.set else {
        set_up(app, ctx, &now);
        let button = |b: Option<&str>| match b {
            Some("right") => Some(egui::PointerButton::Secondary),
            Some("over") => None,
            _ => Some(egui::PointerButton::Primary),
        };
        s.clicks = now["click"].as_array().into_iter().flatten().filter_map(|p| Some((egui::pos2(p[0].as_f64()? as f32, p[1].as_f64()? as f32), button(p[2].as_str())))).collect();
        s.does = doing(&now["do"]);
        s.menu = false;
        // `tray`: where the icon's clicked for its menu (`true`: it's open already).
        #[cfg(windows)]
        {
            s.menu = !now["tray"].is_null();
            if let (Some(x), Some(y)) = (now["tray"][0].as_i64(), now["tray"][1].as_i64()) {
                eprintln!("shots: the menu: {}", crate::tray_menu::open(ctx, &app.engine, x as i32, y as i32));
            }
            if let Some(hide) = now["hide"].as_bool() {
                crate::tray::shots_hide(hide);
            }
        }
        s.next = Some(Instant::now() + Duration::from_millis(600));
        s.set = Some(Instant::now());
        s.asked = false;
        return;
    };
    let picture = ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None }));
    let picture = MENU.lock().unwrap().take().or(picture);
    if let Some(p) = picture {
        let raw: Vec<u8> = p.pixels.iter().flat_map(|c| [c.r(), c.g(), c.b()]).collect();
        let to = s.dir.join(format!("{}.png", now["name"].as_str().unwrap_or("shot")));
        if let Err(e) = image::save_buffer(&to, &raw, p.size[0] as u32, p.size[1] as u32, image::ColorType::Rgb8) {
            eprintln!("shots: {}: {e}", to.display());
        }
        s.at += 1;
        s.set = None;
        return;
    }
    if !s.asked && s.does.is_empty() && s.clicks.is_empty() && since.elapsed().as_secs_f64() > now["wait"].as_f64().unwrap_or(0.7) {
        s.asked = true;
        #[cfg(windows)]
        if let Some(menu) = crate::tray_menu::id().filter(|_| s.menu) {
            ctx.send_viewport_cmd_to(menu, egui::ViewportCommand::Screenshot(Default::default()));
            // (Asked for again if it doesn't come: a picture goes to whichever window's drawn next, and Pyr's own, hidden, drops it.)
            s.asked = false;
            s.set = Some(Instant::now() - Duration::from_secs_f64((now["wait"].as_f64().unwrap_or(0.7) - 1.0).max(0.0)));
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
    }
}

/// `channel`, `say` (a message sent there), `members`, `home`, `settings` (a page), `profile`
/// (someone's card), `status` (set mine) and `status_dialog`, `menu` (the server's), `closed`
/// (categories: "text", "voice"), `skins` (a tab of the Skins page: "gallery", "yours"), `wear` (a
/// skin), `swap` (its pieces, by whose they are; "off" for none), `mix` (kept under this name),
/// `own_cursor`, `cursor_size` (percent), `click` (places in the window, one after
/// another: `[x, y]`, with "right" or "over" for the other button or none), `parts` (the soundboard's pieces).
fn set_up(app: &mut PyrApp, ctx: &egui::Context, v: &Value) {
    let text = |k: &str| v[k].as_str().map(str::to_string);
    if let Some(m) = v["members"].as_bool() {
        app.ui.members_open = m;
    }
    let engine = app.engine.clone();
    if let Some(t) = text("status") {
        engine.say_custom_status(Some(&t), None);
    }
    let Some(key) = engine.state().servers.first().map(|s| s.key.clone()) else { return };
    let closed = |c: &str| v["closed"].as_array().into_iter().flatten().any(|x| x.as_str() == Some(c));
    engine.change_shown(&key, |s| (s.text_folded, s.voice_folded) = (closed("text"), closed("voice")));
    let st = engine.state();
    let s = &st.servers[0];
    app.ui.dialog = v["settings"].as_u64().map(|t| Dialog::Settings { tab: t as u8 });
    if v["status_dialog"].as_bool() == Some(true) {
        app.open_custom_status(&st);
    }
    app.ui.server = Some(key.clone());
    app.ui.home = v["home"].as_bool().unwrap_or(false);
    if let Some(c) = text("channel").and_then(|n| s.channels.iter().find(|c| c.name.contains(&n))) {
        app.ui.channel.insert(key.clone(), c.id);
    }
    // `call` (the voice channel, with PYR_DEV_VOICE: no microphone), `watch` (whose share, and asked to draw on it),
    // `full` (it fills the window).
    let call = text("call").and_then(|n| s.channels.iter().find(|c| c.name == n)).map(|c| c.id);
    let watch = text("watch").and_then(|n| s.voice.iter().find(|(_, p)| s.member_name(&p.user_id) == n)).map(|(who, _)| *who);
    // `board`: whose whiteboard's open in the call.
    let board = text("board").and_then(|n| s.voice.iter().find(|(_, p)| s.member_name(&p.user_id) == n)).map(|(who, _)| *who);
    app.ui.profile_card_at = None;
    app.ui.profile_card = text("profile").and_then(|n| s.members.values().find(|m| m.name == n)).map(|m| {
        let w = ctx.content_rect().width();
        (key.clone(), m.user_id.clone(), egui::Rect::from_min_size(egui::pos2(w - 560.0, 150.0), egui::vec2(200.0, 40.0)))
    });
    let to = app.ui.channel.get(&key).copied();
    drop(st);
    if let Some(c) = call {
        engine.join_voice(&key, c);
    }
    if let Some(session) = board {
        app.open_board(session);
        app.ui.fullscreen = v["full"].as_bool().and_then(|on| on.then_some(crate::whiteboard::key(session)));
    }
    if let Some(session) = watch {
        let share = pyr_engine::state::VideoKey { session, track: pyr_proto::media::track::SCREEN };
        engine.watch(share.session, share.track, true);
        engine.ask_draw(share.session);
        app.ui.pens.asked = Some((share, Instant::now()));
        app.ui.fullscreen = v["full"].as_bool().and_then(|on| on.then_some(share));
    }
    // `dm` (someone's conversation), `files` (sent there), and `play`: a song there, by the end of its name.
    if let Some(who) = text("dm") {
        let (uid, dm) = {
            let st = engine.state();
            let uid = st.servers[0].members.values().find(|m| m.name == who).map(|m| m.user_id.clone());
            let dm = uid.as_ref().and_then(|u| st.servers[0].dm_with(u)).map(|d| d.id);
            (uid, dm)
        };
        app.films.muted = true;
        match (dm, uid) {
            (Some(id), _) => {
                app.show_dm(key.clone(), id);
                for f in v["files"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                    if let Err(e) = engine.send_dm_file(&key, id, f.into()) {
                        eprintln!("shots: {f}: {e}");
                    }
                }
                let song = text("play").and_then(|n| {
                    let st = engine.state();
                    st.servers[0].logs.get(&id)?.messages.iter().rev().flat_map(|m| &m.attachments).find(|a| a.name.ends_with(&n)).map(|a| a.id.clone())
                });
                if let Some(id) = song {
                    engine.seek_song(&id, v["seek"].as_f64().unwrap_or(0.0));
                    engine.toggle_song(&id);
                }
            }
            (_, Some(uid)) => engine.open_dm(&key, &uid),
            _ => eprintln!("shots: nobody's called {who}"),
        }
    }
    if let (Some(t), Some(c)) = (text("say"), to) {
        engine.send_message(&key, c, &t, None);
    }
    let mut settings = engine.state().settings.clone();
    if let Some(id) = text("wear") {
        settings.skin = id;
    }
    for p in pyr_proto::skin::Piece::ALL {
        if let Some(from) = v["swap"][p.key()].as_str() {
            let off = from == "off";
            settings.change_piece(p, pyr_engine::config::PieceChange { off, from: if off { String::new() } else { from.into() } });
        }
    }
    if let Some(on) = v["own_cursor"].as_bool() {
        settings.own_cursor = on;
    }
    if let Some(n) = v["cursor_size"].as_u64() {
        settings.cursor_size = n as u32;
    }
    if let Some(n) = text("mix") {
        settings.keep_mix(&n);
    }
    engine.update_settings(settings);
    app.ui.plugins_open = false;
    if let Some(tab) = text("skins") {
        app.open_place(crate::plugins::Page::Skins);
        app.plugins.skins_tab = if tab == "yours" { crate::plugins::SkinsTab::Yours } else { crate::plugins::SkinsTab::Gallery };
    }
    // `library` (a tab: "apps", "plugins", "installed", "studio"), `detail` (a page in it, or the plugin that's picked),
    // `project` (one of the Studio's, by its id; "" closes it), `side` ("say", "code", "files"), `naming` (a new one's box).
    // `scenes` (their editor; those in the test's own scenes.json).
    if v["scenes"].as_bool() == Some(true) {
        app.ui.dialog = Some(crate::app::Dialog::Scenes);
    }
    if let Some(tab) = text("library") {
        use crate::plugins::Tab;
        app.open_place(crate::plugins::Page::Plugins);
        app.plugins.tab = match tab.as_str() {
            "plugins" => Tab::Plugins,
            "installed" => Tab::Installed,
            "studio" => Tab::Studio,
            _ => Tab::Library,
        };
        app.plugins.detail = text("detail").filter(|_| tab == "apps");
        app.plugins.picked = text("detail");
    }
    match text("project").as_deref() {
        Some("") => app.studio.close(),
        Some(id) => app.studio.open(ctx, id),
        None => {}
    }
    app.studio.side = match text("side").as_deref() {
        Some("code") => crate::studio::Side::Code,
        Some("files") => crate::studio::Side::Files,
        Some(_) => crate::studio::Side::Say,
        None => app.studio.side,
    };
    app.studio.naming = text("naming").map(|n| (pyr_engine::studio::Sort::App, n));
    egui::Popup::close_all(ctx);
    app.ui.server_menu = v["menu"].as_bool().filter(|on| *on).map(|_| key);
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("shots-parts"), v["parts"].as_bool().unwrap_or(false)));
}

/// The soundboard's parts and the call's icons by themselves (a call can't be photographed
/// without a microphone), each in a box as it's shown in.
pub fn parts(ctx: &egui::Context) {
    use crate::{board_volume, icons, theme};
    use egui::{Rect, pos2, vec2};
    if ctx.data(|d| d.get_temp(egui::Id::new("shots-parts"))) != Some(true) {
        return;
    }
    egui::Area::new("parts".into()).order(egui::Order::Foreground).fixed_pos(pos2(20.0, 50.0)).show(ctx, |ui| {
        let (all, _) = ui.allocate_exact_size(vec2(650.0, 745.0), egui::Sense::hover());
        ui.painter().rect_filled(all, 0.0, theme::MAIN());
        let mut y = all.top() + 10.0;
        for (i, (v, off, playing)) in [(1.0, false, false), (0.45, false, true), (1.6, false, false), (0.8, true, false)].into_iter().enumerate() {
            let r = Rect::from_min_size(pos2(all.left() + 10.0, y), vec2(466.0, board_volume::BOARD_H));
            ui.push_id(i, |ui| board_volume::board(ui, r, v, off, playing));
            y += board_volume::BOARD_H + 8.0;
        }
        type Draw = fn(&egui::Painter, Rect, egui::Color32);
        let all_icons: &[Draw] = &[
            |p, r, c| icons::mic(p, r, c, false), |p, r, c| icons::mic(p, r, c, true), |p, r, c| icons::headphones(p, r, c, false), |p, r, c| icons::headphones(p, r, c, true),
            |p, r, c| icons::camera(p, r, c, false), icons::screen, icons::gear, icons::hangup, icons::phone, icons::speaker, icons::speaker_off, icons::hash,
            |p, r, c| icons::plus(p, r, c, 2.0), icons::close, icons::lock, icons::chat, icons::people, icons::person, icons::bell, icons::info, icons::search,
            icons::add_person, icons::signal, icons::reply, icons::pencil, |p, r, c| icons::pen(p, r, c, theme::EMBER()), |p, r, c| icons::chevron(p, r, c, 0.0),
            icons::trash, icons::smile, |p, r, _| icons::flame(p, r), icons::crown, icons::cloud, icons::server, icons::link, icons::send, |p, r, c| icons::refresh(p, r, c, 0.0),
            |p, r, c| icons::download(p, r, c, 0.0), icons::leave, icons::alert, icons::puzzle, icons::tick, icons::done, |p, r, _| icons::failed(p, r),
            |p, r, c| icons::fullscreen(p, r, c, false), |p, r, c| icons::fullscreen(p, r, c, true), |p, r, _| icons::star(p, r, theme::GLOW(), true),
            |p, r, c| icons::star(p, r, c, false), |p, r, _| icons::palette(p, r), icons::palette_mono, icons::stop, icons::soundboard, icons::mixer, icons::clock,
            icons::gif, icons::eye, icons::monitor, icons::window, icons::play, |p, r, c| icons::page(p, r, theme::ELEV2(), c),
            |p, r, _| icons::shield(p, r, crate::trust::SURE, egui::Color32::WHITE, true, false),
            |p, r, _| icons::shield(p, r, crate::trust::SURE, crate::trust::SURE, false, false),
            |p, r, _| icons::shield(p, r, crate::trust::WRONG, egui::Color32::WHITE, true, true),
        ];
        for (size, side, across) in [(30.0, 44.0, 14), (18.0, 30.0, 21)] {
            for (i, draw) in all_icons.iter().enumerate() {
                let b = Rect::from_min_size(pos2(all.left() + 10.0 + (i % across) as f32 * side, y + (i / across) as f32 * side), vec2(side, side));
                draw(ui.painter(), Rect::from_center_size(b.center(), vec2(size, size)), theme::TEXT());
            }
            y += side * all_icons.len().div_ceil(across) as f32 + 6.0;
        }
        for (i, k) in [1.0f32, 1.15, 2.0, 4.0].into_iter().enumerate() {
            icons::crown_jewelled(ui.painter(), all.left() + 40.0 + 70.0 * i as f32, y, k);
        }
    });
}
