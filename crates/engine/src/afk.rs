//! AFK (0.16.22, Blue: "afk key. Feature to bind a key to flag you as AFK so others have an
//! indicator you walked away, when you come back, pressing any key or mouseclick would take you
//! out of AFK").
//!
//! The key works anywhere, as the mute shortcut does (`hotkey::ComboWatcher`; `Settings::afk_key`).
//! Pressed, everyone who sees me sees I'm AFK ([`AFK_KEY_FEATURE`]; an older server shows me
//! idle) until I press any key or click: anywhere on the PC, or in Pyr's own window where that's
//! all Pyr can hear (Wayland). The press that starts it doesn't end it: what's held as it starts
//! counts only once it's let go and pressed again. Moving the mouse doesn't (a nudged desk), nor
//! does the wheel, nor locking the PC on the way out (Win+L). Said on another PC of mine, a press
//! here ends it too.
//!
//! (0.16.23) Blue: "AFK key on Hyprland". There (Omarchy's desktop) the key goes the way push to
//! talk's does: Hyprland passes it on, whatever program it's pressed in (`hotkey::wayland`); and a
//! key or a click in any program ends it (`hotkey::presses`).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use device_query::Keycode;
use parking_lot::Mutex;
use pyr_proto::control::{AFK_KEY_FEATURE, Request};

use crate::Shared;
use crate::sfx::Sound;

/// The press that ended it can't start it again (it's the AFK key pressed on coming back), nor
/// can the one that started it end it.
const SAME_PRESS: Duration = Duration::from_millis(400);
/// How often a press is looked for while it's on (a quick click is held a few hundredths of a
/// second).
const LOOK_EVERY: Duration = Duration::from_millis(8);
/// Nothing counts for this long after the Windows key goes down: it's Win+L, the PC locked as I
/// leave. (By the clock: once it's locked, the keys let go aren't seen here.)
const WIN_KEY: Duration = Duration::from_millis(1500);

#[derive(Default)]
pub(crate) struct Afk {
    /// When I went, and when I last came back.
    went: Mutex<Option<Instant>>,
    back: Mutex<Option<Instant>>,
    /// Someone's looking for a press ([`watch`]).
    watching: AtomicBool,
    /// Whether the AFK key's held, as Hyprland says (0.16.23).
    #[cfg(target_os = "linux")]
    pub(crate) key_down: Mutex<Option<Arc<AtomicBool>>>,
}

impl Afk {
    /// One press can be heard twice on Hyprland (from it, and by X11 or Pyr's own window): it
    /// counts once.
    fn just(when: &Mutex<Option<Instant>>) -> bool {
        when.lock().is_some_and(|t| t.elapsed() < SAME_PRESS)
    }
}

/// A key held, or a mouse button (1 left, 2 right, 3 middle, 4 and 5 the side ones; X11's numbers
/// on Linux).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Press {
    Key(Keycode),
    Button(usize),
}

/// The keys and buttons held anywhere on the PC.
struct Hands {
    #[cfg(target_os = "linux")]
    x: crate::hotkey::x11keys::X11Input,
    #[cfg(not(target_os = "linux"))]
    d: device_query::DeviceState,
}

impl Hands {
    /// None where the system can't say (Wayland with no X programs).
    fn new() -> Option<Hands> {
        #[cfg(target_os = "linux")]
        {
            let x = crate::hotkey::x11keys::X11Input::new();
            x.here().then_some(Hands { x })
        }
        #[cfg(not(target_os = "linux"))]
        device_query::DeviceState::checked_new().map(|d| Hands { d })
    }

    fn held(&mut self) -> Vec<Press> {
        #[cfg(target_os = "linux")]
        {
            // (4 to 7 are the wheel's.)
            let buttons = [1, 2, 3, 8, 9].into_iter().filter(|b| self.x.button(*b)).map(Press::Button).collect::<Vec<_>>();
            self.x.keys().into_iter().map(Press::Key).chain(buttons).collect()
        }
        #[cfg(not(target_os = "linux"))]
        {
            use device_query::DeviceQuery;
            let buttons = self.d.get_mouse().button_pressed;
            let buttons = buttons.into_iter().enumerate().skip(1).filter(|(_, on)| *on).map(|(b, _)| Press::Button(b));
            self.d.get_keys().into_iter().map(Press::Key).chain(buttons).collect()
        }
    }
}

