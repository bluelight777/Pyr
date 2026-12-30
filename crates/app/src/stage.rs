//! The call view: video grid / spotlight, screen-share tiles, call controls.

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Rect, RichText, Sense, Stroke, StrokeKind, pos2, vec2};
use pyr_engine::state::{AppState, RingState, ServerView, Trust, VideoKey};
use pyr_engine::video;
use pyr_proto::media::track;

use crate::app::{Act, Dialog, PyrApp, avatar, icon_button};
use crate::{icons, theme};

/// Buttons under the call (Leave, a little wider, included).
const CALL_BUTTONS: f32 = 7.0;
/// The least room the call's numbers are written in ("24 ms ping").
const STATS_LEAST: f32 = 60.0;

/// How much room there is for them left of the buttons, which are in the middle of a call bar
/// `width` wide, `n` of them.
fn stats_room(width: f32, n: f32) -> f32 {
    (width - (n * 54.0 + (n - 1.0) * 14.0 + 18.0)) / 2.0 - 28.0
}

#[derive(Clone)]
pub(crate) struct Tile {
    pub key: VideoKey,
    pub(crate) user_id: String,
    pub name: String,
    speaking: bool,
    muted: bool,
    /// In the AFK channel, where nobody's heard (0.16.23): muted, and nobody's doing.
    quiet: bool,
    deaf: bool,
    pub is_me: bool,
    screen: bool,
    /// Screen share we are (or could be) watching.
    watching: bool,
    has_camera: bool,
    volume: f32,
    /// Screen share that carries sound (on a person's own tile: theirs, while they share).
    pub(crate) has_sound: bool,
    /// A person's own tile, while they're sharing their screen (its volume is in their menu
    /// too).
    streaming: bool,
    pub(crate) stream_volume: f32,
    face: Option<egui::TextureId>,
    /// Their colors (top, bottom), from their picture (see `PyrApp::tile_tint`).
    tint: Option<(Color32, Color32)>,
    /// Who's watching this screen share (names).
    pub(crate) viewers: Vec<String>,
    /// I've muted their soundboard sounds.
    sb_muted: bool,
    /// I can server mute or deafen them (a moderator): the server, and whether they are now
    /// (`None`: that one isn't mine to do).
    moderate: Option<(String, Option<bool>, Option<bool>)>,
    /// (0.16.21) The call's server: their profile card opens there.
    server: String,
    /// (0.16.21) I can message them from their tile, as the member list's Message has it: not
    /// me, a server with messages that's connected, not a bot.
    can_dm: bool,
    /// The soundboard sound they just played, while it shows over them.
    pop: Option<Pop>,
    /// How sure I can be it's them (a shield by their name).
    trust: Trust,
    /// (0.16.22) What I can do on a screen share ([`crate::draw::may_draw`]), and whether its
    /// server passes drawings on at all.
    pub(crate) draw: crate::draw::MayDraw,
    pub(crate) draw_feature: bool,
    /// They walked away (their AFK key, 0.16.22).
    pub afk: bool,
}

/// A soundboard sound someone played, shown over their tile.
#[derive(Clone)]
struct Pop {
    emoji: String,
    name: String,
    /// Seconds since it was played.
    age: f32,
    /// The picture, for one of the server's own emoji.
    tex: Option<egui::TextureId>,
}

/// How loud someone's screen share's sound is for me (in their menu and their screen's): a
/// slider, or a note when their stream has no sound.
pub(crate) fn stream_volume_slider(ui: &mut egui::Ui, uid: &str, has_sound: bool, volume: f32, acts: &mut Vec<Act>) {
    if has_sound {
        crate::menu::header(ui, "Stream volume");
        if let Some(volume) = crate::menu::volume(ui, ("stream-volume", uid), volume) {
            acts.push(Act::StreamVolume { uid: uid.to_string(), volume });
        }
    } else {
        ui.label(RichText::new("Their stream has no sound").size(12.0).color(theme::DIM()));
    }
}

/// Where a tile is on the page, `whose`'s own (see `menu::own`): the big spot goes to whoever talks, and a menu that's open on somebody stays
/// theirs when it does. (It takes its room as `allocate_rect` does.)
pub(crate) fn on_the_page(ui: &mut egui::Ui, whose: VideoKey, rect: Rect, sense: Sense) -> egui::Response {
    ui.advance_cursor_after_rect(rect);
    ui.interact(rect, ui.id().with(("tile", whose.session, whose.track)), sense)
}

fn grid_layout(n: usize, area: Rect, gap: f32) -> Vec<Rect> {
    if n == 0 {
        return Vec::new();
    }
    let (w, h) = (area.width(), area.height());
    let mut best = (1usize, 0.0f32);
    for cols in 1..=n {
        let rows = n.div_ceil(cols);
        let tw = ((w - gap * (cols as f32 - 1.0)) / cols as f32).min((h - gap * (rows as f32 - 1.0)) / rows as f32 * 16.0 / 9.0);
        if tw > best.1 {
            best = (cols, tw);
        }
    }
    let (cols, tw) = best;
    let th = tw * 9.0 / 16.0;
    let rows = n.div_ceil(cols);
    let total_h = rows as f32 * th + (rows as f32 - 1.0) * gap;
    let mut out = Vec::new();
    for i in 0..n {
        let r = i / cols;
        let c = i % cols;
        let in_row = if r == rows - 1 { n - r * cols } else { cols };
        let row_w = in_row as f32 * tw + (in_row as f32 - 1.0) * gap;
        let x0 = area.center().x - row_w / 2.0;
        let y0 = area.center().y - total_h / 2.0;
        out.push(Rect::from_min_size(pos2(x0 + c as f32 * (tw + gap), y0 + r as f32 * (th + gap)), vec2(tw, th)));
    }
    out
}

/// One big tile and the others in a row under it. Like Discord, the row's tiles keep their
/// height and get narrower to fit a narrow window (down to nearly square-ish, then smaller).
fn focus_layout(tiles: &[Tile], focus: VideoKey, area: Rect, gap: f32) -> Vec<(usize, Rect)> {
    let others: Vec<usize> = (0..tiles.len()).filter(|i| tiles[*i].key != focus).collect();
    let n = others.len().max(1) as f32;
    let mut strip_h = (area.height() * 0.2).clamp(70.0, 150.0);
    // Room for each: full 16:9, or narrower (to 1:1) when the window is narrow...
    let room = (area.width() - gap * (n - 1.0)) / n;
    let mut tw = (strip_h * 16.0 / 9.0).min(room);
    if tw < strip_h {
        // ...and past that, the whole row shrinks.
        strip_h = tw.max(40.0);
        tw = tw.max(40.0);
    }
    let main = Rect::from_min_max(area.min, pos2(area.right(), area.bottom() - strip_h - gap));
    let mut v = vec![(tiles.iter().position(|t| t.key == focus).unwrap_or(0), main)];
    let total = n * tw + (n - 1.0) * gap;
    let x0 = area.center().x - total / 2.0;
    for (j, i) in others.into_iter().enumerate() {
        v.push((i, Rect::from_min_size(pos2(x0 + j as f32 * (tw + gap), area.bottom() - strip_h), vec2(tw, strip_h))));
    }
    v
}

/// Someone in my call, for what's said of a share's road ("your", "Mara's").
pub(crate) fn whose(st: &AppState, session: u32) -> Option<String> {
    let call = st.call.as_ref()?;
    if session == call.session {
        return Some("your".to_string());
    }
    let s = st.server(&call.server_key)?;
    let p = s.voice_in(call.channel_id).into_iter().find(|p| p.session == session)?;
    Some(format!("{}'s", s.member_name(&p.user_id)))
}

/// Fit (contain) or fill (cover) an image of `size` into `rect`; returns (draw rect, uv rect).
pub(crate) fn fit(rect: Rect, size: egui::Vec2, cover: bool) -> (Rect, Rect) {
    let full_uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    if size.x <= 0.0 || size.y <= 0.0 {
        return (rect, full_uv);
    }
    let ra = rect.width() / rect.height();
    let ia = size.x / size.y;
    if cover {
        if ia > ra {
            let u = ra / ia;
            (rect, Rect::from_min_max(pos2(0.5 - u / 2.0, 0.0), pos2(0.5 + u / 2.0, 1.0)))
        } else {
            let v = ia / ra;
            (rect, Rect::from_min_max(pos2(0.0, 0.5 - v / 2.0), pos2(1.0, 0.5 + v / 2.0)))
        }
    } else if ia > ra {
        let h = rect.width() / ia;
        (Rect::from_center_size(rect.center(), vec2(rect.width(), h)), full_uv)
    } else {
        let w = rect.height() * ia;
        (Rect::from_center_size(rect.center(), vec2(w, rect.height())), full_uv)
    }
}

/// `r` on whole pixels, and how many of them it is: a picture that's made just that big is drawn a pixel for a pixel there.
pub(crate) fn on_pixels(r: Rect, ppp: f32) -> (Rect, [u32; 2]) {
    let (corner, size) = ((r.min.to_vec2() * ppp).round(), (r.size() * ppp).round().max(vec2(1.0, 1.0)));
    (Rect::from_min_size((corner / ppp).to_pos2(), size / ppp), [size.x as u32, size.y as u32])
}

/// As much of a channel's name as comes before what else a call's header says (points).
const NAME_FIRST: f32 = 240.0;

/// What a call's header says beside the channel's name, in the `room` there is beside that: whether the encryption's in full (that wide) or in
/// short, and whether there's the question if it's really them.
fn said_beside(room: f32, full: f32, short: f32, asks: f32) -> (bool, bool) {
    if full + asks <= room {
        (true, true)
    } else if short + asks <= room {
        (false, true)
    } else {
        (full <= room, false)
    }
}

/// Whether they're as big as each other, as good as.
pub(crate) fn same_size(a: Rect, b: Rect) -> bool {
    (a.size() - b.size()).abs().max_elem() < 0.01
}

