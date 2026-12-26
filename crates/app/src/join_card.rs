//! The card that asks whether to join a server (0.17.1). The one before it said that the server would see your IP address, and to join only servers from people you trust.
//! Blue, Dec 26, with a picture of it: "this is a scary message, Discord doesn't tell people this when they connect to a server"; "rework it". So it's a welcome: the
//! server's picture by a campfire, its name, who's there now, and one button. What's true of it all the same (whose server it is, where, and that it sees where you come from,
//! as any website does) is there for whoever points at the little i in its corner.

use std::time::Duration;

use eframe::egui::{self, Align, Align2, Color32, CornerRadius, CursorIcon, Mesh, Rect, RichText, Sense, Stroke, Vec2, pos2, vec2};
use pyr_engine::state::AppState;
use pyr_proto::directory;
use pyr_proto::invite::InviteLink;

use crate::app::{Act, Dialog, PyrApp};
use crate::invites::{self, Lookup};
use crate::{icons, theme};

/// How tall the night with the fire in it is, across the card's top; the card's own margin (`dialogs::modal_frame`); and how big the server's picture is.
const NIGHT: f32 = 148.0;
const MARGIN: f32 = 22.0;
const PICTURE: f32 = 92.0;
const GOLD: Color32 = Color32::from_rgb(0xff, 0xd2, 0x7a);

/// What's known of the server.
#[derive(Clone, Debug, Default, PartialEq)]
struct Server {
    /// What joins it.
    link: String,
    name: Option<String>,
    online: Option<u32>,
    members: Option<u32>,
    inviter: Option<String>,
    /// The invite pyr.gg has its picture by, if it has one.
    picture: Option<String>,
}

impl Server {
    /// By a full link, which says where it is, and mostly what it's called.
    fn of(link: &str) -> Server {
        let host = InviteLink::parse(link).ok().map(|l| l.host);
        Server { link: link.to_string(), name: invites::name_in(link).or_else(|| host.filter(|h| is_a_name(h))), ..Default::default() }
    }

    /// Over its name.
    fn asks(&self, mine: bool) -> String {
        match &self.inviter {
            _ if mine => "You're in this one already".into(),
            Some(who) => format!("{who} invited you to"),
            None => "You're invited to".into(),
        }
    }

    /// (With no name and no picture it's a campfire like any other.)
    fn called(&self) -> &str {
        self.name.as_deref().unwrap_or("a Pyr server")
    }

    fn button(&self, mine: bool) -> String {
        let does = if mine { "Open" } else { "Join" };
        match self.name.as_deref().filter(|n| n.chars().count() <= 24) {
            Some(n) => format!("{does} {n}"),
            None if mine => "Open it".into(),
            None => "Join".into(),
        }
    }
}

/// Whether where a server is says anything to anybody: "play.example.com" does, and "203.0.113.5" doesn't.
fn is_a_name(host: &str) -> bool {
    host.parse::<std::net::IpAddr>().is_err() && host.contains('.') && host.chars().any(char::is_alphabetic)
}

/// What there is to know of a server before one's on it, for whoever asks.
fn about(at: &str) -> String {
    format!("This server is at {at}. It belongs to whoever runs it, not to us. Like any website you visit, it can see your internet address. It gets no email and no password: Pyr doesn't have any of yours.")
}

