//! Escape, and out of the screen share I'm watching (0.17.3, Blue: "when I am in someone's screenshare I want to be able to hit escape to
//! get out of the screen share").
//!
//! It does one thing a press. What's open over the page takes it first (a menu, a card, a picker, a dialog, the pen), then a share that fills
//! the screen is in the window again, and in the window it's not watched any more: I'm in the call as before. A share only goes while it's
//! there to be seen, and not while something's being typed: there the first press is the box's own.
//!
//! So whatever closes on Escape takes the key ([`pressed`]), and doesn't just look whether it was pressed: if it did, the share behind it
//! would go with it. (A test reads the source for that.)

use eframe::egui::{self, Event, Id, Key, Modifiers, Rect};
use pyr_engine::state::VideoKey;

/// Whether Escape was just pressed and nobody's taken it: it's taken now. (Held down, it isn't pressed again and again: it'd go right on
/// from the full screen to not watching at all.)
pub(crate) fn pressed(ctx: &egui::Context) -> bool {
    ctx.input_mut(|i| {
        let now = i.events.iter().any(|e| matches!(e, Event::Key { key: Key::Escape, pressed: true, repeat: false, .. }));
        now && i.consume_key(Modifiers::NONE, Key::Escape)
    })
}

/// What Escape would get out of on the page, and what was going on as it was last drawn: by the time the page hears of the key, a menu it's
/// for has closed and a box it's for isn't being typed in any more.
#[derive(Default)]
pub(crate) struct Out {
    seen: Vec<(VideoKey, f32)>,
    empty: Option<Id>,
    typing: bool,
    menu: bool,
}

impl Out {
    /// A share I'm watching is there, as big as `r`.
    pub fn shows(&mut self, key: VideoKey, r: Rect) {
        self.seen.push((key, r.area()));
    }

    /// The message box has nothing in it: nobody's in the middle of anything there, and Escape's as good as anywhere.
    pub fn nothing_in(&mut self, message_box: Id) {
        self.empty = Some(message_box);
    }

