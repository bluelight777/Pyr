//! The keyboard for an app that runs in Pyr: what Pyr's window hears of it, as the app's page is told (`super::Do::Key`,
//! `super::Do::Type`). A key comes with what it writes on this keyboard, whatever language that's in; words that come by
//! themselves (from a pen, an emoji picker, another language's own way of writing) are written as they are.

use eframe::egui::{self, Event, Modifiers};

use super::{Do, Key};

/// A key by where it is on the keyboard: a page's name for that, Windows' number, Linux's, and what it writes on an English one,
/// by itself and with Shift.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub code: &'static str,
    pub number: u32,
    pub linux: u8,
    /// Its name to a page, when it doesn't write.
    pub name: &'static str,
    pub plain: char,
    pub shifted: char,
}

const NONE: char = '\0';

const fn p(code: &'static str, number: u32, linux: u8, name: &'static str, plain: char, shifted: char) -> Place {
    Place { code, number, linux, name, plain, shifted }
}

/// All of them. (What Pyr's window doesn't tell apart, the right Shift from the left say, is here once.)
pub const PLACES: &[Place] = &[
    p("Escape", 0x1b, 1, "Escape", NONE, NONE), p("Digit1", 0x31, 2, "", '1', '!'), p("Digit2", 0x32, 3, "", '2', '@'), p("Digit3", 0x33, 4, "", '3', '#'),
    p("Digit4", 0x34, 5, "", '4', '$'), p("Digit5", 0x35, 6, "", '5', '%'), p("Digit6", 0x36, 7, "", '6', '^'), p("Digit7", 0x37, 8, "", '7', '&'),
    p("Digit8", 0x38, 9, "", '8', '*'), p("Digit9", 0x39, 10, "", '9', '('), p("Digit0", 0x30, 11, "", '0', ')'), p("Minus", 0xbd, 12, "", '-', '_'),
    p("Equal", 0xbb, 13, "", '=', '+'), p("Backspace", 0x08, 14, "Backspace", NONE, NONE), p("Tab", 0x09, 15, "Tab", NONE, NONE), p("KeyQ", 0x51, 16, "", 'q', 'Q'),
    p("KeyW", 0x57, 17, "", 'w', 'W'), p("KeyE", 0x45, 18, "", 'e', 'E'), p("KeyR", 0x52, 19, "", 'r', 'R'), p("KeyT", 0x54, 20, "", 't', 'T'),
    p("KeyY", 0x59, 21, "", 'y', 'Y'), p("KeyU", 0x55, 22, "", 'u', 'U'), p("KeyI", 0x49, 23, "", 'i', 'I'), p("KeyO", 0x4f, 24, "", 'o', 'O'),
    p("KeyP", 0x50, 25, "", 'p', 'P'), p("BracketLeft", 0xdb, 26, "", '[', '{'), p("BracketRight", 0xdd, 27, "", ']', '}'), p("Enter", 0x0d, 28, "Enter", NONE, NONE),
    p("ControlLeft", 0x11, 29, "Control", NONE, NONE), p("KeyA", 0x41, 30, "", 'a', 'A'), p("KeyS", 0x53, 31, "", 's', 'S'), p("KeyD", 0x44, 32, "", 'd', 'D'),
    p("KeyF", 0x46, 33, "", 'f', 'F'), p("KeyG", 0x47, 34, "", 'g', 'G'), p("KeyH", 0x48, 35, "", 'h', 'H'), p("KeyJ", 0x4a, 36, "", 'j', 'J'),
    p("KeyK", 0x4b, 37, "", 'k', 'K'), p("KeyL", 0x4c, 38, "", 'l', 'L'), p("Semicolon", 0xba, 39, "", ';', ':'), p("Quote", 0xde, 40, "", '\'', '"'),
    p("Backquote", 0xc0, 41, "", '`', '~'), p("ShiftLeft", 0x10, 42, "Shift", NONE, NONE), p("Backslash", 0xdc, 43, "", '\\', '|'), p("KeyZ", 0x5a, 44, "", 'z', 'Z'),
    p("KeyX", 0x58, 45, "", 'x', 'X'), p("KeyC", 0x43, 46, "", 'c', 'C'), p("KeyV", 0x56, 47, "", 'v', 'V'), p("KeyB", 0x42, 48, "", 'b', 'B'),
    p("KeyN", 0x4e, 49, "", 'n', 'N'), p("KeyM", 0x4d, 50, "", 'm', 'M'), p("Comma", 0xbc, 51, "", ',', '<'), p("Period", 0xbe, 52, "", '.', '>'),
    p("Slash", 0xbf, 53, "", '/', '?'), p("AltLeft", 0x12, 56, "Alt", NONE, NONE), p("Space", 0x20, 57, "", ' ', ' '), p("F1", 0x70, 59, "F1", NONE, NONE),
    p("F2", 0x71, 60, "F2", NONE, NONE), p("F3", 0x72, 61, "F3", NONE, NONE), p("F4", 0x73, 62, "F4", NONE, NONE), p("F5", 0x74, 63, "F5", NONE, NONE),
    p("F6", 0x75, 64, "F6", NONE, NONE), p("F7", 0x76, 65, "F7", NONE, NONE), p("F8", 0x77, 66, "F8", NONE, NONE), p("F9", 0x78, 67, "F9", NONE, NONE),
    p("F10", 0x79, 68, "F10", NONE, NONE), p("F11", 0x7a, 87, "F11", NONE, NONE), p("F12", 0x7b, 88, "F12", NONE, NONE), p("Home", 0x24, 102, "Home", NONE, NONE),
    p("ArrowUp", 0x26, 103, "ArrowUp", NONE, NONE), p("PageUp", 0x21, 104, "PageUp", NONE, NONE), p("ArrowLeft", 0x25, 105, "ArrowLeft", NONE, NONE),
    p("ArrowRight", 0x27, 106, "ArrowRight", NONE, NONE), p("End", 0x23, 107, "End", NONE, NONE), p("ArrowDown", 0x28, 108, "ArrowDown", NONE, NONE),
    p("PageDown", 0x22, 109, "PageDown", NONE, NONE), p("Insert", 0x2d, 110, "Insert", NONE, NONE), p("Delete", 0x2e, 111, "Delete", NONE, NONE),
];