impl PyrApp {
    /// It's drawn in the box that's open. Whether that's to close.
    pub(crate) fn invited(&mut self, ui: &mut egui::Ui, st: &AppState, link: &str, acts: &mut Vec<Act>) -> bool {
        crate::compact::dialog_width(ui, 400.0);
        // (A short link is looked up at pyr.gg first: its full link is what joins.)
        let code = directory::short_code(link);
        let server = match &code {
            None => Some(Server::of(link)),
            Some(code) => match self.invite_lookups.get(code, ui.ctx()) {
                Lookup::Found(l) => Some(Server { link: l.link, name: Some(l.name), online: l.online, members: l.members, inviter: l.inviter, picture: l.icon.then(|| code.clone()) }),
                Lookup::Pending => None,
                Lookup::Missing => return self.no_such_invite(ui, code),
                Lookup::Failed(why) => return self.invite_unread(ui, code, &why),
            },
        };
        let at = match server.as_ref().map(|s| InviteLink::parse(&s.link)) {
            Some(Err(e)) => {
                crate::dialogs::title(ui, "That link doesn't work");
                ui.label(RichText::new(e.to_string()).color(theme::MUTED()));
                ui.add_space(14.0);
                return ui.button("OK").clicked();
            }
            Some(Ok(l)) => Some(l),
            None => None,
        };
        let mine = at.as_ref().and_then(|l| st.servers.iter().find(|s| pyr_proto::b64::decode_array::<32>(&s.key).is_some_and(|fp| l.matches(&fp))));
        let (mut close, w, now) = (false, ui.available_width(), ui.input(|i| i.time));
        // (The night goes to the card's own edges, and what's in a box is cut off at its margin.)
        let inside = ui.clip_rect();
        ui.set_clip_rect(Rect::from_min_max(inside.min - vec2(MARGIN, MARGIN), inside.max + vec2(MARGIN, 0.0)));
        let night = Rect::from_min_size(ui.cursor().min - vec2(MARGIN, MARGIN), vec2(w + 2.0 * MARGIN, NIGHT));
        let lit = firelight(ui.painter(), night, now as f32);
        ui.ctx().request_repaint_after(Duration::from_millis(33));
        // Its picture, by the fire.
        let r = Rect::from_center_size(pos2(night.center().x, night.top() + 90.0), Vec2::splat(PICTURE));
        let face = mine.and_then(|s| self.server_icon(ui.ctx(), s)).or_else(|| {
            let code = server.as_ref()?.picture.as_ref()?;
            let file = self.invite_lookups.icon(code, || self.engine.keeper(), ui.ctx())?;
            let side = crate::images::side_for(PICTURE, ui.ctx().pixels_per_point());
            Some(self.images.get_still(ui.ctx(), &format!("invite:{code}"), Some(file), side).frame(0.0)?.0)
        });
        let p = ui.painter().clone();
        p.add(egui::Shadow { offset: [0, 6], blur: 22, spread: 0, color: Color32::from_black_alpha(120) }.as_shape(r, theme::r(26)));
        p.rect_filled(r.expand(4.0), theme::r(30), theme::SIDE());
        p.rect_filled(r, theme::r(26), theme::mix(theme::ELEV(), theme::EMBER(), 0.08));
        match (&server, face) {
            (None, _) => crate::films::spinner(ui, r.center(), 15.0),
            (_, Some(t)) => _ = p.add(egui::epaint::RectShape::filled(r, theme::r(26), Color32::WHITE).with_texture(t, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)))),
            (Some(Server { name: Some(n), .. }), None) => {
                let first = invites::initials(n);
                let size = [36.0, 36.0, 30.0, 24.0][(first.chars().count() - 1).min(3)];
                p.text(r.center(), Align2::CENTER_CENTER, first, theme::bold_font(size), theme::TEXT());
            }
            _ => icons::flame(&p, r.shrink(18.0)),
        }
        p.rect_stroke(r, theme::r(26), Stroke::new(1.5f32, theme::EMBER().gamma_multiply(0.5 * lit)), egui::StrokeKind::Inside);
        // Whose it is, and where, for whoever wants to know.
        if let Some(l) = &at {
            let i = Rect::from_center_size(night.right_top() + vec2(-21.0, 21.0), Vec2::splat(17.0));
            let resp = ui.interact(i.expand(5.0), ui.id().with("about this server"), Sense::hover());
            icons::info(&p, i, if resp.hovered() { theme::TEXT() } else { theme::DIM() });
            resp.on_hover_ui(|ui| {
                ui.set_max_width(300.0);
                ui.label(RichText::new(about(&l.authority())).font(theme::font(13.5)).color(theme::BODY()));
            });
        }
        ui.allocate_exact_size(vec2(w, NIGHT - MARGIN + 4.0), Sense::hover());

        let say = server.clone().unwrap_or_default();
        ui.vertical_centered(|ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            let over = if server.is_some() { say.asks(mine.is_some()) } else { "One moment".into() };
            ui.label(RichText::new(over).font(theme::font(14.5)).color(theme::MUTED()));
            let name = if server.is_some() { say.called() } else { "Opening the invite…" };
            let mut job = egui::text::LayoutJob::simple(name.to_string(), theme::bold_font(26.0), theme::TEXT(), w);
            (job.wrap.max_rows, job.halign) = (2, Align::Center);
            ui.add(egui::Label::new(job));
            who_is_there(ui, w, say.online, say.members);
            ui.add_space(15.0);
            // (Enter joins too, once the card's been there for a moment: the one that opened it may be down yet.)
            let id = ui.id().with("since");
            let since = ui.data_mut(|d| {
                let (first, last) = d.get_temp::<(f64, f64)>(id).filter(|(_, last)| now - last < 0.5).unwrap_or((now, now));
                d.insert_temp(id, (first, last.max(now)));
                first
            });
            let enter = now - since > 0.35 && ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Enter, pressed: true, repeat: false, .. })));
            let words = RichText::new(if server.is_some() { say.button(mine.is_some()) } else { "Join".into() }).font(theme::bold_font(16.0)).color(theme::on_ember());
            let b = egui::Button::new(words).fill(theme::EMBER()).corner_radius(theme::r(10)).min_size(vec2(w, 46.0));
            let resp = ui.add_enabled(server.is_some(), b).on_hover_cursor(CursorIcon::PointingHand);
            if server.is_some() && (resp.clicked() || enter) {
                acts.push(if mine.is_some() { Act::OfferJoin(say.link.clone()) } else { Act::AddServer(say.link.clone()) });
                close = true;
            }
            ui.add_space(5.0);
            close |= ui.add(egui::Button::new(RichText::new("Not now").font(theme::font(14.0)).color(theme::MUTED())).frame(false).min_size(vec2(90.0, 26.0))).on_hover_cursor(CursorIcon::PointingHand).clicked();
        });
        close
    }

    fn no_such_invite(&mut self, ui: &mut egui::Ui, code: &str) -> bool {
        crate::dialogs::title(ui, "This invite isn't valid");
        ui.label(RichText::new(format!("Nothing opens at pyr.gg/{code}. Is it spelled right? If it is, it has run out, or been taken back: ask whoever sent it for a new one.")).color(theme::MUTED()));
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            if ui.add(theme::primary_button("Change it").min_size(vec2(100.0, 34.0))).clicked() {
                self.ui.next_dialog = Some(Dialog::AddServer { link: code.to_string(), error: None });
            }
            ui.button("Cancel").clicked()
        })
        .inner
    }

    fn invite_unread(&mut self, ui: &mut egui::Ui, code: &str, why: &str) -> bool {
        crate::dialogs::title(ui, "Couldn't open the invite");
        crate::dialogs::notice(ui, why, true);
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            if ui.add(theme::primary_button("Try again").min_size(vec2(100.0, 34.0))).clicked() {
                self.invite_lookups.forget(code);
            }
            ui.button("Cancel").clicked()
        })
        .inner
    }
}