    /// Everything's been drawn, and has had its chance at the key: the share that Escape gets out of now, if it was pressed. With several,
    /// it's the one that has the big spot (`focus`), or else the biggest. That spot isn't its any more then: the call's page is everybody's
    /// again, and not one big empty place with a button to watch it.
    pub fn of(&mut self, ctx: &egui::Context, focus: &mut Option<VideoKey>) -> Option<VideoKey> {
        let seen = std::mem::take(&mut self.seen);
        let empty = self.empty.take();
        let typing = ctx.memory(|m| m.focused()).is_some_and(|id| empty != Some(id) && egui::text_edit::TextEditState::load(ctx, id).is_some());
        let typing = std::mem::replace(&mut self.typing, typing);
        let menu = std::mem::replace(&mut self.menu, egui::Popup::is_any_open(ctx));
        let one = seen.iter().find(|(k, _)| Some(*k) == *focus).or(seen.iter().max_by(|a, b| a.1.total_cmp(&b.1)))?.0;
        if typing || menu || !pressed(ctx) {
            return None;
        }
        *focus = focus.filter(|k| *k != one);
        Some(one)
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{pos2, vec2};
    use pyr_proto::media::track;

    use super::*;

    fn key(session: u32) -> VideoKey {
        VideoKey { session, track: track::SCREEN }
    }

    fn escape(pressed: bool) -> Event {
        Event::Key { key: Key::Escape, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }
    }

    fn sized(w: f32, h: f32) -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h))
    }

    /// The page as Pyr has it, as far as Escape goes: a box to type in, a menu, a card, and shares.
    #[derive(Default)]
    struct Page {
        ctx: egui::Context,
        out: Out,
        text: String,
        shares: Vec<(VideoKey, Rect)>,
        focus: Option<VideoKey>,
        card: bool,
        full: bool,
        box_id: Option<Id>,
        /// Another box than the one for messages.
        other: bool,
    }

    impl Page {
        fn with(shares: &[(VideoKey, Rect)]) -> Page {
            Page { shares: shares.to_vec(), ..Default::default() }
        }

        /// A frame, and what it got out of.
        fn frame(&mut self, events: Vec<Event>) -> Option<VideoKey> {
            let input = egui::RawInput { screen_rect: Some(sized(900.0, 600.0)), events, ..Default::default() };
            let mut left = None;
            let ctx = self.ctx.clone();
            let _ = ctx.run(input, |ctx| {
                if self.full {
                    if !pressed(ctx) {
                        return;
                    }
                    self.full = false;
                }
                egui::CentralPanel::default().show(ctx, |ui| {
                    let id = Id::new("message-box");
                    ui.add(egui::TextEdit::singleline(&mut self.text).id(id));
                    self.box_id = Some(id);
                    if self.text.is_empty() && !self.other {
                        self.out.nothing_in(id);
                    }
                    ui.menu_button("A menu", |ui| ui.label("What's in it"));
                });
                for (k, r) in &self.shares {
                    self.out.shows(*k, *r);
                }
                if self.card && pressed(ctx) {
                    self.card = false;
                }
                left = left.or(self.out.of(ctx, &mut self.focus));
            });
            left
        }

        fn press(&mut self) -> Option<VideoKey> {
            let now = self.frame(vec![escape(true)]);
            let after = self.frame(vec![escape(false)]);
            assert_eq!(after, None, "a press does one thing");
            now
        }
    }

    #[test]
    fn it_gets_out_of_the_share() {
        let mut p = Page::with(&[(key(7), sized(600.0, 340.0))]);
        assert_eq!(p.frame(vec![]), None);
        assert_eq!(p.press(), Some(key(7)));
        // Nothing being watched: nothing happens.
        p.shares.clear();
        assert_eq!(p.press(), None);
    }

    /// Several: the big one first, then the next.
    #[test]
    fn the_big_one_goes_first() {
        let mut p = Page::with(&[(key(3), sized(200.0, 110.0)), (key(4), sized(600.0, 340.0)), (key(5), sized(200.0, 110.0))]);
        assert_eq!(p.press(), Some(key(4)));
        p.focus = Some(key(5));
        assert_eq!(p.press(), Some(key(5)));
        assert_eq!(p.focus, None, "it's kept the big spot, and there's nothing in it");
        p.shares.retain(|s| s.0 == key(3));
        assert_eq!(p.press(), Some(key(3)), "the one that has the big spot isn't being watched any more");
    }

    /// From the full screen it's in the window first, and only the next press gets out of it, however long the first is held.
    #[test]
    fn one_step_a_press() {
        let mut p = Page::with(&[(key(7), sized(600.0, 340.0))]);
        p.full = true;
        assert_eq!(p.frame(vec![escape(true)]), None);
        assert!(!p.full);
        for _ in 0..30 {
            assert_eq!(p.frame(vec![escape(true)]), None, "it's still held");
        }
        p.frame(vec![escape(false)]);
        assert_eq!(p.press(), Some(key(7)));
    }

    /// What's open over it goes first.
    #[test]
    fn what_is_open_goes_first() {
        let mut p = Page::with(&[(key(7), sized(600.0, 340.0))]);
        p.card = true;
        assert_eq!(p.press(), None);
        assert!(!p.card);
        assert_eq!(p.press(), Some(key(7)));

        // A menu: egui closes it itself, before anybody's asked.
        let mut p = Page::with(&[(key(7), sized(600.0, 340.0))]);
        p.frame(vec![]);
        let at = pos2(30.0, 38.0);
        let button = |pressed| Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        p.frame(vec![Event::PointerMoved(at)]);
        p.frame(vec![button(true)]);
        p.frame(vec![button(false)]);
        p.frame(vec![]);
        assert!(egui::Popup::is_any_open(&p.ctx), "the menu didn't open: is the button still there?");
        assert_eq!(p.press(), None);
        assert!(!egui::Popup::is_any_open(&p.ctx));
        assert_eq!(p.press(), Some(key(7)));
    }

    /// In the middle of a message the first press is the box's; in an empty one it's as good as anywhere.
    #[test]
    fn typing_goes_first() {
        let mut p = Page::with(&[(key(7), sized(600.0, 340.0))]);
        p.frame(vec![]);
        let focus = |p: &Page| p.ctx.memory_mut(|m| m.request_focus(p.box_id.unwrap()));
        focus(&p);
        p.frame(vec![]);
        assert_eq!(p.press(), Some(key(7)), "there's nothing in the message box");
        focus(&p);
        p.frame(vec![Event::Text("half a sente".into())]);
        assert_eq!(p.text, "half a sente");
        assert_eq!(p.press(), None);
        assert_eq!(p.press(), Some(key(7)));
        // (Another box, a search say: being in it is reason enough.)
        (p.text, p.other) = (String::new(), true);
        focus(&p);
        p.frame(vec![]);
        assert_eq!(p.press(), None);
        assert_eq!(p.press(), Some(key(7)));
    }

    /// What closes on Escape takes the key: only looking whether it was pressed, it'd leave it for the share behind it.
    #[test]
    fn what_closes_takes_the_key() {
        // Those that aren't ever over a share, or whose business it isn't: a text's selection goes, and that's not a thing that's open.
        const ELSEWHERE: [&str; 6] = ["casino", "studio", "poker", "webview", "select.rs", "esc.rs"];
        fn look(dir: &std::path::Path, found: &mut Vec<String>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let (path, name) = (e.path(), e.file_name().to_string_lossy().into_owned());
                if ELSEWHERE.contains(&name.as_str()) {
                    continue;
                }
                if path.is_dir() {
                    look(&path, found);
                } else if name.ends_with(".rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    let lines = text.lines().enumerate().filter(|(_, l)| l.contains("key_pressed(") && l.contains("Key::Escape"));
                    found.extend(lines.map(|(n, l)| format!("{name}:{}: {}", n + 1, l.trim())));
                }
            }
        }
        let mut found = Vec::new();
        look(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found);
        assert!(found.is_empty(), "these look whether Escape was pressed and leave it for the share behind them (`esc::pressed` takes it):\n{}", found.join("\n"));
    }
}