impl PyrApp {
    pub fn stage(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, st: &AppState, s: &ServerView, acts: &mut Vec<Act>) {
        let Some(call) = st.call.as_ref() else { return };
        // A direct message's or group's call (its chat is under it, not beside it): who else is
        // in the conversation.
        let dm_with = s.is_private(call.channel_id).then(|| s.others_in(call.channel_id, &st.my_uid));
        let channel_name = st.call_place(&call.server_key, call.channel_id);

        // ---- header
        let topic = s.channel(call.channel_id).map(|c| c.topic.trim().to_string()).unwrap_or_default();
        egui::TopBottomPanel::top("stage-header")
            .exact_height(52.0)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(theme::STAGE()).inner_margin(egui::Margin::symmetric(16, 0)))
            .show_inside(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    // Right to left first (chat, view, the encryption pill), so they never sit on
                    // top of the name and topic, which get what's left and are cut to fit.
                    let wide = ui.available_width() > 820.0;
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        // (A direct message's call has its chat right under it.)
                        if dm_with.is_none() {
                            let open = self.ui.call_chat_open;
                            let tip = if open { "Hide chat" } else { "Show chat" };
                            // The call's chat has messages you haven't seen: the button says so, and how many (0.17.2; it was a white dot on its corner).
                            let b = match crate::trail::of(s, call.channel_id).filter(|_| !open) {
                                Some((whose, n)) => crate::trail::button(ui, 32.0, whose, n, wide, tip),
                                None => icon_button(ui, 32.0, tip, open, |p, r, c| icons::chat(p, r, c)),
                            };
                            if b.clicked() {
                                self.ui.call_chat_open = !open;
                            }
                            ui.add_space(6.0);
                        }
                        // (Two of you in a call of your own are side by side anyway.)
                        let tiles = s.voice_in(call.channel_id).iter().map(|p| 1 + p.tracks.iter().any(|t| t.id == track::SCREEN) as usize).sum::<usize>();
                        if dm_with.is_none() || tiles > 2 {
                            let grid = self.ui.grid_view;
                            let tip = if grid { "Speaker view: whoever talks gets the big spot" } else { "Grid view: everyone the same size" };
                            if ui.button(if grid { "Speaker view" } else { "Grid view" }).on_hover_text(tip).clicked() {
                                self.ui.grid_view = !grid;
                                self.ui.focus = None;
                            }
                            ui.add_space(8.0);
                        }
                        let others: Vec<String> = s.voice_in(call.channel_id).iter().map(|p| p.user_id.clone()).filter(|u| *u != st.my_uid).collect();
                        // Everyone else here made sure of: their Pyrs sign their keys, so nobody
                        // else can be given the call's (the code has nothing more to say).
                        let all_sure = !others.is_empty() && others.iter().all(|u| st.verified.contains_key(u));
                        // In a call with one other person you haven't made sure of: talking
                        // already, it's the easiest time to compare words.
                        let busy = others.first().is_some_and(|u| st.handshakes.iter().any(|h| &h.with == u));
                        let asks = (others.len() == 1 && !all_sure && wide && !busy && s.has(pyr_proto::control::HANDSHAKE_FEATURE)).then(|| format!("Make sure it's {}", s.member_name(&others[0])));
                        let (in_full, in_short) = if all_sure && call.e2ee_ready {
                            ("End-to-end encrypted · you made sure of everyone here".to_string(), "Made sure of all".to_string())
                        } else {
                            (format!("End-to-end encrypted · call code {}", call.call_code), call.call_code.clone())
                        };
                        // (0.18.1) The channel's name comes first: what's beside it is said in full where there's room for all of that name too.
                        let says = |t: &str, font| ui.painter().layout_no_wrap(t.to_string(), font, Color32::WHITE).size().x;
                        let gap = ui.spacing().item_spacing.x;
                        let name_w = (crate::emoji::text_width(ui.painter(), &channel_name, theme::bold_font(15.5)) + 1.0).min(NAME_FIRST) + 28.0 + 3.0 * gap;
                        let pill = |t: &str| says(t, theme::font(12.5)) + 36.0 + 2.0 * gap;
                        let asks_w = asks.as_ref().map_or(0.0, |t| says(t, egui::TextStyle::Button.resolve(ui.style())) + 2.0 * ui.spacing().button_padding.x + 6.0 + 2.0 * gap);
                        let (full, asks) = match said_beside(ui.available_width() - name_w, pill(&in_full), pill(&in_short), asks_w) {
                            (full, true) => (full && wide, asks),
                            (full, false) => (full && wide, None),
                        };
                        let (fill, stroke, text) = if call.e2ee_ready || others.is_empty() {
                            (
                                Color32::from_rgba_unmultiplied(0x6c, 0xc0, 0x70, 26),
                                Color32::from_rgba_unmultiplied(0x6c, 0xc0, 0x70, 70),
                                if full { in_full } else { in_short },
                            )
                        } else {
                            (theme::ELEV(), theme::LINE(), if wide { "Exchanging encryption keys…".to_string() } else { "Keys…".to_string() })
                        };
                        let resp = egui::Frame::new()
                            .fill(fill)
                            .stroke(Stroke::new(1.0f32, stroke))
                            .corner_radius(12)
                            .inner_margin(egui::Margin::symmetric(10, 3))
                            .show(ui, |ui| {
                                // The header lays out right to left: the text first, then the
                                // lock to its left.
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(text).size(12.5).color(Color32::from_rgb(0xbf, 0xe3, 0xbc)));
                                    let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                                    icons::lock(ui.painter(), r, theme::ONLINE());
                                });
                            })
                            .response
                            .interact(Sense::click());
                        let tip = if all_sure && call.e2ee_ready {
                            format!("End-to-end encrypted, and you made sure of everyone here: their Pyrs sign their keys, so no one else (not even the server) can listen in. Call code {} (click to copy).", call.call_code)
                        } else {
                            format!(
                                "End-to-end encrypted, call code {}. Everyone in the call should see the same code. If they do, no one (not even the server) can listen in. Or make sure of each person (right-click their name: Make sure it's them), and you won't need it. Click to copy.",
                                call.call_code
                            )
                        };
                        if resp.on_hover_text(tip).clicked() {
                            acts.push(Act::Copy(call.call_code.clone()));
                        }
                        if let Some(asks) = asks {
                            ui.add_space(6.0);
                            if ui.button(asks).on_hover_text("Compare six words out loud: ten seconds, and Pyr remembers").clicked() {
                                acts.push(Act::CompareWords { key: s.key.clone(), uid: others[0].clone() });
                            }
                        }
                        ui.add_space(8.0);
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                            if dm_with.is_some() {
                                icons::phone(ui.painter(), r, theme::ONLINE());
                            } else {
                                icons::speaker(ui.painter(), r, theme::MUTED());
                            }
                            let w = ui.available_width();
                            crate::emoji::name_line(ui, &channel_name, theme::bold_font(15.5), theme::TEXT(), Some(w), &mut |_| None);
                            // The channel's topic, like a text channel's header.
                            if !topic.is_empty() && ui.available_width() > 60.0 {
                                let (sep, _) = ui.allocate_exact_size(vec2(1.0, 22.0), Sense::hover());
                                ui.painter().rect_filled(sep, 0, theme::LINE());
                                ui.add(egui::Label::new(RichText::new(&topic).size(13.0).color(theme::MUTED())).truncate()).on_hover_text(&topic);
                            }
                        });
                    });
                });
            });

        // ---- controls
        egui::TopBottomPanel::bottom("stage-controls")
            .exact_height(84.0)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(theme::STAGE()))
            .show_inside(ui, |ui| self.call_controls(ui, st, acts));

        // ---- the AFK channel, and why it's quiet (0.16.23), over the buttons
        if st.in_afk_channel() {
            egui::TopBottomPanel::bottom("stage-afk")
                .exact_height(46.0)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(theme::STAGE()))
                .show_inside(ui, |ui| afk_line(ui, st.deafened_in_afk()));
        }

        // ---- the mixer, over the buttons (it slides up when opened)
        let open = ctx.animate_bool_with_time(egui::Id::new("mixer-open"), self.ui.mixer_open, 0.22);
        if open > 0.0 {
            let eased = 1.0 - (1.0 - open).powi(3);
            egui::TopBottomPanel::bottom("stage-mixer")
                .exact_height((crate::mixer::HEIGHT * eased).max(1.0))
                .show_separator_line(false)
                .resizable(false)
                .frame(egui::Frame::new().fill(theme::STAGE()))
                .show_inside(ui, |ui| {
                    ui.set_clip_rect(ui.max_rect());
                    self.mixer_panel(ui, st, s, call, acts);
                });
        }

        // ---- tiles
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::STAGE())).show_inside(ui, |ui| {
            let mut tiles: Vec<Tile> = Vec::new();
            let mut parts: Vec<_> = s.voice_in(call.channel_id);
            parts.sort_by_key(|p| (p.session != call.session, p.session));
            for p in &parts {
                tiles.push(self.call_tile(ctx, st, s, call, p, false));
                if p.tracks.iter().any(|t| t.id == track::SCREEN) {
                    tiles.push(self.call_tile(ctx, st, s, call, p, true));
                }
                if self.ui.board.shows(call.session) == Some(p.session) {
                    tiles.push(Tile { key: crate::whiteboard::key(p.session), speaking: false, ..self.call_tile(ctx, st, s, call, p, false) });
                }
            }
            if self.ui.focus.map(|f| !tiles.iter().any(|t| t.key == f)).unwrap_or(false) {
                self.ui.focus = None;
            }
            // Two of you in a call of your own: side by side (like Discord's), not one big.
            let pair = dm_with.is_some() && tiles.len() <= 2;
            let focus = self.ui.focus.or_else(|| if self.ui.grid_view || pair { None } else { self.follow_speaker(&tiles) });
            let area = ui.max_rect().shrink2(vec2(16.0, 8.0));
            let gap = 10.0;
            // A direct message's call: the other person keeps a place beside you while they
            // aren't in it (ringing, or not there). A group's: those it's ringing for; and while
            // nobody's answered, everyone it rang (who said no, or didn't answer: Ring again).
            let alone = !parts.iter().any(|p| p.user_id != st.my_uid);
            let ringing: Vec<String> = st
                .outgoing_call
                .as_ref()
                .filter(|o| o.server_key == call.server_key && o.channel_id == call.channel_id)
                .map(|o| o.to.iter().filter(|w| alone || (o.state == RingState::Ringing && !o.declined.contains(w))).cloned().collect())
                .unwrap_or_default();
            let ghosts: Vec<String> = match &dm_with {
                Some(others) if others.len() == 1 => others.iter().filter(|w| !parts.iter().any(|p| &p.user_id == *w)).cloned().collect(),
                Some(others) => others.iter().filter(|w| ringing.contains(w) && !parts.iter().any(|p| &p.user_id == *w)).cloned().collect(),
                None => Vec::new(),
            };
            // (0.16.21) The tile shown big (the others in a row under it), if one is.
            let big = focus.filter(|_| tiles.len() > 1 && ghosts.is_empty());
            let rects: Vec<(usize, Rect)> = match big {
                Some(f) => focus_layout(&tiles, f, area, gap),
                None => grid_layout(tiles.len() + ghosts.len(), area, gap).into_iter().enumerate().collect(),
            };
            for (i, rect) in rects {
                match tiles.get(i).cloned() {
                    Some(t) => {
                        let is_big = big == Some(t.key);
                        if t.key.track == crate::whiteboard::TRACK {
                            self.board_tile(ui, ctx, st, &t, rect, acts);
                            continue;
                        }
                        self.tile(ui, ctx, st, &t, rect, is_big, crate::meter::Style::now(&st.settings), acts)
                    }
                    None => {
                        if let Some(w) = ghosts.get(i - tiles.len()) {
                            self.ringing_tile(ui, st, s, w, rect, acts);
                        }
                    }
                }
            }
            // (Nobody's asked over to the AFK channel: nobody could talk with them there.)
            if tiles.len() == 1 && dm_with.is_none() && !tiles[0].quiet {
                ui.painter().text(
                    pos2(area.center().x, area.bottom() - 14.0),
                    egui::Align2::CENTER_BOTTOM,
                    "You're the only one here. Invite a friend from the server menu.",
                    theme::font(13.0),
                    theme::DIM(),
                );
            }
        });
    }

    /// `p`'s tile in the call: theirs, or (`screen`) their screen's.
    pub(crate) fn call_tile(&mut self, ctx: &egui::Context, st: &AppState, s: &ServerView, call: &pyr_engine::state::CallView, p: &pyr_proto::control::VoiceParticipant, screen: bool) -> Tile {
        if screen {
            return screen_tile(st, s, call, p);
        }
        let me = p.session == call.session;
        let name = s.member_name(&p.user_id);
        let trust = crate::trust::shown(st, &p.user_id, &name).map(|(t, _)| t).unwrap_or(Trust::Unknown);
        let can_dm = !me && s.has(pyr_proto::control::DMS_FEATURE) && s.status.is_connected() && !s.is_bot(&p.user_id);
        let has_cam = p.tracks.iter().any(|t| t.id == track::CAMERA);
        // (A moving picture moves while they talk.)
        let face = self.face_moving(ctx, s, &p.user_id, call.speaking.contains(&p.session));
        let pop = crate::soundboard::recent_pop(call, p.session).map(|(x, age)| Pop {
            emoji: x.emoji.clone(),
            name: x.name.clone(),
            age,
            tex: crate::soundboard::custom_emoji_id(&x.emoji).and_then(|id| self.custom_emoji_tex(ctx, &s.key, &id)),
        });
        Tile {
            key: VideoKey { session: p.session, track: track::CAMERA },
            user_id: p.user_id.clone(),
            name: name.clone(),
            speaking: call.speaking.contains(&p.session),
            muted: p.self_mute || p.server_mute,
            quiet: p.afk,
            deaf: p.self_deaf || p.server_deaf || p.afk_deaf,
            is_me: me,
            screen: false,
            watching: false,
            has_camera: has_cam,
            volume: st.user_volumes.get(&p.user_id).copied().unwrap_or(1.0),
            has_sound: p.tracks.iter().any(|t| t.id == track::SCREEN_AUDIO),
            streaming: p.tracks.iter().any(|t| t.id == track::SCREEN),
            stream_volume: st.stream_volumes.get(&p.user_id).copied().unwrap_or(1.0),
            face,
            tint: self.tile_tint(s, &p.user_id),
            viewers: Vec::new(),
            sb_muted: st.settings.soundboard_muted.contains(&p.user_id),
            moderate: {
                let (m, d) = crate::app::moderate(st, s, &p.user_id);
                // (Not in the AFK channel: see `server_voice_items`.)
                let m = m && !p.afk;
                (m || d).then(|| (s.key.clone(), m.then_some(p.server_mute), d.then_some(p.server_deaf)))
            },
            server: s.key.clone(),
            can_dm,
            pop,
            trust: trust.clone(),
            draw: Default::default(),
            draw_feature: false,
            afk: if me { st.i_am_afk() } else { s.members.get(&p.user_id).is_some_and(|m| m.afk) },
        }
    }

    /// The tile of whoever is talking (not you), kept for a moment after they stop so the view
    /// doesn't jump at every pause; `None` until someone talks.
    fn follow_speaker(&mut self, tiles: &[Tile]) -> Option<VideoKey> {
        let now = std::time::Instant::now();
        let current = self.ui.speaker_focus.filter(|(k, _)| tiles.iter().any(|t| t.key == *k));
        let speaking: Vec<VideoKey> = tiles.iter().filter(|t| t.speaking && !t.is_me && !t.screen).map(|t| t.key).collect();
        let next = match current {
            Some((k, _)) if speaking.contains(&k) => Some((k, now)),
            // Someone else talks: switch, unless the last switch was a moment ago.
            Some((k, at)) => match speaking.first() {
                Some(s) if now.duration_since(at) > std::time::Duration::from_millis(1500) => Some((*s, now)),
                _ => Some((k, at)),
            },
            None => speaking.first().map(|s| (*s, now)),
        };
        self.ui.speaker_focus = next;
        next.map(|(k, _)| k)
    }

    /// `big`: it's the tile shown big, the others in a row under it.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tile(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, st: &AppState, t: &Tile, rect: Rect, big: bool, style: crate::meter::Style, acts: &mut Vec<Act>) {
        // (0.16.24: gone in on their screen, a drag moves it about.)
        let zooms = t.screen && rect.height() >= crate::zoom::LEAST;
        let gone_in = zooms && self.ui.zooms.get(&t.key).is_some_and(|z| z.on());
        let resp = on_the_page(ui, t.key, rect, if gone_in { Sense::click_and_drag() } else { Sense::click() });
        // (0.17.3: Escape gets out of it.)
        if t.screen && t.watching && !t.is_me {
            self.ui.esc.shows(t.key, rect);
        }
        // Their voice meter, in `style` (not on a screen share's tile: theirs is on their own).
        let style = if t.screen { crate::meter::Style::Off } else { style };
        let p = ui.painter_at(rect);
        // A watched stream's resolution and frame rate, in the corner left of its badges.
        let mut quality: Option<crate::share_note::Said> = None;
        // Behind them: their picture's own color, deep and darker at the top, like Discord's.
        let bg = match t.tint.filter(|_| !t.screen) {
            Some((top, bottom)) => {
                paint_tint(&p, rect, top, bottom);
                theme::mix(top, bottom, 0.5)
            }
            None => {
                p.rect_filled(rect, crate::theme::r(12), theme::TILE());
                theme::TILE()
            }
        };
        let tex = if t.screen && !t.watching { None } else if t.screen || t.has_camera { self.texture(t.key) } else { None };
        // (0.16.22) Drawing on it: while the pen has the picture, a click there draws.
        let mut pen = false;
        match tex {
            Some((id, size)) => {
                let (whole, uv) = fit(rect, size, !t.screen);
                // (0.17.3) In the slim window a share's made just as small as it's shown there: on whole pixels.
                let slim = (t.screen && self.compact.on()).then(|| on_pixels(whole, ctx.pixels_per_point()));
                let whole = slim.map_or(whole, |s| s.0);
                if t.screen {
                    p.rect_filled(rect, crate::theme::r(12), Color32::BLACK);
                }
                let over = ui.rect_contains_pointer(rect);
                // Where all of the picture is, and what of it shows: everything, or the part gone in on.
                let img = if zooms { self.ui.zooms.entry(t.key).or_default().turn(ui, &resp, rect, whole, over, self.ui.pens.pen == Some(t.key)) } else { whole };
                if let (Some((_, pixels)), Some(on)) = (slim, self.textures.get_mut(&t.key)) {
                    on.small = same_size(img, whole).then_some(pixels);
                }
                let (r, uv) = if zooms { crate::zoom::shown(rect, img) } else { (whole, uv) };
                // The picture itself rounded like the tile (whatever's behind shows round it).
                let radius = crate::theme::rf(12.0).min(r.width() / 2.0).min(r.height() / 2.0).max(0.0);
                p.add(egui::epaint::RectShape::filled(r, egui::CornerRadius::same(radius.round() as u8), Color32::WHITE).with_texture(id, uv));
                if t.screen && !t.is_me {
                    let fps = self.fps.get(&t.key).map(|f| f.2).unwrap_or(0.0);
                    // (0.16.24: and what's holding it back, if something is: its sender says.)
                    let whose = |session: u32| whose(st, session);
                    let note = self.engine.video_note(t.key);
                    quality = Some(crate::share_note::said(&t.name, size.y as u32, fps, note.as_ref(), rect.width() >= 520.0, whose));
                }
                if t.screen {
                    let ink = crate::draw::ShareInk {
                        key: t.key,
                        img,
                        area: rect,
                        may: t.draw,
                        feature: t.draw_feature,
                        mine: t.is_me,
                        pointer: over,
                        full: false,
                        button: None,
                    };
                    pen = self.share_ink(ui, ctx, st, ink, acts);
                }
                if zooms {
                    // (Left of the full screen button, and of the pen's where it is.)
                    let pens = t.draw_feature && (t.is_me || t.draw != crate::draw::MayDraw::No);
                    let at = crate::zoom::Place {
                        area: rect,
                        whole,
                        picture: id,
                        right: rect.right() - if pens { 90.0 } else { 50.0 },
                        size: 34.0,
                        below: 10.0,
                        down: 12.0,
                        over,
                        pen,
                    };
                    let its = ui.id().with(("zoom", t.key.session));
                    self.ui.zooms.entry(t.key).or_default().controls(ui, its, at);
                }
            }
            None => {
                if t.screen && t.watching && !t.is_me {
                    // (0.18.1) Asked for, by two clicks on their name say: it's on its way, and there's nothing to press any more.
                    p.rect_filled(rect, crate::theme::r(12), Color32::from_rgb(0x16, 0x12, 0x10));
                    on_its_way(ui, &p, rect, &t.name);
                } else if t.screen {
                    p.rect_filled(rect, crate::theme::r(12), Color32::from_rgb(0x16, 0x12, 0x10));
                    // LIVE, who's sharing and Watch Stream, stacked in the room above the name
                    // label; a small tile (the row under the big one) keeps what fits.
                    let (top, bottom) = (rect.top() + 8.0, rect.bottom() - 40.0);
                    let room = bottom - top;
                    let show_badge = room >= 64.0;
                    let show_text = room >= 100.0 && rect.width() >= 240.0;
                    let btn_h = if room >= 100.0 { 34.0 } else { 30.0 };
                    let mut h = if t.is_me { 0.0 } else { btn_h };
                    if show_badge {
                        h += 30.0;
                    }
                    if show_text || t.is_me {
                        h += 26.0;
                    }
                    let x = rect.center().x;
                    let mut y = top + ((room - h) / 2.0).max(0.0);
                    if show_badge {
                        let badge = Rect::from_center_size(pos2(x, y + 11.0), vec2(48.0, 22.0));
                        p.rect_filled(badge, crate::theme::r(5), theme::LIVE());
                        p.text(badge.center(), egui::Align2::CENTER_CENTER, "LIVE", theme::bold_font(12.0), Color32::WHITE);
                        y += 30.0;
                    }
                    if show_text || t.is_me {
                        p.text(pos2(x, y + 9.0), egui::Align2::CENTER_CENTER, format!("{} is sharing their screen", t.name), theme::font(14.0), theme::TEXT());
                        y += 26.0;
                    }
                    if !t.is_me {
                        let b = Rect::from_center_size(pos2(x, y + btn_h / 2.0), vec2(140f32.min(rect.width() - 16.0), btn_h));
                        let watch = egui::UiBuilder::new().id(ui.id().with(("watch", t.key.session))).max_rect(b).layout(Layout::centered_and_justified(egui::Direction::TopDown));
                        let br = ui.scope_builder(watch, |ui| ui.add(theme::primary_button("Watch Stream"))).inner;
                        if br.clicked() {
                            acts.push(Act::Watch { session: t.key.session, track: track::SCREEN, on: true });
                            // Like Discord: the stream you start watching takes the big spot.
                            self.ui.focus = Some(t.key);
                        }
                    }
                } else {
                    let r = (rect.height().min(rect.width()) * 0.2).clamp(18.0, 64.0);
                    if style == crate::meter::Style::Glow {
                        self.meters.show_halo(&p, rect.center(), r, t.key.session);
                    }
                    avatar(&p, rect.center(), r, &t.user_id, &t.name, t.speaking, bg, t.face);
                    if t.has_camera {
                        p.text(rect.center() + vec2(0.0, r + 16.0), egui::Align2::CENTER_CENTER, "starting video…", theme::font(11.5), theme::DIM());
                    }
                }
            }
        }
        // (0.16.22) Walked away: the tile darkened, and AFK big in its corner, so nobody waits for
        // an answer from someone who isn't there.
        if t.afk {
            p.rect_filled(rect, crate::theme::r(12), Color32::from_black_alpha(110));
            let big = rect.height() > 160.0;
            let size = if big { vec2(74.0, 28.0) } else { vec2(48.0, 20.0) };
            let b = Rect::from_min_size(rect.right_top() + vec2(-size.x - 10.0, 10.0), size);
            p.rect_filled(b, crate::theme::r(8), crate::app::IDLE);
            p.text(b.center() + vec2(0.0, 0.5), egui::Align2::CENTER_CENTER, "AFK", theme::bold_font(if big { 16.0 } else { 12.0 }), Color32::from_rgb(0x2a, 0x1c, 0x05));
        }
        // name label
        let label = if t.screen { format!("{}'s screen", t.name) } else if t.is_me { format!("{} (you)", t.name) } else { t.name.clone() };
        let galley = ui.fonts_mut(|f| f.layout_no_wrap(label, theme::bold_font(12.5), theme::TEXT()));
        let icon_w = if t.muted || t.deaf { 18.0 } else { 0.0 };
        let shield_w = if t.trust == Trust::Unknown { 0.0 } else { 16.0 };
        let meter_w = if style == crate::meter::Style::Off { 0.0 } else { 34.0 };
        let text_w = galley.size().x;
        let lr = Rect::from_min_size(rect.left_bottom() + vec2(10.0, -34.0), vec2(text_w + 16.0 + icon_w + shield_w + meter_w, 24.0));
        p.rect_filled(lr, crate::theme::r(6), Color32::from_black_alpha(150));
        if t.deaf {
            icons::headphones(&p, Rect::from_min_size(lr.min + vec2(6.0, 4.0), vec2(16.0, 16.0)), if t.quiet { theme::MUTED() } else { theme::LIVE() }, true);
        } else if t.muted {
            icons::mic(&p, Rect::from_min_size(lr.min + vec2(6.0, 4.0), vec2(16.0, 16.0)), if t.quiet { theme::MUTED() } else { theme::LIVE() }, true);
        }
        p.galley(lr.min + vec2(8.0 + icon_w, 12.0 - galley.size().y / 2.0), galley, theme::TEXT());
        if shield_w > 0.0 {
            crate::trust::shield(&p, Rect::from_min_size(pos2(lr.left() + 8.0 + icon_w + text_w + 4.0, lr.center().y - 7.0), vec2(12.0, 14.0)), &t.trust);
        }
        if meter_w > 0.0 {
            let m = Rect::from_min_max(pos2(lr.right() - meter_w + 2.0, lr.center().y - 6.5), pos2(lr.right() - 7.0, lr.center().y + 6.5));
            self.meters.show(&p, m, style, t.key.session, true);
        }
        let mut right = rect.right() - 10.0;
        if t.screen && t.watching && !t.is_me {
            let b = Rect::from_min_size(pos2(right - 48.0, rect.top() + 10.0), vec2(48.0, 22.0));
            p.rect_filled(b, crate::theme::r(5), theme::LIVE());
            p.text(b.center(), egui::Align2::CENTER_CENTER, "LIVE", theme::bold_font(12.0), Color32::WHITE);
            right = b.left() - 6.0;
        }
        if t.screen && !t.viewers.is_empty() {
            // How many are watching (who, on hover), like Discord.
            let n = t.viewers.len().to_string();
            let g = ui.painter().layout_no_wrap(n, theme::bold_font(12.0), Color32::WHITE);
            let b = Rect::from_min_size(pos2(right - (30.0 + g.size().x), rect.top() + 10.0), vec2(30.0 + g.size().x, 22.0));
            p.rect_filled(b, crate::theme::r(5), Color32::from_black_alpha(170));
            icons::eye(&p, Rect::from_min_size(b.min + vec2(6.0, 4.0), vec2(16.0, 14.0)), Color32::WHITE);
            p.galley(pos2(b.left() + 25.0, b.center().y - g.size().y / 2.0), g, Color32::WHITE);
            let id = ui.id().with(("viewers", t.key.session));
            let names = t.viewers.join("\n");
            ui.interact(b, id, egui::Sense::hover()).on_hover_text(format!("Watching:\n{names}"));
            right = b.left() - 6.0;
        }
        if let Some(q) = quality {
            let color = if q.held { theme::EMBER2() } else { theme::MUTED() };
            let g = ui.fonts_mut(|f| f.layout_no_wrap(q.label, theme::font(11.5), color));
            let b = Rect::from_min_size(pos2(right - g.size().x - 12.0, rect.top() + 10.0), vec2(g.size().x + 12.0, 22.0));
            p.rect_filled(b, crate::theme::r(5), Color32::from_black_alpha(150));
            p.galley(b.min + vec2(6.0, 11.0 - g.size().y / 2.0), g, color);
            ui.interact(b, ui.id().with(("quality", t.key.session, t.key.track)), Sense::hover()).on_hover_text(q.more);
        }
        if t.screen && t.has_sound && (t.watching || t.is_me) {
            // Little speaker next to the name: this stream has sound (muted look at 0%).
            let s = Rect::from_min_size(lr.right_top() + vec2(6.0, 0.0), vec2(24.0, 24.0));
            p.rect_filled(s, crate::theme::r(6), Color32::from_black_alpha(150));
            let c = if t.stream_volume <= 0.001 && !t.is_me { theme::LIVE() } else { theme::TEXT() };
            icons::speaker(&p, s.shrink(4.0), c);
        }
        if t.speaking {
            p.rect_stroke(rect, crate::theme::r(12), Stroke::new(3.0f32, theme::GLOW()), StrokeKind::Inside);
        }
        // A soundboard sound they just played: its emoji pops up over them, and what it was
        // shows in the corner.
        if let Some(pop) = &t.pop {
            let face_r = (rect.height().min(rect.width()) * 0.2).clamp(18.0, 64.0);
            let size = (face_r * 1.1).clamp(22.0, 64.0);
            let at = rect.center() + vec2(face_r * 0.95, -face_r * 0.75);
            let tex = pop.tex;
            crate::soundboard::paint_pop(&p, at, size, &pop.emoji, pop.age, &mut |_| tex);
            let (_, _, alpha) = crate::soundboard::pop_motion(pop.age);
            let g = ui.fonts_mut(|f| f.layout_no_wrap(pop.name.clone(), theme::bold_font(12.0), theme::TEXT().gamma_multiply(alpha)));
            let b = Rect::from_min_size(rect.left_top() + vec2(10.0, 10.0), vec2(g.size().x + 34.0, 24.0));
            p.rect_filled(b, crate::theme::r(6), Color32::from_black_alpha((150.0 * alpha) as u8));
            icons::soundboard(&p, Rect::from_min_size(b.min + vec2(7.0, 4.0), vec2(16.0, 16.0)), theme::EMBER2().gamma_multiply(alpha));
            p.galley(pos2(b.left() + 28.0, b.center().y - g.size().y / 2.0), g, theme::TEXT());
            ctx.request_repaint();
        }
        if resp.hovered() {
            p.rect_stroke(rect, crate::theme::r(12), Stroke::new(1.0f32, theme::LINE()), StrokeKind::Inside);
        }
        // Full screen: for a stream (or camera) that's showing video.
        let can_full = tex.is_some();
        let mut go_full = false;
        // (Checked by pointer position: once the pointer is on the button, the tile itself
        // no longer counts as hovered.)
        if can_full && ui.rect_contains_pointer(rect) {
            let b = Rect::from_min_size(rect.right_bottom() + vec2(-44.0, -44.0), vec2(34.0, 34.0));
            let br = ui.interact(b, ui.id().with(("full", t.key.session, t.key.track)), Sense::click());
            p.rect_filled(b, crate::theme::r(6), Color32::from_black_alpha(if br.hovered() { 210 } else { 150 }));
            icons::fullscreen(&p, b.shrink(9.0), theme::TEXT(), false);
            go_full |= br.on_hover_text("Full screen (double-click)").clicked();
        }
        // Their whiteboard, at the top right: with the pointer on them, or while there's something on it.
        let boards = !t.screen && self.boards_here(st, t.key.session, &t.user_id);
        if boards {
            self.board_button(ui, st, t, rect);
        }
        // A click on it (once it's surely not the start of a double-click).
        let mut clicked = false;
        // (0.18.1) Two open the screen they're sharing: on their own tile (where their camera's on, two make that fill the screen as
        // they did, but on their name), and on the one that says they are, before it's watched.
        let on_name = resp.interact_pointer_pos().or_else(|| resp.hover_pos()).is_some_and(|p| lr.contains(p));
        let shares = if t.screen { !t.is_me && !t.watching } else { t.streaming && (!can_full || on_name) };
        let asked = st.server(&t.server).filter(|_| !pen && (shares || self.ui.name_click.is_some_and(|c| c.waits(resp.id))));
        if let Some(s) = asked {
            if resp.clicked() && self.ui.pending_click.is_some_and(|(k, _)| k == t.key) {
                self.ui.pending_click = None;
            }
            let open = self.ui.profile_card.as_ref().is_some_and(|(k, u, r)| *k == t.server && *u == t.user_id && *r == rect);
            clicked = self.one_click(&resp, st, s, &t.user_id, open, acts);
        } else if can_full && resp.double_clicked() && !pen {
            go_full = true;
            self.ui.pending_click = None;
        } else if resp.clicked() && !go_full && !pen {
            // Wait a moment before focusing: the click may be the start of a double-click.
            if can_full {
                self.ui.pending_click = Some((t.key, std::time::Instant::now()));
            } else {
                clicked = true;
            }
        }
        if let Some((k, at)) = self.ui.pending_click {
            if k == t.key {
                let wait = std::time::Duration::from_millis(350);
                if at.elapsed() >= wait {
                    self.ui.pending_click = None;
                    clicked = true;
                } else {
                    ctx.request_repaint_after(wait - at.elapsed());
                }
            }
        }
        if clicked {
            if big && !t.is_me && !t.screen {
                // (0.16.21) Someone's big tile: their profile card, with Message on it, opens by
                // the click, as a click on their name does, and closes again at the next (Blue's
                // choice, for Prog on Omarchy, who wanted to message him from his tile). A small
                // tile still becomes the big one; a screen share still focuses as it did.
                let open = self.ui.profile_card.as_ref().is_some_and(|(k, u, r)| *k == t.server && *u == t.user_id && *r == rect);
                if open {
                    self.ui.profile_card = None;
                } else {
                    // (Where it was clicked; a moment after, for a tile with video, where the
                    // pointer is.)
                    let at = resp.interact_pointer_pos().or_else(|| ctx.input(|i| i.pointer.interact_pos())).unwrap_or(rect.center());
                    self.ui.profile_card = Some((t.server.clone(), t.user_id.clone(), rect));
                    self.ui.profile_card_at = Some((rect, at));
                }
            } else {
                self.ui.focus = if self.ui.focus == Some(t.key) { None } else { Some(t.key) };
            }
        }
        if go_full {
            self.ui.fullscreen = Some(t.key);
        }
        let (uid, name, key) = (t.user_id.clone(), t.name.clone(), t.key);
        let is_me = t.is_me;
        let screen = t.screen;
        let watching = t.watching;
        let vol = t.volume;
        let (has_sound, svol, streaming) = (t.has_sound, t.stream_volume, t.streaming);
        let sb_muted = t.sb_muted;
        let moderate = t.moderate.clone().filter(|_| !screen);
        let dm_on = t.can_dm.then(|| t.server.clone());
        // (Ticking your own Mute or Deafen leaves the menu open, like Discord.)
        egui::Popup::context_menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            crate::menu::style(ui);
            // (0.16.21) Message them, first, as in the member list's menu (Prog, on Omarchy:
            // right-clicking Blue's tile in a call had no way to message him).
            if let Some(server) = &dm_on {
                if crate::menu::item(ui, crate::icons::chat, "Message").clicked() {
                    acts.push(Act::OpenDm { key: server.clone(), uid: uid.clone() });
                    ui.close();
                }
                ui.separator();
            }
            if is_me && !screen {
                // Your own Mute and Deafen, as in the voice channel list (deafened counts as
                // muted too), like Discord.
                let (muted, deafened) = self.engine.voice_prefs();
                let m = muted || deafened;
                if crate::menu::check_item(ui, |p, r, c| crate::icons::mic(p, r, c, false), m, "Mute", false).clicked() {
                    acts.push(Act::Mute(!m));
                }
                if crate::menu::check_item(ui, |p, r, c| crate::icons::headphones(p, r, c, false), deafened, "Deafen", false).clicked() {
                    acts.push(Act::Deafen(!deafened));
                }
                ui.separator();
            }
            // (0.17.3: on my own tile and on my share's.)
            if is_me && crate::app::sharing(st) {
                crate::app::stop_sharing(ui, st, acts);
                ui.separator();
            }
            if !is_me {
                // Mute this person (or just their stream's sound) on this PC, like Discord.
                let (now, label) = if screen { (svol, "Mute stream") } else { (vol, "Mute") };
                let muted = now <= 0.001;
                if crate::menu::check_item(ui, crate::icons::speaker_off, muted, if screen && !has_sound { "Mute stream (it has no sound now)" } else { label }, false).clicked() {
                    let slot = (uid.clone(), screen);
                    let volume = if muted {
                        self.ui.premute_volume.remove(&slot).filter(|v| *v > 0.001).unwrap_or(1.0)
                    } else {
                        self.ui.premute_volume.insert(slot, now);
                        0.0
                    };
                    acts.push(if screen { Act::StreamVolume { uid: uid.clone(), volume } } else { Act::Volume { uid: uid.clone(), volume } });
                    ui.close();
                }
                // Their soundboard sounds, for me only (everyone else still hears them).
                if !screen && crate::menu::check_item(ui, crate::icons::soundboard, sb_muted, "Mute their soundboard", false).clicked() {
                    acts.push(Act::MuteSoundboard { uid: uid.clone(), muted: !sb_muted });
                    ui.close();
                }
                ui.separator();
            }
            if !is_me && screen {
                stream_volume_slider(ui, &uid, has_sound, svol, acts);
            } else if !is_me {
                crate::menu::header(ui, &format!("{name}'s volume"));
                if let Some(volume) = crate::menu::volume(ui, ("volume", &uid), vol) {
                    acts.push(Act::Volume { uid: uid.clone(), volume });
                }
                // Sharing their screen: its sound's volume too, right here (like their voice's).
                if streaming {
                    stream_volume_slider(ui, &uid, has_sound, svol, acts);
                }
            }
            // A moderator's Server Mute and Server Deafen, in red like Discord's.
            if let Some((server, mute, deaf)) = &moderate {
                if !is_me {
                    ui.separator();
                }
                if let Some(on) = *mute {
                    if crate::menu::check_item(ui, |p, r, c| crate::icons::mic(p, r, c, false), on, "Server Mute", true).clicked() {
                        acts.push(Act::ServerMute { key: server.clone(), uid: uid.clone(), muted: !on });
                    }
                }
                if let Some(on) = *deaf {
                    if crate::menu::check_item(ui, |p, r, c| crate::icons::headphones(p, r, c, false), on, "Server Deafen", true).clicked() {
                        acts.push(Act::ServerDeafen { key: server.clone(), uid: uid.clone(), deafened: !on });
                    }
                }
                ui.separator();
            }
            if screen && watching && !is_me && crate::menu::item_keys(ui, crate::icons::stop, "Stop watching", "Esc").clicked() {
                acts.push(Act::Watch { session: key.session, track: track::SCREEN, on: false });
                ui.close();
            }
            if boards && crate::menu::item(ui, crate::icons::whiteboard, "Whiteboard").clicked() {
                self.open_board(key.session);
                ui.close();
            }
            if can_full && crate::menu::item(ui, |p, r, c| crate::icons::fullscreen(p, r, c, false), "Full screen").clicked() {
                self.ui.fullscreen = Some(key);
                ui.close();
            }
            // (0.17.3: in the slim window, into one of its own.)
            if can_full && self.compact.on() && screen && watching && !is_me && crate::menu::item(ui, crate::icons::pop_out, "Pop out").clicked() {
                acts.push(Act::Popped { key, on: true });
                ui.close();
            }
            if can_full && zooms {
                let now = ui.input(|i| i.time);
                let z = self.ui.zooms.entry(key).or_default();
                if crate::menu::item(ui, crate::icons::search, "Zoom in").on_hover_text("The mouse wheel does it too").clicked() {
                    z.step(true, now);
                    ui.close();
                }
                if z.on() && crate::menu::item(ui, |p, r, c| crate::icons::refresh(p, r, c, 0.0), "Reset zoom").clicked() {
                    z.reset(now);
                    ui.close();
                }
            }
            if crate::menu::item(ui, crate::icons::eye, if self.ui.focus == Some(key) { "Exit focus" } else { "Focus" }).clicked() {
                self.ui.focus = if self.ui.focus == Some(key) { None } else { Some(key) };
                ui.close();
            }
        });
    }

    #[allow(unused_assignments)]
    fn call_controls(&mut self, ui: &mut egui::Ui, st: &AppState, acts: &mut Vec<Act>) {
        let Some(call) = st.call.as_ref() else { return };
        // (One more while my share has sound: its mute.)
        let n = CALL_BUTTONS + (call.screen_on && call.stream_audio_on) as u8 as f32;
        // The numbers, beside the buttons. (With no room for them there, they're left out: the ping
        // is in the voice panel too. A sound problem is said however little room there is.)
        let room = stats_room(ui.max_rect().width(), n);
        if room >= STATS_LEAST || call.audio_error.is_some() {
            let stt = &call.stats;
            let loss = if stt.audio_received + stt.audio_lost > 0 {
                stt.audio_lost as f32 * 100.0 / (stt.audio_received + stt.audio_lost) as f32
            } else {
                0.0
            };
            let mut lines = vec![format!("{} ms ping · jitter {:.0} ms", stt.rtt_ms, stt.jitter_ms), format!("buffer {} ms · loss {:.1}%", stt.buffer_ms, loss)];
            // Which line says the share was lowered (it explains itself on hover).
            let mut lowered_line = None;
            if call.camera_on || call.screen_on {
                match stt.sending {
                    // (Lowered: to suit the connection, ours or a viewer's, see `video::adapt`.)
                    Some(s) => {
                        // (The frames that went out, and from which encoder: 0.13.26.)
                        let encoder = match s.encoder {
                            video::ENCODER_NVIDIA => " · NVIDIA encoder",
                            video::ENCODER_AMD => " · AMD encoder",
                            video::ENCODER_INTEL => " · Intel encoder",
                            video::ENCODER_CARD => " · card's encoder",
                            _ if call.screen_on => " · processor encoder",
                            _ => "",
                        };
                        let still = if s.still { " (screen still)" } else { "" };
                        lines.push(format!("sending {}p {} fps{still} · {:.1} Mbps{encoder}", s.height, s.sent_fps, s.kbps as f32 / 1000.0));
                        if s.lowered {
                            lowered_line = Some(lines.len());
                            lines.push("lowered to fit the connection".into());
                        }
                    }
                    None => lines.push(format!("sending {} kbps", stt.video_send_kbps)),
                }
            }
            if let Some(err) = &call.audio_error {
                lines = vec!["Audio problem:".into(), err.clone()];
                lowered_line = None;
            }
            // Keep the text clear of the call buttons; anything longer is cut with "…" and shown in
            // full on hover.
            let r = ui.max_rect();
            let width = room.max(STATS_LEAST);
            let color = if call.audio_error.is_some() { theme::LIVE() } else { theme::DIM() };
            let mut cut = false;
            // (The lines centred on the bar, 14 apart.)
            let top = r.center().y - (lines.len() as f32 - 1.0) * 7.0;
            for (i, l) in lines.iter().enumerate() {
                let mut job = egui::text::LayoutJob::simple(l.clone(), theme::font(11.0), color, width);
                job.wrap.max_rows = 1;
                job.wrap.break_anywhere = true;
                job.wrap.overflow_character = Some('…');
                let galley = ui.fonts_mut(|f| f.layout_job(job));
                cut |= galley.elided;
                let pos = pos2(r.left() + 16.0, top + i as f32 * 14.0 - galley.size().y / 2.0);
                ui.painter().galley(pos, galley, color);
            }
            if cut {
                let area = Rect::from_min_size(pos2(r.left() + 16.0, top - 8.0), vec2(width, 2.0 + lines.len() as f32 * 14.0));
                ui.interact(area, ui.id().with("call-stats"), Sense::hover()).on_hover_text(lines.join("\n"));
            } else if let Some(i) = lowered_line {
                let area = Rect::from_min_size(pos2(r.left() + 16.0, top + i as f32 * 14.0 - 8.0), vec2(width, 16.0));
                ui.interact(area, ui.id().with("call-lowered"), Sense::hover()).on_hover_text(
                    "What you share goes out smaller or at fewer frames a second than the quality you picked, so it \
                     stays smooth: your upload, or a viewer's connection, can't carry more right now. It goes back up \
                     by itself when there's room.",
                );
            }
        }
        let (muted, deafened) = self.engine.voice_prefs();
        // Deafened is muted too (unmuting undeafens), like Discord.
        let muted = muted || deafened;
        let full = ui.max_rect();
        let size = 54.0;
        let gap = 14.0;
        let total = n * size + (n - 1.0) * gap + 18.0;
        let mut x = full.center().x - total / 2.0;
        let y = full.center().y - 4.0;
        let mut button = |ui: &mut egui::Ui, w: f32, fill: Color32, tip: &str, draw: &dyn Fn(&egui::Painter, Rect)| -> egui::Response {
            let r = Rect::from_center_size(pos2(x + w / 2.0, y), vec2(w, size));
            x += w + gap;
            let resp = ui.allocate_rect(r, Sense::click());
            let f = if resp.hovered() { fill.gamma_multiply(1.25) } else { fill };
            ui.painter().rect_filled(r, crate::theme::r((size / 2.0) as u8), f);
            draw(ui.painter(), Rect::from_center_size(r.center(), vec2(24.0, 24.0)));
            crate::tips::on(resp, tip)
        };
        let base = theme::HOVER();
        let on = theme::lit();
        // (0.16.23: in the AFK channel nobody's heard, and there are no cameras, screens or sounds:
        // those buttons are faint there, and say so.)
        let quiet = st.in_afk_channel();
        let faint = theme::DIM().gamma_multiply(0.7);
        let unheard = Self::unheard(st);
        let mic_off = muted || unheard.is_some();
        let tip = unheard.map_or(if muted { "Unmute" } else { "Mute" }, |(why, _)| why);
        if button(ui, size, if mic_off && !quiet { Color32::from_rgb(0x4a, 0x1f, 0x1f) } else { base }, tip, &|p, r| {
            icons::mic(p, r, unheard.map(|(_, c)| c).unwrap_or(if mic_off { theme::LIVE() } else { theme::TEXT() }), mic_off)
        })
        .clicked()
        {
            match unheard {
                Some((why, _)) => acts.push(Act::Toast(why.into(), false)),
                None => acts.push(Act::Mute(!muted)),
            }
        }
        let cam_tip = if quiet {
            pyr_engine::AFK_NOTHING
        } else if call.camera_on {
            "Turn off camera"
        } else if st.settings.camera_off() {
            "Your camera is off in Settings (Voice & Video)"
        } else {
            "Turn on camera"
        };
        if button(ui, size, if call.camera_on { on } else { base }, cam_tip, &|p, r| {
            icons::camera(p, r, if quiet { faint } else if call.camera_on { theme::EMBER2() } else { theme::TEXT() }, false)
        })
        .clicked()
        {
            if quiet {
                acts.push(Act::Toast(pyr_engine::AFK_NOTHING.into(), false));
            } else {
                acts.push(Act::Camera(!call.camera_on));
            }
        }
        let share_tip = if quiet {
            pyr_engine::AFK_NOTHING
        } else if !call.screen_on {
            "Share your screen"
        } else if crate::app::draw_passed_on(st, call) || call.stream_audio_on {
            "Stop sharing (right-click for its options)"
        } else {
            "Stop sharing"
        };
        let share = button(ui, size, if call.screen_on { on } else { base }, share_tip, &|p, r| {
            icons::screen(p, r, if quiet { faint } else if call.screen_on { theme::EMBER2() } else { theme::TEXT() })
        });
        crate::app::share_menu(&share, st, call, acts);
        if share.clicked() {
            if quiet {
                acts.push(Act::Toast(pyr_engine::AFK_NOTHING.into(), false));
            } else if call.screen_on {
                acts.push(Act::StopScreen);
            } else {
                acts.push(Act::RefreshDevices);
                self.ui.dialog = Some(Dialog::ScreenPicker { selected: None });
            }
        }
        // My stream's sound, muted from my end (while sharing with sound).
        if call.screen_on && call.stream_audio_on {
            let m = call.stream_muted;
            if button(ui, size, if m { Color32::from_rgb(0x4a, 0x1f, 0x1f) } else { base }, if m { "Unmute your stream's sound" } else { "Mute your stream's sound (the picture goes on)" }, &|p, r| {
                if m { icons::speaker_off(p, r, theme::LIVE()) } else { icons::speaker(p, r, theme::TEXT()) }
            })
            .clicked()
            {
                acts.push(Act::StreamMuted(!m));
            }
        }
        let sb_open = self.soundboard_open();
        // (0.16.24, Blue: "make it a circle like the rest." Its volume, beside it in 0.16.23, is in the
        // soundboard it opens; the wheel and a right-click have it here too, as on the voice panel's.)
        let sb_tip = if quiet { "Soundboard (its sounds don't play in the AFK channel)".to_string() } else { crate::board_volume::button_tip(st) };
        let sb = button(ui, size, if sb_open { on } else { base }, &sb_tip, &|p, r| {
            icons::soundboard(p, r, if sb_open { theme::EMBER2() } else if quiet { faint } else { theme::TEXT() });
        });
        self.soundboard_anchor(crate::soundboard::FROM_CALL, sb.rect);
        crate::board_volume::on_button(ui, &sb, st, self.engine.sounds_playing(), acts);
        if sb.clicked() {
            self.toggle_soundboard(st, crate::soundboard::FROM_CALL);
        }
        let mixer_open = self.ui.mixer_open;
        if button(ui, size, if mixer_open { on } else { base }, if mixer_open { "Close the mixer" } else { "Mixer: everyone's voice and stream volume" }, &|p, r| {
            icons::mixer(p, r, if mixer_open { theme::EMBER2() } else { theme::TEXT() })
        })
        .clicked()
        {
            self.ui.mixer_open = !mixer_open;
        }
        let unhearing = Self::unhearing(st);
        let deaf = deafened || unhearing.is_some();
        let tip = unhearing.map_or(if deafened { "Undeafen" } else { "Deafen" }, |(why, _)| why);
        if button(ui, size, if deaf && !st.deafened_in_afk() { Color32::from_rgb(0x4a, 0x1f, 0x1f) } else { base }, tip, &|p, r| {
            icons::headphones(p, r, unhearing.map(|(_, c)| c).unwrap_or(if deaf { theme::LIVE() } else { theme::TEXT() }), deaf)
        })
        .clicked()
        {
            match unhearing {
                Some((why, _)) => acts.push(Act::Toast(why.into(), false)),
                None => acts.push(Act::Deafen(!deafened)),
            }
        }
        if button(ui, size + 18.0, theme::LIVE(), "Leave call", &|p, r| icons::hangup(p, r, Color32::WHITE)).clicked() {
            acts.push(Act::Leave);
        }
    }
}