/// "● 3 online   ● 12 members", in the middle (nothing, where that isn't known).
fn who_is_there(ui: &mut egui::Ui, w: f32, online: Option<u32>, members: Option<u32>) {
    let all: Vec<(Color32, String)> = [online.map(|n| (theme::ONLINE(), format!("{n} online"))), members.map(|n| (theme::DIM(), format!("{n} {}", if n == 1 { "member" } else { "members" })))].into_iter().flatten().collect();
    if all.is_empty() {
        return;
    }
    let (r, _) = ui.allocate_exact_size(vec2(w, 22.0), Sense::hover());
    let p = ui.painter();
    let all: Vec<_> = all.into_iter().map(|(c, t)| (c, p.layout_no_wrap(t, theme::font(14.5), theme::BODY()))).collect();
    let (dot, gap) = (15.0, 20.0);
    let mut x = r.center().x - (all.iter().map(|(_, g)| dot + g.size().x).sum::<f32>() + gap * (all.len() - 1) as f32) / 2.0;
    for (c, g) in all {
        p.circle_filled(pos2(x + 4.5, r.center().y), 4.5, c);
        let wide = g.size().x;
        p.galley(pos2(x + dot, r.center().y - g.size().y / 2.0), g, theme::BODY());
        x += dot + wide + gap;
    }
}