/// What's held as I'm AFK, from one look to the next.
struct Held {
    keys: Vec<Press>,
    /// When the Windows key last went down.
    win: Option<Instant>,
}

impl Held {
    /// What's held `now`: whether something was pressed since the last look (what's been let go is
    /// forgotten, so pressing it again counts).
    fn pressed(&mut self, now: &[Press], at: Instant) -> bool {
        let new: Vec<Press> = now.iter().filter(|p| !self.keys.contains(p)).copied().collect();
        self.keys.retain(|p| now.contains(p));
        if new.iter().any(|p| matches!(p, Press::Key(Keycode::LMeta | Keycode::RMeta))) {
            self.win = Some(at);
        }
        if self.win.is_some_and(|t| at.saturating_duration_since(t) < WIN_KEY) {
            self.keys.extend(new);
            return false;
        }
        !new.is_empty()
    }
}

/// The AFK key: away, or back.
pub(crate) fn key(shared: &Arc<Shared>) {
    if afk_anywhere(shared) {
        if !Afk::just(&shared.afk.went) {
            back(shared);
        }
    } else if !Afk::just(&shared.afk.back) {
        go(shared);
    }
}

/// The AFK key, as Hyprland passes it on or Pyr's own window hears it on Wayland (0.16.23): one that
/// types on its own just types while Pyr's own box has the keys.
pub(crate) fn key_there(shared: &Arc<Shared>) {
    let types = crate::hotkey::needs_modifier(&shared.state.read_recursive().settings.afk_key);
    if !(types && shared.typing.load(Ordering::Relaxed) && shared.window_in_front()) {
        key(shared);
    }
}

fn go(shared: &Arc<Shared>) {
    *shared.afk.went.lock() = Some(Instant::now());
    shared.state.write().my_afk = true;
    tracing::info!("AFK (the AFK key)");
    shared.play(Sound::Afk);
    crate::idle::wake(shared);
    (shared.repaint)();
    watch(shared);
}

/// A press or a click, here or anywhere on the PC: back, wherever it was said I'm AFK.
fn back(shared: &Arc<Shared>) {
    let elsewhere: Vec<String> = {
        let mut st = shared.state.write();
        let was = std::mem::take(&mut st.my_afk);
        let my_uid = st.my_uid.clone();
        let elsewhere: Vec<String> = st
            .servers
            .iter_mut()
            .filter(|s| s.has(AFK_KEY_FEATURE) && (s.afk_sent || s.me.as_ref().is_some_and(|m| m.afk)))
            .map(|s| {
                s.afk_sent = false;
                // (Shown back here at once, before the server says so.)
                for m in s.me.iter_mut().chain(s.members.get_mut(&my_uid)) {
                    m.afk = false;
                }
                s.key.clone()
            })
            .collect();
        if !was && elsewhere.is_empty() {
            return;
        }
        elsewhere
    };
    *shared.afk.back.lock() = Some(Instant::now());
    tracing::info!("back from AFK");
    let servers = shared.servers.lock();
    for key in &elsewhere {
        if let Some(h) = servers.get(key) {
            h.notify(Request::SayAfk { afk: false });
        }
    }
    drop(servers);
    shared.play(Sound::Back);
    crate::idle::wake(shared);
    (shared.repaint)();
}

/// A key or a click in Pyr's own window (the app says: all Pyr hears on Wayland).
pub(crate) fn heard_here(shared: &Arc<Shared>) {
    if !Afk::just(&shared.afk.went) && afk_anywhere(shared) {
        back(shared);
    }
}

/// I'm AFK: here, or said so on another PC of mine that a server knows of.
pub(crate) fn afk_anywhere(shared: &Shared) -> bool {
    shared.state.read_recursive().i_am_afk()
}