/// "Nobody can talk here", in the middle of the AFK channel's call view: grey, with the moon that
/// says idle (it's how the place is meant to be, nothing to fix).
fn afk_line(ui: &mut egui::Ui, deaf: bool) {
    let r = ui.max_rect();
    let text = if deaf {
        "Everyone here is muted and deafened. Join another channel to talk and hear again."
    } else {
        "Nobody can talk in the AFK channel, and cameras, screens and sounds are off here."
    };
    let mut job = egui::text::LayoutJob::simple(text.into(), theme::font(13.0), theme::MUTED(), (r.width() - 96.0).max(60.0));
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    let g = ui.fonts_mut(|f| f.layout_job(job));
    let (w, cut) = (g.size().x + 50.0, g.elided);
    let pill = Rect::from_center_size(r.center(), vec2(w, 32.0));
    ui.painter().rect_filled(pill, crate::theme::r(16), theme::ELEV());
    crate::app::moon(ui.painter(), pos2(pill.left() + 20.0, pill.center().y), 7.0, theme::ELEV());
    ui.painter().galley(pos2(pill.left() + 34.0, pill.center().y - g.size().y / 2.0), g, theme::MUTED());
    if cut {
        ui.interact(pill, ui.id().with("afk-line"), Sense::hover()).on_hover_text(text);
    }
}