/// A night with a campfire in it: its light comes and goes, and sparks go up from it. (`t`: in seconds.) How bright it is.
fn firelight(p: &egui::Painter, top: Rect, t: f32) -> f32 {
    let (night, card, round) = (theme::mix(theme::RAIL(), theme::EMBER(), 0.05), theme::SIDE(), theme::rf(12.0));
    let strip = (round + 1.0).ceil();
    p.rect_filled(Rect::from_min_size(top.min, vec2(top.width(), strip)), CornerRadius { nw: round as u8, ne: round as u8, sw: 0, se: 0 }, night);
    let mut m = Mesh::default();
    for (y, c) in [(top.top() + strip, night), (top.bottom(), card)] {
        m.colored_vertex(pos2(top.left(), y), c);
        m.colored_vertex(pos2(top.right(), y), c);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(1, 2, 3);
    p.add(m);
    let lit = 0.86 + 0.08 * (t * 2.3).sin() + 0.06 * (t * 5.9 + 1.0).sin();
    let at = pos2(top.center().x, top.top() + 92.0);
    // (It goes on down a little over the card, and is out before the words.)
    let p = p.with_clip_rect(Rect::from_min_max(top.min, pos2(top.right(), top.bottom() + 60.0)));
    glow(&p, at, vec2(top.width() * 0.52, 104.0), theme::EMBER().gamma_multiply(0.42 * lit));
    glow(&p, at, vec2(112.0, 84.0), theme::mix(theme::EMBER(), GOLD, 0.6).gamma_multiply(0.36 * lit));
    for i in 0..20 {
        let any = |k: f32| ((i as f32 * 12.9898 + k * 78.233).sin() * 43_758.547).fract().abs();
        let up = (t / (2.8 + 2.6 * any(1.0)) + any(2.0)).fract();
        let x = at.x + (any(3.0) - 0.5) * top.width() * 0.86 + 9.0 * (t * (0.6 + any(4.0)) + i as f32).sin();
        let y = top.bottom() - 6.0 - up * (top.height() - 10.0);
        let seen = (up * 6.0).min(1.0) * (1.0 - up).powf(1.3);
        p.circle_filled(pos2(x, y), (0.8 + 1.3 * any(5.0)) * (1.0 - 0.4 * up), theme::mix(theme::EMBER(), GOLD, any(6.0)).gamma_multiply(0.9 * seen));
    }
    lit
}

/// Light round a point, out at its edge.
fn glow(p: &egui::Painter, at: egui::Pos2, r: Vec2, c: Color32) {
    const SIDES: u32 = 56;
    // (In two rings: from the middle straight to nothing, there's a point to be seen in it.)
    let mut m = Mesh::default();
    m.colored_vertex(at, c);
    for (part, k) in [(0.5, 0.46), (1.0, 0.0)] {
        for i in 0..SIDES {
            let a = i as f32 / SIDES as f32 * std::f32::consts::TAU;
            m.colored_vertex(at + vec2(a.cos() * r.x, a.sin() * r.y) * part, c.gamma_multiply(k));
        }
    }
    for i in 0..SIDES {
        let n = (i + 1) % SIDES;
        m.add_triangle(0, 1 + i, 1 + n);
        m.add_triangle(1 + i, 1 + SIDES + i, 1 + SIDES + n);
        m.add_triangle(1 + i, 1 + SIDES + n, 1 + n);
    }
    p.add(m);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(host: &str) -> String {
        InviteLink::new(host.into(), 7766, Some("qrslmnov".into()), [7; 32]).to_url()
    }

    /// By its name where there's one, by where it is where that says something, and never by a number.
    #[test]
    fn a_servers_called_by_something_that_says_something() {
        assert_eq!(Server::of(&link("play.example.com")).called(), "play.example.com");
        for host in ["203.0.113.5", "127.0.0.1", "localhost"] {
            assert_eq!(Server::of(&link(host)).called(), "a Pyr server", "{host}");
        }
        let s = Server { name: Some("Campfire".into()), inviter: Some("Mara".into()), ..Default::default() };
        assert_eq!((s.asks(false).as_str(), s.button(false).as_str(), s.button(true).as_str()), ("Mara invited you to", "Join Campfire", "Open Campfire"));
        assert_eq!(Server { name: Some("The Long Night By The Fire Society".into()), ..Default::default() }.button(false), "Join");
        assert_eq!((Server::default().button(false).as_str(), Server::default().button(true).as_str()), ("Join", "Open it"));
    }

    /// Nothing on it that frightens somebody who's just been asked along by a friend ("this is a scary message", Blue, Dec 26), and what's true of it is there to be asked for.
    #[test]
    fn it_welcomes_and_warns_of_nothing() {
        let src = include_str!("join_card.rs").split("#[cfg(test)]").next().unwrap();
        let card = &src[src.find("fn asks(").unwrap()..src.find("/// What there is to know").unwrap()];
        for word in ["IP", "trust", "only", "Only", "identity", "impersonat"] {
            assert!(!card.contains(word), "{word}");
        }
        assert!(about("camp.example.com:7766").contains("camp.example.com:7766") && about("x").contains("can see your internet address"));
        assert!(!include_str!("dialogs.rs").contains(concat!("Only join", " servers")));
    }
}
