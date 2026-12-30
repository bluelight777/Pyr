//! Two clicks on someone's name open the screen they're sharing (0.18.1), wherever the name is: in a voice channel, on a call's tile, in the
//! compact window, in the member list, in the chat. Blue: "make it so when I double click on someone's name it opens up their screen share
//! automatically, just like Discord does it". From another voice channel, or none, theirs is joined first, as their card's Join and Watch
//! does it.
//!
//! One click does what it always did. While they're sharing it does it a moment later, for it may be the first of two: their card would
//! flash up and go again, and in the compact window it can come up over the very name that's being clicked.

use crate::app::{Act, PyrApp};
use eframe::egui::{Id, PointerButton, Response};
use pyr_engine::state::{AppState, CallView, ServerView, VideoKey};
use pyr_proto::control::{ChannelId, SessionId};
use pyr_proto::media::track;
use std::time::{Duration, Instant};

/// How long one click waits for a second (seconds).
const WAIT: f64 = 0.35;
/// How soon after the first a second one makes two: longer than that, for whoever clicks slowly (it's half a second in Windows too). What
/// one click opens has been there for a moment then, and goes again.
const TWO: f64 = 0.5;

/// The last click on the name of someone who was sharing: on which name, when (egui's seconds), and what became of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Click {
    on: Id,
    at: f64,
    then: Then,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Then {
    /// It waits for a second one.
    Waits,
    /// It was one.
    One,
    /// It was the second.
    Two,
}

impl Click {
    /// Whether it's this name's, and still waits for a second one.
    pub(crate) fn waits(&self, on: Id) -> bool {
        self.on == on && self.then == Then::Waits
    }
}

/// What the clicks on a name come to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Comes {
    Nothing,
    One,
    Two,
}

/// The clicks on a name in this frame. `twice`: egui has counted two already (both came in one slow frame). `live`: they're sharing their
/// screen. `open`: what one click opens is open, and the next one closes it.
fn comes(last: &mut Option<Click>, on: Id, now: f64, clicked: bool, twice: bool, live: bool, open: bool) -> Comes {
    let mine = last.filter(|c| c.on == on);
    if !clicked {
        return match mine {
            Some(c) if c.then == Then::Waits && now - c.at >= WAIT => {
                *last = Some(Click { then: Then::One, ..c });
                // (A name that was scrolled away meanwhile, and is back: not out of the blue.)
                if now - c.at < 3.0 { Comes::One } else { Comes::Nothing }
            }
            _ => Comes::Nothing,
        };
    }
    if !live {
        *last = last.filter(|c| c.on != on);
        return Comes::One;
    }
    let (then, comes) = match mine.filter(|c| now - c.at < TWO).map(|c| c.then) {
        // (A third right after it: nothing more.)
        Some(Then::Two) => (Then::Two, Comes::Nothing),
        Some(_) => (Then::Two, Comes::Two),
        None if twice => (Then::Two, Comes::Two),
        // (To close it there's nothing to wait for.)
        None if open => (Then::One, Comes::One),
        None => (Then::Waits, Comes::Nothing),
    };
    *last = Some(Click { on, at: now, then });
    comes
}

/// The same, of a name on the page. A click that waits for a second is let go of when something else is pressed, or their menu's asked for.
pub(crate) fn clicks(last: &mut Option<Click>, resp: &Response, live: bool, open: bool) -> Comes {
    let (now, pressed, menu) = resp.ctx.input(|i| (i.time, i.pointer.any_pressed(), i.pointer.button_pressed(PointerButton::Secondary)));
    if last.is_some_and(|c| c.waits(resp.id)) && pressed && (menu || !resp.contains_pointer()) {
        *last = None;
    }
    let comes = comes(last, resp.id, now, resp.clicked(), resp.double_clicked() || resp.triple_clicked(), live, open);
    if let Some(c) = last.filter(|c| c.waits(resp.id)) {
        resp.ctx.request_repaint_after(Duration::from_secs_f64((WAIT - (now - c.at)).max(0.0)));
    }
    comes
}

/// Where someone's sharing their screen, if I can get to it: in which voice channel, and in which of its calls.
pub(crate) fn sharing_in(st: &AppState, s: &ServerView, uid: &str) -> Option<(ChannelId, SessionId)> {
    // (Mine: where it is, not from another PC of mine.)
    let mine = |session| uid != st.my_uid || st.call.as_ref().is_some_and(|c| c.server_key == s.key && c.session == session);
    let p = s.voice.values().find(|p| p.user_id == uid && p.tracks.iter().any(|t| t.id == track::SCREEN) && mine(p.session))?;
    s.status.is_connected().then_some((p.channel_id, p.session))
}