/// In the middle of a share's tile from when it's asked for till its first picture is there: a ring that goes round, and what's on its way,
/// where there's room for that.
fn on_its_way(ui: &egui::Ui, p: &egui::Painter, rect: Rect, name: &str) {
    let words = [format!("Opening {name}'s screen…"), "Opening their screen…".to_string()]
        .into_iter()
        .map(|w| p.layout_no_wrap(w, theme::font(14.0), theme::TEXT()))
        .find(|g| g.size().x <= rect.width() - 32.0 && rect.height() >= 130.0);
    let ring = (rect.height() * 0.24).clamp(14.0, 28.0);
    let at = rect.center() - vec2(0.0, if words.is_some() { 16.0 } else { 0.0 });
    egui::Spinner::new().color(theme::MUTED()).paint_at(ui, Rect::from_center_size(at, egui::Vec2::splat(ring)));
    if let Some(g) = words {
        p.galley(pos2(rect.center().x - g.size().x / 2.0, at.y + ring / 2.0 + 12.0), g, theme::TEXT());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (0.18.1) A share that's been asked for says so till it's there: whole words inside its tile, clear of the name in its corner, in the big
    /// spot, in the row under it and in the compact window, whoever's it is.
    #[test]
    fn a_share_on_its_way_says_so() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        for (w, h) in [(1290.0, 720.0), (640.0, 360.0), (356.0, 200.0), (280.0, 158.0), (232.0, 130.0), (160.0, 90.0), (120.0, 67.0)] {
            for name in ["Mara", "Bartholomew of the Long Winters"] {
                let rect = Rect::from_min_size(pos2(20.0, 20.0), vec2(w, h));
                let raw = || egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1400.0, 800.0))), ..Default::default() };
                let page = |ctx: &egui::Context| {
                    egui::CentralPanel::default().show(ctx, |ui| on_its_way(ui, &ui.painter_at(rect), rect, name));
                };
                let _ = ctx.run(raw(), page);
                let out = ctx.run(raw(), page);
                let said: Vec<(String, Rect)> = out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some((t.galley.text().to_string(), t.visual_bounding_rect())) } else { None }).collect();
                let case = format!("{name}, {w} by {h}: {said:?}");
                assert_eq!(said.len(), usize::from(h >= 130.0 && w >= 200.0), "{case}");
                for (words, at) in said {
                    assert!(words.starts_with("Opening ") && words.ends_with(" screen…"), "{case}");
                    assert!(rect.shrink(8.0).contains_rect(at) && at.bottom() < rect.bottom() - 34.0, "{case}");
                    assert!(name != "Mara" || w < 250.0 || words.contains("Mara's"), "{case}");
                }
                assert!(out.shapes.iter().any(|s| matches!(s.shape, egui::Shape::Path(_))), "{case}: something goes round");
            }
        }
    }

    /// (0.18.1) A call's header leaves the channel's name whole: the encryption's in short before that's cut, and the question goes before it is.
    #[test]
    fn a_calls_name_comes_first() {
        let (full, short, asks) = (380.0, 210.0, 140.0);
        for room in 0..900 {
            let (in_full, asked) = said_beside(room as f32, full, short, asks);
            let takes = if in_full { full } else { short } + if asked { asks } else { 0.0 };
            assert!(takes <= room as f32 || !in_full && !asked, "{room}: {takes}");
        }
        assert_eq!(said_beside(520.0, full, short, asks), (true, true));
        assert_eq!(said_beside(519.0, full, short, asks), (false, true));
        assert_eq!(said_beside(349.0, full, short, asks), (false, false));
        assert_eq!(said_beside(400.0, full, short, 0.0), (true, true), "with no question there's room again");
    }

    /// (0.17.3) In the slim window a share's on whole pixels, at any of the sizes a screen's things can have, and never none.
    #[test]
    fn a_picture_on_whole_pixels() {
        for ppp in [1.0, 1.25, 1.5, 1.75, 2.0] {
            for i in 0..40 {
                let r = Rect::from_min_size(pos2(7.0 + i as f32 * 0.37, 90.0 - i as f32 * 0.71), vec2(120.0 + i as f32 * 3.3, 67.5 + i as f32 * 1.86));
                let (on, [w, h]) = on_pixels(r, ppp);
                let is_whole = |v: f32| (v * ppp - (v * ppp).round()).abs() < 0.01;
                assert!([on.min.x, on.min.y, on.max.x, on.max.y].into_iter().all(is_whole), "{on:?} at {ppp}");
                assert!((on.width() * ppp - w as f32).abs() < 0.01 && (on.height() * ppp - h as f32).abs() < 0.01);
                assert!((on.min - r.min).length() <= 0.71 / ppp + 0.001 && (on.max - r.max).length() <= 1.5 / ppp, "{r:?} is at {on:?}");
            }
        }
        assert_eq!(on_pixels(Rect::from_min_size(pos2(1.0, 1.0), vec2(0.1, 0.1)), 1.5).1, [1, 1]);
        assert!(same_size(Rect::from_min_size(pos2(0.0, 0.0), vec2(9.0, 5.0)), Rect::from_min_size(pos2(40.0, 2.0), vec2(9.0, 5.004))));
    }

    /// The numbers beside the call's buttons: written with room for them, left out where there isn't;
    /// and the buttons fit in the narrowest window's bar.
    #[test]
    fn the_calls_numbers_keep_clear_of_its_buttons() {
        assert!(stats_room(1088.0, CALL_BUTTONS) > 120.0);
        assert!(stats_room(648.0, CALL_BUTTONS) < STATS_LEAST);
        assert!(CALL_BUTTONS * 54.0 + (CALL_BUTTONS - 1.0) * 14.0 + 18.0 <= 480.0);
    }

    /// Somebody in a call.
    fn somebody(session: u32) -> Tile {
        Tile {
            key: VideoKey { session, track: track::CAMERA },
            user_id: format!("u{session}"),
            name: String::new(),
            speaking: false,
            muted: false,
            quiet: false,
            deaf: false,
            is_me: false,
            screen: false,
            watching: false,
            has_camera: false,
            volume: 1.0,
            has_sound: false,
            streaming: false,
            stream_volume: 1.0,
            face: None,
            tint: None,
            viewers: Vec::new(),
            sb_muted: false,
            moderate: None,
            server: String::new(),
            can_dm: false,
            pop: None,
            trust: Trust::Unknown,
            draw: Default::default(),
            draw_feature: false,
            afk: false,
        }
    }

    /// (Dec 27) Blue: "when Prog tries to adjust Chimbita's volume it's not working". A menu belonged to the spot it was opened on: whoever talked next took
    /// the big spot and the open menu with it, and the slider moved their volume. It's the person's now, wherever they're drawn from then on.
    #[test]
    fn a_menu_stays_with_whoever_it_was_opened_on() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0));
        let button = |at: egui::Pos2, button, pressed| egui::Event::PointerButton { pos: at, button, pressed, modifiers: Default::default() };
        // (`first`: who's there and who has the big spot when the menu's opened, on `whose`; `then`: the same from there on. Returns whose menu it is by then,
        // and everybody's volume once its slider has been pulled all the way down.)
        let pulled = |named: bool, first: (&[u32], u32), then: (&[u32], u32), whose: u32| {
            let ctx = egui::Context::default();
            theme::install(&ctx);
            let mut volumes = std::collections::BTreeMap::from([(1, 1.0f32), (2, 1.0), (3, 1.0), (4, 1.0)]);
            let mut frame = |(there, big): (&[u32], u32), events: Vec<egui::Event>| {
                let (mut open, mut places) = (None, Vec::new());
                let _ = ctx.run(egui::RawInput { screen_rect: Some(area), events, ..Default::default() }, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let tiles: Vec<Tile> = there.iter().map(|s| somebody(*s)).collect();
                        for (i, r) in focus_layout(&tiles, somebody(big).key, area, 10.0) {
                            let (t, who) = (&tiles[i], there[i]);
                            places.push((who, r));
                            let resp = if named { on_the_page(ui, t.key, r, Sense::click()) } else { ui.allocate_rect(r, Sense::click()) };
                            egui::Popup::context_menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                                crate::menu::style(ui);
                                let top = ui.cursor().top();
                                if let Some(v) = crate::menu::volume(ui, ("volume", &t.user_id), volumes[&who]) {
                                    volumes.insert(who, v);
                                }
                                open = Some((who, Rect::from_x_y_ranges(ui.min_rect().x_range(), top..=top + 30.0)));
                            });
                        }
                    });
                });
                (open, places, volumes.clone())
            };
            let at = frame(first, vec![]).1.iter().find(|p| p.0 == whose).unwrap().1.center();
            for e in [egui::Event::PointerMoved(at), button(at, egui::PointerButton::Secondary, true), button(at, egui::PointerButton::Secondary, false)] {
                frame(first, vec![e]);
            }
            frame(first, vec![]);
            assert_eq!(frame(first, vec![]).0.map(|o| o.0), Some(whose), "it opens on whoever was clicked");
            frame(then, vec![]);
            let (whose_now, slider) = frame(then, vec![]).0.expect("it's still open");
            // (The knob's at 100%, the middle of its track; the numbers beside it take 66.)
            let knob = pos2(slider.left() + (slider.width() - 66.0) / 2.0, slider.center().y);
            let end = pos2(slider.left() + 4.0, knob.y);
            for e in [egui::Event::PointerMoved(knob), button(knob, egui::PointerButton::Primary, true), egui::Event::PointerMoved(end), button(end, egui::PointerButton::Primary, false)] {
                frame(then, vec![e]);
            }
            let volumes = frame(then, vec![]).2;
            (whose_now, volumes.into_iter().filter(|v| v.1 != 1.0).collect::<Vec<_>>())
        };
        let all: &[u32] = &[1, 2, 3];
        // Somebody else talks and has the big spot; the menu was opened on who had it, or on somebody in the row.
        for (whose, talks) in [(2, 3), (2, 1), (3, 1)] {
            for had in [2, 3] {
                assert_eq!(pulled(true, (all, had), (all, talks), whose), (whose, vec![(whose, 0.0)]), "{whose}'s menu, {had} big and then {talks}");
            }
        }
        // Somebody comes in, or goes, while a share (here: 4's place) stays big.
        assert_eq!(pulled(true, (&[4, 2, 3], 4), (&[4, 1, 2, 3], 4), 3), (3, vec![(3, 0.0)]), "one more before them in the row");
        assert_eq!(pulled(true, (&[4, 1, 2, 3], 4), (&[4, 2, 3], 4), 2), (2, vec![(2, 0.0)]), "one less");
        // (As it was: named by the order they're drawn in, it's the next one's menu and their volume.)
        assert_eq!(pulled(false, (all, 2), (all, 3), 2), (3, vec![(3, 0.0)]));
        assert_eq!(pulled(false, (&[4, 2, 3], 4), (&[4, 1, 2, 3], 4), 3), (2, vec![(2, 0.0)]));
    }

    #[test]
    fn focus_row_shrinks_to_fit_narrow_windows() {
        for (w, n) in [(1400.0, 4), (620.0, 4), (380.0, 4), (300.0, 6), (1000.0, 2)] {
            let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(w, 700.0));
            let tiles: Vec<Tile> = (1..=n).map(somebody).collect();
            let rects = focus_layout(&tiles, tiles[0].key, area, 10.0);
            assert_eq!(rects.len(), n as usize);
            assert_eq!(rects[0].0, 0, "the focused tile comes first");
            assert!(rects[0].1.height() > rects[1].1.height() * 2.0, "{w}: the focused one is big");
            for (_, r) in &rects {
                assert!(area.expand(0.5).contains_rect(*r), "{w}x{n}: {r:?} spills out of {area:?}");
            }
            let row = &rects[1..];
            for pair in row.windows(2) {
                assert!(pair[0].1.right() <= pair[1].1.left(), "no overlap");
            }
            // Wide windows keep 16:9; narrow ones get skinnier (like Discord's).
            let r = row[0].1;
            if w >= 1400.0 {
                assert!((r.width() / r.height() - 16.0 / 9.0).abs() < 0.01);
            } else if w <= 620.0 {
                assert!(r.width() / r.height() < 16.0 / 9.0 - 0.1, "{w}: {r:?}");
            }
        }
    }

    #[test]
    fn grid_fits_inside_area() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 600.0));
        for n in 1..12 {
            let rects = grid_layout(n, area, 10.0);
            assert_eq!(rects.len(), n);
            for r in rects {
                assert!(area.expand(0.5).contains_rect(r), "{n}: {r:?}");
            }
        }
    }

    #[test]
    fn fit_contain_and_cover() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(160.0, 90.0));
        let (r, uv) = fit(rect, vec2(100.0, 100.0), false);
        assert!((r.width() - 90.0).abs() < 0.01 && uv == Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)));
        let (r, uv) = fit(rect, vec2(100.0, 100.0), true);
        assert_eq!(r, rect);
        assert!((uv.height() - 0.5625).abs() < 0.01);
    }
}