pub fn place(code: &str) -> Option<&'static Place> {
    PLACES.iter().find(|p| p.code == code)
}

/// Where a key is, by egui's name for it.
fn place_of(k: egui::Key) -> Option<&'static Place> {
    use egui::Key as K;
    let by = |c: char| PLACES.iter().find(|p| p.plain == c || p.shifted == c);
    match k {
        K::Escape => place("Escape"),
        K::Tab => place("Tab"),
        K::Backspace => place("Backspace"),
        K::Enter => place("Enter"),
        K::Space => place("Space"),
        K::Insert => place("Insert"),
        K::Delete => place("Delete"),
        K::Home => place("Home"),
        K::End => place("End"),
        K::PageUp => place("PageUp"),
        K::PageDown => place("PageDown"),
        K::ArrowUp => place("ArrowUp"),
        K::ArrowDown => place("ArrowDown"),
        K::ArrowLeft => place("ArrowLeft"),
        K::ArrowRight => place("ArrowRight"),
        // (egui's sign for it is a longer one than the key's.)
        K::Minus => place("Minus"),
        // (Its letter, its digit, or its sign; F1 and on by their names.)
        k => match k.symbol_or_name() {
            s if s.chars().count() == 1 => by(s.chars().next()?.to_ascii_lowercase()),
            s => place(s),
        },
    }
}

/// What an app has been told is held down.
#[derive(Default)]
pub struct Keys {
    down: Vec<&'static Place>,
    with: Modifiers,
}

fn with(m: Modifiers) -> u32 {
    u32::from(m.alt) | u32::from(m.ctrl) << 1 | u32::from(m.shift) << 3
}

impl Keys {
    fn told(&self, at: &'static Place, writes: &str, down: bool, again: bool) -> Do {
        // (Named by what it writes; held with Ctrl it writes nothing, and goes by its own letter.)
        let own = if self.with.shift { at.shifted } else { at.plain };
        let key = if !writes.is_empty() && at.name.is_empty() { writes.to_string() } else if at.name.is_empty() { own.to_string() } else { at.name.to_string() };
        let writes = match at.code {
            "Enter" if down => "\r".to_string(),
            _ => writes.to_string(),
        };
        Do::Key(Key { key, code: at.code, number: at.number, writes, down, again, with: with(self.with) })
    }