/// What there's to do for that share to be on the call's page.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Takes {
    /// Their voice channel's joined first.
    Joining,
    Watching,
    /// It's there: it's mine, or I'm watching it.
    Nothing,
}

fn takes(call: Option<&CallView>, key: &str, channel: ChannelId, session: SessionId) -> Takes {
    match call.filter(|c| c.server_key == key && c.channel_id == channel) {
        None => Takes::Joining,
        Some(c) if c.session == session || c.watching.contains(&VideoKey { session, track: track::SCREEN }) => Takes::Nothing,
        Some(_) => Takes::Watching,
    }
}

impl PyrApp {
    /// The clicks on someone's name (`resp`), wherever that is. `true`: it's one, and for the page it's on to answer (their card, as a rule;
    /// `open`: that's open). Two open the screen they're sharing, which is done here.
    pub(crate) fn one_click(&mut self, resp: &Response, st: &AppState, s: &ServerView, uid: &str, open: bool, acts: &mut Vec<Act>) -> bool {
        let live = sharing_in(st, s, uid);
        match (clicks(&mut self.ui.name_click, resp, live.is_some(), open), live) {
            (Comes::One, _) => return true,
            (Comes::Two, Some((channel, session))) => self.open_share(st, s, channel, session, acts),
            _ => {}
        }
        false
    }