impl PyrApp {
    /// A stream or camera filling the whole screen. Returns false (and leaves full screen)
    /// when there's nothing to show, so the normal window draws instead.
    pub fn fullscreen_ui(&mut self, ctx: &egui::Context, st: &AppState, acts: &mut Vec<Act>) -> bool {
        let Some(key) = self.ui.fullscreen else {
            if self.ui.fullscreen_on {
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
                self.ui.fullscreen_on = false;
            }
            return false;
        };
        if key.track == crate::whiteboard::TRACK {
            return self.board_full(ctx, st, key.session, acts);
        }
        let texture = st.call.as_ref().and_then(|_| self.texture(key));
        // (With the pen in hand, Esc puts it down first: `share_ink` takes it.)
        let exit_key = self.ui.pens.pen != Some(key) && crate::esc::pressed(ctx);
        let Some((id, size)) = texture.filter(|_| !exit_key) else {
            self.ui.fullscreen = None;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            self.ui.fullscreen_on = false;
            return false;
        };
        if !self.ui.fullscreen_on {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
            self.ui.fullscreen_on = true;
        }
        // Who it is, from the call's participants.
        let name = st
            .call
            .as_ref()
            .and_then(|c| st.server(&c.server_key).map(|s| (c, s)))
            .and_then(|(c, s)| s.voice_in(c.channel_id).into_iter().find(|p| p.session == key.session).map(|p| s.member_name(&p.user_id)))
            .unwrap_or_default();
        let mut leave = false;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::BLACK)).show(ctx, |ui| {
            let rect = ui.max_rect();
            let screen = key.track == track::SCREEN;
            // (0.16.24: gone in on their screen, a drag moves it about.)
            let gone_in = screen && self.ui.zooms.get(&key).is_some_and(|z| z.on());
            let resp = ui.allocate_rect(rect, if gone_in { Sense::click_and_drag() } else { Sense::click() });
            let (whole, uv) = fit(rect, size, false);
            let over = ui.rect_contains_pointer(rect);
            let img = if screen { self.ui.zooms.entry(key).or_default().turn(ui, &resp, rect, whole, over, self.ui.pens.pen == Some(key)) } else { whole };
            let (r, uv) = if screen { crate::zoom::shown(rect, img) } else { (whole, uv) };
            let mut mesh = egui::Mesh::with_texture(id);
            mesh.add_rect_with_uv(r, uv, Color32::WHITE);
            ui.painter().add(egui::Shape::mesh(mesh));
            // Controls appear while the mouse moves, then get out of the way.
            let moving = ctx.input(|i| i.pointer.time_since_last_movement() < 2.5);
            // (0.16.22) What's drawn on it, and the pen.
            let mut pens = false;
            let pen = screen && {
                let (may, feature, mine) = st
                    .call
                    .as_ref()
                    .and_then(|c| st.server(&c.server_key).map(|s| (crate::draw::may_draw(s, key.session, c.session), s.has(pyr_proto::control::SCREEN_DRAW_FEATURE), c.session == key.session)))
                    .unwrap_or_default();
                pens = feature && (mine || may != crate::draw::MayDraw::No);
                self.share_ink(ui, ctx, st, crate::draw::ShareInk { key, img, area: rect, may, feature, mine, pointer: moving, full: true, button: None }, acts)
            };
            if moving {
                let bar = Rect::from_min_size(rect.left_top(), vec2(rect.width(), 52.0));
                ui.painter().rect_filled(bar, CornerRadius::ZERO, Color32::from_black_alpha(150));
                let what = if screen { format!("{name}'s screen") } else { name.clone() };
                ui.painter().text(
                    bar.left_center() + vec2(20.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    match (pen, screen) {
                        (true, _) => format!("{what}  ·  Drawing on it: Esc puts the pen down"),
                        (_, true) => format!("{what}  ·  Esc or double-click to exit full screen  ·  Mouse wheel to zoom"),
                        _ => format!("{what}  ·  Esc or double-click to exit full screen"),
                    },
                    theme::font(14.0),
                    theme::TEXT(),
                );
                // Exit at the bottom right, like Discord's.
                let b = Rect::from_min_size(rect.right_bottom() + vec2(-58.0, -58.0), vec2(42.0, 42.0));
                let br = ui.interact(b, ui.id().with("exit-full"), Sense::click());
                ui.painter().rect_filled(b, crate::theme::r(8), Color32::from_black_alpha(if br.hovered() { 220 } else { 160 }));
                icons::fullscreen(ui.painter(), b.shrink(11.0), theme::TEXT(), true);
                leave |= br.on_hover_text("Exit full screen").clicked();
                ctx.request_repaint_after(std::time::Duration::from_millis(500));
            }
            if screen {
                let at = crate::zoom::Place {
                    area: rect,
                    whole,
                    picture: id,
                    right: rect.right() - if pens { 116.0 } else { 66.0 },
                    size: 42.0,
                    below: 16.0,
                    down: 62.0,
                    over: moving && over,
                    pen,
                };
                self.ui.zooms.entry(key).or_default().controls(ui, egui::Id::new(("zoom-full", key.session)), at);
            }
            leave |= resp.double_clicked() && !pen;
        });
        if leave {
            self.ui.fullscreen = None;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            self.ui.fullscreen_on = false;
        }
        true
    }
}