    /// Ctrl, Shift and Alt, which the window tells of only by the way: pressed or let go of since.
    fn helds(&mut self, now: Modifiers, out: &mut Vec<Do>) {
        for (code, was, is) in [("ControlLeft", self.with.ctrl, now.ctrl), ("ShiftLeft", self.with.shift, now.shift), ("AltLeft", self.with.alt, now.alt)] {
            if was != is {
                match code {
                    "ControlLeft" => self.with.ctrl = is,
                    "ShiftLeft" => self.with.shift = is,
                    _ => self.with.alt = is,
                }
                let at = place(code).expect("it's in the list");
                out.push(self.told(at, "", is, false));
            }
        }
    }

    /// What was pressed, let go of and written in this frame.
    pub fn hear(&mut self, events: &[Event], now: Modifiers) -> Vec<Do> {
        let mut out = Vec::new();
        let mut n = 0;
        while n < events.len() {
            match &events[n] {
                Event::Key { key, physical_key, pressed, repeat, modifiers } => {
                    self.helds(*modifiers, &mut out);
                    if let Some(at) = physical_key.and_then(place_of).or_else(|| place_of(*key)) {
                        if *pressed {
                            // What it writes comes right after it.
                            let writes = match events.get(n + 1) {
                                Some(Event::Text(t)) if at.name.is_empty() => {
                                    n += 1;
                                    t.as_str()
                                }
                                _ => "",
                            };
                            let again = *repeat || self.down.contains(&at);
                            out.push(self.told(at, writes, true, again));
                            if !self.down.contains(&at) {
                                self.down.push(at);
                            }
                        } else if self.down.contains(&at) {
                            self.down.retain(|d| *d != at);
                            out.push(self.told(at, "", false, false));
                        }
                    }
                }
                Event::Text(t) | Event::Paste(t) | Event::Ime(egui::ImeEvent::Commit(t)) if !t.is_empty() => out.push(Do::Type(t.clone())),
                _ => {}
            }
            n += 1;
        }
        self.helds(now, &mut out);
        out
    }

    /// Nothing's held any more: the app's no longer the one that hears the keyboard.
    pub fn let_go(&mut self) -> Vec<Do> {
        let mut out = Vec::new();
        for at in std::mem::take(&mut self.down) {
            out.push(self.told(at, "", false, false));
        }
        self.helds(Modifiers::NONE, &mut out);
        out
    }
}