    /// The screen that's shared in that call of a voice channel's, opened: the biggest thing on the call's page.
    pub(crate) fn open_share(&mut self, st: &AppState, s: &ServerView, channel: ChannelId, session: SessionId, acts: &mut Vec<Act>) {
        self.ui.profile_card = None;
        let key = VideoKey { session, track: track::SCREEN };
        match takes(st.call.as_ref(), &s.key, channel, session) {
            Takes::Joining => {
                acts.push(Act::Join { key: s.key.clone(), channel });
                self.ui.watch_after_join = Some((s.key.clone(), channel, session, Instant::now()));
                return;
            }
            Takes::Watching => acts.push(Act::Watch { session, track: track::SCREEN, on: true }),
            Takes::Nothing => {}
        }
        // (At once: by the act alone it's in the big spot a picture later, after one of everybody side by side.)
        self.ui.focus = Some(key);
        // (Out in a window of its own: that one comes to the front, and Pyr's stays as it is.)
        if !self.popped.shows_where(key) {
            self.show_call(st, &s.key, channel);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{self, Event, Rect, Sense, pos2, vec2};
    use pyr_engine::state::ConnStatus;

    /// A name on a page, clicked as egui has it, sixty frames a second. Every frame that comes to something is told, and when.
    struct Page {
        ctx: egui::Context,
        frames: u32,
        last: Option<Click>,
        live: bool,
        open: bool,
        came: Vec<(f64, Comes)>,
    }

    const NAME: Rect = Rect { min: pos2(20.0, 20.0), max: pos2(180.0, 50.0) };

    impl Page {
        fn new(live: bool, open: bool) -> Page {
            let mut p = Page { ctx: egui::Context::default(), frames: 0, last: None, live, open, came: Vec::new() };
            p.till(0.2, NAME.center());
            p
        }

        fn frame(&mut self, events: Vec<Event>) {
            self.frames += 1;
            let time = f64::from(self.frames) / 60.0;
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0))), time: Some(time), events, ..Default::default() };
            let _ = self.ctx.clone().run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let resp = ui.interact(NAME, Id::new("name"), Sense::click());
                    let c = clicks(&mut self.last, &resp, self.live, self.open);
                    if c != Comes::Nothing {
                        self.came.push((time, c));
                        self.open = c == Comes::One && !self.open;
                    }
                });
            });
        }

        /// The pointer's at `at` till then.
        fn till(&mut self, time: f64, at: egui::Pos2) {
            while f64::from(self.frames + 1) / 60.0 <= time + 1e-9 {
                self.frame(vec![Event::PointerMoved(at)]);
            }
        }

        /// A click at that time, held for two frames: it's done one and a half hundredths of a second after.
        fn click(&mut self, time: f64, at: egui::Pos2, button: PointerButton) {
            self.till(time, at);
            for pressed in [true, false] {
                self.frame(vec![Event::PointerButton { pos: at, button, pressed, modifiers: Default::default() }]);
            }
        }

        fn came(&self) -> Vec<Comes> {
            self.came.iter().map(|c| c.1).collect()
        }
    }

    /// (Blue: "make it so when I double click on someone's name it opens up their screen share automatically, just like Discord does it")
    #[test]
    fn two_clicks_on_a_name_open_their_share() {
        let (name, left) = (NAME.center(), PointerButton::Primary);
        // Quick, usual, and slow ones; and the last two of three.
        for second in [0.06, 0.15, 0.25, 0.33] {
            let mut p = Page::new(true, false);
            p.click(1.0, name, left);
            p.click(1.0 + second, name, left);
            p.till(4.0, name);
            assert_eq!(p.came(), [Comes::Two], "the second {second} s after: {:?}", p.came);
            assert!(p.came[0].0 < 1.0 + second + 0.06, "at once: {:?}", p.came);
        }
        // (So slow that their card was up: it's their share all the same.)
        let mut p = Page::new(true, false);
        p.click(1.0, name, left);
        p.click(1.44, name, left);
        p.till(4.0, name);
        assert_eq!(p.came(), [Comes::One, Comes::Two]);
        // A third right after them is nothing more.
        let mut p = Page::new(true, false);
        [1.0, 1.12, 1.24].into_iter().for_each(|t| p.click(t, name, left));
        p.till(4.0, name);
        assert_eq!(p.came(), [Comes::Two]);
        // Their card was open: the first closes it, and both open their share.
        let mut p = Page::new(true, true);
        p.click(1.0, name, left);
        p.click(1.15, name, left);
        p.till(4.0, name);
        assert_eq!(p.came(), [Comes::One, Comes::Two]);
    }

    /// One click is one, and once: a moment later while they're sharing, at once when they aren't, or when it closes their card.
    #[test]
    fn one_click_on_a_name_is_what_it_was() {
        let (name, left) = (NAME.center(), PointerButton::Primary);
        let mut p = Page::new(true, false);
        p.click(1.0, name, left);
        p.till(4.0, name);
        assert_eq!(p.came(), [Comes::One]);
        assert!((1.0 + WAIT..1.0 + WAIT + 0.08).contains(&p.came[0].0), "{:?}", p.came);
        for (live, open) in [(false, false), (false, true), (true, true)] {
            let mut p = Page::new(live, open);
            p.click(1.0, name, left);
            p.till(4.0, name);
            assert_eq!(p.came(), [Comes::One], "{live} {open}");
            assert!(p.came[0].0 < 1.06, "{live} {open}: {:?}", p.came);
        }
        // Not sharing, two are one and one: their card opens, and closes.
        let mut p = Page::new(false, false);
        p.click(1.0, name, left);
        p.click(1.15, name, left);
        p.till(4.0, name);
        assert_eq!(p.came(), [Comes::One, Comes::One]);
        // Two that are far apart are too.
        let mut p = Page::new(true, false);
        p.click(1.0, name, left);
        p.click(1.7, name, left);
        p.till(4.0, name);
        assert_eq!(p.came(), [Comes::One, Comes::One]);
    }

    /// Something else pressed meanwhile, or their menu: their card doesn't come up over it.
    #[test]
    fn a_click_that_waits_is_let_go_of() {
        let (name, away) = (NAME.center(), pos2(300.0, 200.0));
        for (at, button) in [(away, PointerButton::Primary), (name, PointerButton::Secondary)] {
            let mut p = Page::new(true, false);
            p.click(1.0, name, PointerButton::Primary);
            p.click(1.15, at, button);
            p.till(4.0, at);
            assert_eq!(p.came(), [], "{button:?}");
        }
        // Their name was scrolled away as it waited, and comes back much later.
        let mut last = None;
        let on = Id::new("theirs");
        assert_eq!(comes(&mut last, on, 1.0, true, false, true, false), Comes::Nothing);
        assert_eq!(comes(&mut last, on, 9.0, false, false, true, false), Comes::Nothing);
        assert_eq!(comes(&mut last, on, 9.5, false, false, true, false), Comes::Nothing);
        // Two names clicked one after the other: neither's two.
        let mut last = None;
        assert_eq!(comes(&mut last, on, 1.0, true, false, true, false), Comes::Nothing);
        assert_eq!(comes(&mut last, Id::new("another's"), 1.1, true, false, true, false), Comes::Nothing);
        // (Both clicks in one frame that took too long.)
        let mut last = None;
        assert_eq!(comes(&mut last, on, 1.0, true, true, true, false), Comes::Two);
    }

    fn call(channel: ChannelId, session: SessionId, watching: &[SessionId]) -> CallView {
        CallView {
            server_key: "k".into(),
            channel_id: channel,
            session,
            muted: false,
            deafened: false,
            camera_on: false,
            screen_on: false,
            stream_audio_on: false,
            stream_muted: false,
            transmitting: false,
            speaking: Default::default(),
            watching: watching.iter().map(|s| VideoKey { session: *s, track: track::SCREEN }).collect(),
            call_code: String::new(),
            e2ee_ready: true,
            stats: Default::default(),
            audio_error: None,
            video_error: None,
            joined_at: Instant::now(),
            sounds: Vec::new(),
        }
    }

    #[test]
    fn whose_share_it_is_and_what_it_takes() {
        let mut s = ServerView::new("k".into(), "Campfire".into(), String::new());
        s.status = ConnStatus::Connected;
        for (session, who, channel, tracks) in [(1, "me", 7, vec![track::SCREEN]), (2, "mara", 8, vec![track::CAMERA, track::SCREEN]), (3, "theo", 7, vec![track::CAMERA]), (4, "juno", 7, vec![])] {
            let tracks: Vec<serde_json::Value> = tracks.into_iter().map(|id| serde_json::json!({ "id": id, "kind": if id == track::SCREEN { "screen" } else { "camera" } })).collect();
            let p = serde_json::json!({ "session": session, "user_id": who, "channel_id": channel, "self_mute": false, "self_deaf": false, "tracks": tracks, "e2ee_pub": "", "e2ee_sig": "" });
            s.voice.insert(session, serde_json::from_value(p).unwrap());
        }
        let mut st = AppState { my_uid: "me".into(), call: Some(call(7, 1, &[])), ..Default::default() };
        let shares = |st: &AppState, s: &ServerView| ["me", "mara", "theo", "juno", "nobody"].map(|who| sharing_in(st, s, who));
        assert_eq!(shares(&st, &s), [Some((7, 1)), Some((8, 2)), None, None, None]);
        // Mine from another PC: there's nothing to open here.
        st.call = None;
        assert_eq!(shares(&st, &s), [None, Some((8, 2)), None, None, None]);
        // Not connected: it can't be got to.
        s.status = ConnStatus::Connecting;
        assert_eq!(shares(&st, &s), [None; 5]);

        // Another channel, no call at all, and one of another server: theirs is joined first.
        for c in [Some(call(7, 1, &[])), None, Some(CallView { server_key: "other".into(), ..call(8, 1, &[]) })] {
            assert_eq!(takes(c.as_ref(), "k", 8, 2), Takes::Joining);
        }
        assert_eq!(takes(Some(&call(8, 1, &[])), "k", 8, 2), Takes::Watching);
        assert_eq!(takes(Some(&call(8, 1, &[2])), "k", 8, 2), Takes::Nothing);
        assert_eq!(takes(Some(&call(8, 1, &[])), "k", 8, 1), Takes::Nothing, "it's mine");
    }

    /// Every name (and picture) whose click opens someone's card takes two for their share.
    #[test]
    fn every_name_is_asked() {
        // (A tile's click opens the card a good way below where it's asked: it may put the tile up big instead.)
        let files = [("app.rs", include_str!("app.rs"), 4), ("chat.rs", include_str!("chat.rs"), 4), ("compact.rs", include_str!("compact.rs"), 4), ("stage.rs", include_str!("stage.rs"), 48)];
        let mut asked = 0;
        for (file, text, back) in files {
            let lines: Vec<&str> = text.lines().collect();
            for (i, l) in lines.iter().enumerate().filter(|(_, l)| l.contains("profile_card = ") && !l.contains("profile_card = None;") && !l.trim_start().starts_with("//")) {
                let before = lines[i.saturating_sub(back)..=i].join("\n");
                // (The menu's Profile is one click by its nature.)
                assert!(before.contains("one_click(") || before.contains("\"Profile\""), "{file}:{}: a click that opens a card and isn't asked for a second: {l}", i + 1);
                asked += usize::from(before.contains("one_click("));
            }
        }
        assert_eq!(asked, 4, "a voice channel's names, the compact window's, a call's tiles, and names and pictures anywhere else");
    }
}