/// The tile of what `p`'s sharing: their screen. (Of the state alone, so a share that's out in a window of its own has it too: popped.rs.)
pub(crate) fn screen_tile(st: &AppState, s: &ServerView, call: &pyr_engine::state::CallView, p: &pyr_proto::control::VoiceParticipant) -> Tile {
    let me = p.session == call.session;
    let name = s.member_name(&p.user_id);
    let key = VideoKey { session: p.session, track: track::SCREEN };
    Tile {
        key,
        user_id: p.user_id.clone(),
        trust: crate::trust::shown(st, &p.user_id, &name).map(|(t, _)| t).unwrap_or(Trust::Unknown),
        name,
        speaking: false,
        muted: false,
        quiet: false,
        deaf: false,
        is_me: me,
        screen: true,
        watching: me || call.watching.contains(&key),
        has_camera: false,
        volume: st.user_volumes.get(&p.user_id).copied().unwrap_or(1.0),
        has_sound: p.tracks.iter().any(|t| t.id == track::SCREEN_AUDIO),
        streaming: false,
        stream_volume: st.stream_volumes.get(&p.user_id).copied().unwrap_or(1.0),
        face: None,
        tint: None,
        viewers: p
            .tracks
            .iter()
            .find(|t| t.id == track::SCREEN)
            .map(|t| t.viewers.iter().filter_map(|v| s.voice.get(v)).map(|v| s.member_name(&v.user_id)).collect())
            .unwrap_or_default(),
        sb_muted: false,
        moderate: None,
        server: s.key.clone(),
        can_dm: !me && s.has(pyr_proto::control::DMS_FEATURE) && s.status.is_connected() && !s.is_bot(&p.user_id),
        pop: None,
        draw: crate::draw::may_draw(s, p.session, call.session),
        draw_feature: s.has(pyr_proto::control::SCREEN_DRAW_FEATURE),
        afk: false,
    }
}