/// Keys by their names, as an AI asks for them ("ArrowLeft", "Enter", "a b c", "Hello there"): each name pressed and let go
/// of; whatever isn't one is written.
pub fn named(what: &str) -> Vec<Do> {
    let mut k = Keys::default();
    let each = |k: &mut Keys, at: &'static Place, writes: &str| [k.told(at, writes, true, false), k.told(at, "", false, false)];
    let one = |k: &mut Keys, w: &str| match place(w).filter(|p| !p.name.is_empty()).or_else(|| (w == "Space").then(|| place("Space")).flatten()) {
        Some(at) => Some(each(k, at, if at.code == "Space" { " " } else { "" })),
        None => {
            let c = w.chars().next().filter(|_| w.chars().count() == 1)?;
            let at = PLACES.iter().find(|p| p.plain == c || p.shifted == c)?;
            Some(each(k, at, w))
        }
    };
    let words: Vec<&str> = what.split(' ').filter(|w| !w.is_empty()).collect();
    let all: Option<Vec<[Do; 2]>> = words.iter().map(|w| one(&mut k, w)).collect();
    match all {
        Some(v) if !v.is_empty() => v.into_iter().flatten().collect(),
        _ => vec![Do::Type(what.to_string())],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(k: egui::Key, physical: egui::Key, pressed: bool, modifiers: Modifiers) -> Event {
        Event::Key { key: k, physical_key: Some(physical), pressed, repeat: false, modifiers }
    }

    fn says(d: &[Do]) -> Vec<String> {
        d.iter()
            .map(|d| match d {
                Do::Key(k) => format!("{}{} {} {:?} {}", if k.down { "+" } else { "-" }, k.code, k.key, k.writes, k.with),
                Do::Type(t) => format!("types {t:?}"),
                other => format!("{other:?}"),
            })
            .collect()
    }

    /// Each place has a name of its own, a number for each system, and is found again by it.
    #[test]
    fn every_key_is_in_the_list_once() {
        for (i, a) in PLACES.iter().enumerate() {
            assert!(a.name.is_empty() == (a.plain != NONE), "{a:?}");
            for b in &PLACES[i + 1..] {
                assert!(a.code != b.code && a.linux != b.linux && a.number != b.number, "{a:?} {b:?}");
            }
        }
        // Every key egui has that's on an ordinary keyboard is found, by its letter, sign or name.
        for k in egui::Key::ALL {
            let far = matches!(k, egui::Key::BrowserBack | egui::Key::Copy | egui::Key::Cut | egui::Key::Paste) || (k.name().starts_with('F') && k.name()[1..].parse::<u32>().is_ok_and(|n| n > 12));
            assert!(place_of(*k).is_some() || far, "{k:?} isn't found");
        }
        assert_eq!(place_of(egui::Key::A).unwrap().code, "KeyA");
        assert_eq!(place_of(egui::Key::Questionmark).unwrap().code, "Slash");
        assert_eq!(place_of(egui::Key::F5).unwrap().code, "F5");
    }

    /// A key comes with what it writes on this keyboard, where it is on it, and Shift and Ctrl as they're held.
    #[test]
    fn a_key_comes_with_what_it_writes() {
        let mut k = Keys::default();
        let shift = Modifiers { shift: true, ..Default::default() };
        // A French keyboard's A is where an English one's Q is.
        assert_eq!(says(&k.hear(&[key(egui::Key::A, egui::Key::Q, true, Modifiers::NONE), Event::Text("a".into())], Modifiers::NONE)), [r#"+KeyQ a "a" 0"#]);
        assert_eq!(says(&k.hear(&[key(egui::Key::A, egui::Key::Q, false, Modifiers::NONE)], Modifiers::NONE)), [r#"-KeyQ q "" 0"#]);
        assert_eq!(says(&k.hear(&[key(egui::Key::W, egui::Key::W, true, shift), Event::Text("W".into())], shift)), [r#"+ShiftLeft Shift "" 8"#, r#"+KeyW W "W" 8"#]);
        assert_eq!(says(&k.hear(&[], Modifiers::NONE)), [r#"-ShiftLeft Shift "" 0"#]);
        assert_eq!(says(&k.hear(&[key(egui::Key::Enter, egui::Key::Enter, true, Modifiers::NONE)], Modifiers::NONE)), [r#"+Enter Enter "\r" 0"#]);
        // What's still held is let go of when the app isn't the one that hears it any more.
        assert_eq!(says(&k.let_go()), [r#"-KeyW w "" 0"#, r#"-Enter Enter "" 0"#]);
        assert!(k.let_go().is_empty());
        // Ctrl and a letter writes nothing.
        let ctrl = Modifiers { ctrl: true, command: true, ..Default::default() };
        assert_eq!(says(&k.hear(&[key(egui::Key::Z, egui::Key::Z, true, ctrl)], ctrl)), [r#"+ControlLeft Control "" 2"#, r#"+KeyZ z "" 2"#]);
        k.let_go();
        // Words that come by themselves are written as they are.
        assert_eq!(says(&k.hear(&[Event::Ime(egui::ImeEvent::Commit("こんにちは".into())), Event::Paste("a b".into())], Modifiers::NONE)), ["types \"こんにちは\"", "types \"a b\""]);
        // One let go of that was pressed before the app was there: it's told nothing of it.
        assert!(k.hear(&[key(egui::Key::B, egui::Key::B, false, Modifiers::NONE)], Modifiers::NONE).is_empty());
    }

    #[test]
    fn keys_by_their_names() {
        assert_eq!(says(&named("ArrowLeft a")), [r#"+ArrowLeft ArrowLeft "" 0"#, r#"-ArrowLeft ArrowLeft "" 0"#, r#"+KeyA a "a" 0"#, r#"-KeyA a "" 0"#]);
        assert_eq!(says(&named("Space")), [r#"+Space   " " 0"#, r#"-Space   "" 0"#]);
        assert_eq!(says(&named("Hello there")), ["types \"Hello there\""]);
        assert_eq!(says(&named("")), ["types \"\""]);
    }
}