/// Looks for a press while I'm AFK, and ends it.
pub(crate) fn watch(shared: &Arc<Shared>) {
    if shared.afk.watching.swap(true, Ordering::AcqRel) {
        return;
    }
    let s = shared.clone();
    let started = std::thread::Builder::new().name("pyr-afk".into()).spawn(move || {
        let mut hands = Hands::new();
        let mut held = Held { keys: hands.as_mut().map(Hands::held).unwrap_or_default(), win: None };
        #[cfg(target_os = "linux")]
        let mut there = crate::hotkey::presses::Presses::here();
        #[cfg(not(target_os = "linux"))]
        let there: Option<()> = None;
        while (hands.is_some() || there.is_some()) && afk_anywhere(&s) {
            std::thread::sleep(LOOK_EVERY);
            let now = Instant::now();
            if let Some(h) = &mut hands {
                let keys = h.held();
                // (On Hyprland the AFK key can come from it before X11 has it held.)
                if there.is_some() && Afk::just(&s.afk.went) {
                    held.keys = keys;
                } else if held.pressed(&keys, now) {
                    back(&s);
                    break;
                }
            }
            #[cfg(target_os = "linux")]
            if let Some(p) = &mut there {
                let going = crate::hotkey::presses::Going {
                    went: *s.afk.went.lock(),
                    key_held: s.afk.key_down.lock().as_ref().is_some_and(|d| d.load(Ordering::Relaxed)),
                    x11_heard: hands.is_some(),
                };
                match p.pressed(going) {
                    Ok(false) => {}
                    Ok(true) => {
                        // (Someone's here: not idle either. The system's own word on that, X11's,
                        // knows nothing of Wayland's programs.)
                        s.last_activity_ms.store(pyr_proto::now_ms(), Ordering::Relaxed);
                        back(&s);
                        break;
                    }
                    Err(e) => {
                        tracing::info!("AFK: Hyprland stopped telling of presses ({e})");
                        there = None;
                    }
                }
            }
        }
        s.afk.watching.store(false, Ordering::Release);
    });
    if let Err(e) = started {
        shared.afk.watching.store(false, Ordering::Release);
        tracing::warn!("can't look for a key to end AFK: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The press that sets it doesn't end it (it's still held); the next one does, the AFK key
    /// itself pressed again too, or a click; a held key alone never does.
    #[test]
    fn the_press_that_sets_it_doesnt_end_it() {
        use Press::{Button, Key};
        let f9 = Key(Keycode::F9);
        let t = Instant::now();
        let held = |keys: &[Press]| Held { keys: keys.to_vec(), win: None };
        let mut h = held(&[f9]);
        assert!(!h.pressed(&[f9], t), "still held from setting it");
        assert!(!h.pressed(&[], t), "let go");
        assert!(h.pressed(&[f9], t), "pressed again: back");
        let mut h = held(&[Key(Keycode::LControl), f9]);
        assert!(!h.pressed(&[Key(Keycode::LControl)], t), "one let go, the other held");
        assert!(h.pressed(&[Key(Keycode::LControl), Button(1)], t), "a click with it held: back");
        let mut h = held(&[Key(Keycode::W)]);
        for _ in 0..500 {
            assert!(!h.pressed(&[Key(Keycode::W)], t), "a key held down (a game's autorun) isn't a press");
        }
        let mut h = held(&[]);
        assert!(!h.pressed(&[], t));
        assert!(h.pressed(&[Button(3)], t), "any button");
    }

    /// The PC locked with Win+L as I leave: still AFK, however the keys are let go, or if they
    /// never are as far as Pyr sees (the lock screen has them); the next press after it is me back.
    #[test]
    fn locking_the_pc_on_the_way_out_isnt_coming_back() {
        use Press::{Button, Key};
        let (win, l) = (Key(Keycode::LMeta), Key(Keycode::L));
        let t = Instant::now();
        let at = |ms: u64| t + Duration::from_millis(ms);
        for win in [win, Key(Keycode::RMeta)] {
            let mut h = Held { keys: vec![], win: None };
            assert!(!h.pressed(&[win], at(0)));
            assert!(!h.pressed(&[win, l], at(180)));
            assert!(!h.pressed(&[l], at(260)), "the Windows key let go first");
            assert!(!h.pressed(&[], at(300)));
            assert!(!h.pressed(&[], at(600_000)));
            assert!(h.pressed(&[Button(1)], at(600_010)), "a click on coming back");
        }
        // (Its keys never seen let go.)
        let mut h = Held { keys: vec![], win: None };
        assert!(!h.pressed(&[win], at(0)) && !h.pressed(&[win, l], at(100)));
        for s in 1..600 {
            assert!(!h.pressed(&[win, l], at(s * 1000)));
        }
        assert!(h.pressed(&[win, l, Key(Keycode::Space)], at(600_010)), "any other key ends it all the same");
    }
}