/// A call tile's background: `top` fading to `bottom`, rounded like the others (truly rounded:
/// what's behind the tile, a skin's picture too, shows round its corners).
pub(crate) fn paint_tint(p: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let radius = crate::theme::rf(12.0).min(rect.width() / 2.0).min(rect.height() / 2.0).max(0.0);
    let outline = rounded_outline(rect, radius);
    let mut mesh = egui::Mesh::default();
    let at = |y: f32| theme::mix(top, bottom, ((y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0));
    mesh.colored_vertex(rect.center(), at(rect.center().y));
    for q in &outline {
        mesh.colored_vertex(*q, at(q.y));
    }
    let n = outline.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    p.add(egui::Shape::mesh(mesh));
    old_corner_mask(p, rect);
}

/// (Development builds' A/B: PYR_DEV_TILE_MASK set paints the old square corners' mask over a
/// tile, as before tiles were drawn round.)
fn old_corner_mask(p: &egui::Painter, rect: Rect) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *ON.get_or_init(|| std::env::var_os("PYR_DEV_TILE_MASK").is_some()) {
        p.rect_stroke(rect.expand(6.0), crate::theme::r(18), Stroke::new(6.0f32, theme::STAGE()), StrokeKind::Inside);
    }
}

/// The outline of `rect` with corners of `radius`, clockwise from the top left.
fn rounded_outline(rect: Rect, radius: f32) -> Vec<egui::Pos2> {
    let steps = 10;
    let corners = [
        (pos2(rect.left() + radius, rect.top() + radius), std::f32::consts::PI),
        (pos2(rect.right() - radius, rect.top() + radius), 1.5 * std::f32::consts::PI),
        (pos2(rect.right() - radius, rect.bottom() - radius), 0.0),
        (pos2(rect.left() + radius, rect.bottom() - radius), 0.5 * std::f32::consts::PI),
    ];
    let mut out = Vec::with_capacity(4 * (steps + 1));
    for (c, start) in corners {
        for k in 0..=steps {
            let a = start + k as f32 / steps as f32 * std::f32::consts::FRAC_PI_2;
            out.push(c + vec2(a.cos(), a.sin()) * radius);
        }
    }
    out
}
