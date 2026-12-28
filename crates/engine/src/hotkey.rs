//! Global push-to-talk: polls the key/mouse state without grabbing the key, so the key
//! still works in your game or other apps (Discord-style). Works on Windows, macOS
//! (needs Accessibility permission) and X11; on Wayland through the desktop's global shortcuts
//! and in Pyr's own window (`wayland`, 0.16.3).

use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use parking_lot::Mutex;

#[cfg(target_os = "linux")]
pub mod anywhere;
#[cfg(target_os = "linux")]
pub mod presses;
#[cfg(all(test, target_os = "linux"))]
pub(crate) mod stand_in;
#[cfg(target_os = "linux")]
pub mod wayland;
#[cfg(windows)]
pub mod win_keys;
#[cfg(target_os = "linux")]
pub mod x11keys;

/// How often the keys are looked at when none of them matters now (a moment, no more, before one that
/// starts to is heard).
const RESTS: Duration = Duration::from_millis(100);

pub struct PttWatcher {
    stop: Arc<AtomicBool>,
    pub key: Arc<Mutex<String>>,
    /// Push to talk's the input mode now: nobody asks for its key otherwise (0.16.24).
    on: Arc<AtomicBool>,
    /// The key held in Pyr's own window (the app says, each frame). Heard on Wayland only, where
    /// nothing else sees keys while Pyr's window has them unless the desktop passes them on (X11,
    /// Windows and macOS see them there already).
    pub window: Arc<AtomicBool>,
    #[cfg(target_os = "linux")]
    wayland: Option<wayland::WaylandPtt>,
    /// (0.17.2) The program in front that has the keys to itself, and since when: Windows keeps them from Pyr there (`win_keys::Keeper`).
    kept: Arc<Mutex<Option<(String, Instant)>>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

/// Key names offered in settings (device_query names).
pub const KEY_CHOICES: &[&str] = &[
    "Grave", "CapsLock", "LControl", "RControl", "LAlt", "RAlt", "LShift", "RShift", "Space", "Tab", "V", "B", "T", "F13",
    "F14", "F15", "F8", "F9", "F10", "Mouse4", "Mouse5",
];

pub fn key_label(name: &str) -> String {
    match name {
        "Grave" => "` (backtick)".into(),
        "LControl" => "Left Ctrl".into(),
        "RControl" => "Right Ctrl".into(),
        "LAlt" => "Left Alt".into(),
        "RAlt" => "Right Alt".into(),
        "LShift" => "Left Shift".into(),
        "RShift" => "Right Shift".into(),
        "Mouse4" => "Mouse button 4 (back)".into(),
        "Mouse5" => "Mouse button 5 (forward)".into(),
        other => other.to_string(),
    }
}

impl PttWatcher {
    /// Start polling. `down` follows the key state (`on`: push to talk's the input mode now; on
    /// Wayland the desktop's asked for its shortcut only then). `rt` and `profile`: for the
    /// desktop's shortcut on Wayland.
    pub fn start(key: String, on: bool, down: Arc<AtomicBool>, rt: Option<tokio::runtime::Handle>, profile: Option<&str>, on_change: Arc<dyn Fn() + Send + Sync>) -> PttWatcher {
        let stop = Arc::new(AtomicBool::new(false));
        let window = Arc::new(AtomicBool::new(false));
        #[cfg(target_os = "linux")]
        let wayland = rt.filter(|_| wayland::is_wayland()).map(|rt| wayland::WaylandPtt::new(rt, profile, on_change.clone()));
        #[cfg(not(target_os = "linux"))]
        let _ = (rt, profile);
        // What else holds it down: on Wayland, the desktop's shortcut and Pyr's own window.
        #[allow(unused_mut)]
        let mut also: Vec<Arc<AtomicBool>> = Vec::new();
        #[cfg(target_os = "linux")]
        if let Some(w) = &wayland {
            also.push(w.down.clone());
            also.push(window.clone());
        }
        let first = key.clone();
        let key = Arc::new(Mutex::new(key));
        let wanted = Arc::new(AtomicBool::new(on));
        let (st, k, wants) = (stop.clone(), key.clone(), wanted.clone());
        let kept: Arc<Mutex<Option<(String, Instant)>>> = Arc::default();
        #[cfg(windows)]
        let keeps = kept.clone();
        let thread = std::thread::Builder::new()
            .name("pyr-ptt".into())
            .spawn(move || {
                #[cfg(not(target_os = "linux"))]
                use device_query::Keycode;
                // (Linux, 0.16.7: X11 asked through x11rb, see `x11keys`; reconnected if the X
                // server goes away, where Xlib ended Pyr. 0.17.2: beside the rest on Wayland.)
                #[cfg(target_os = "linux")]
                let mut x11 = x11keys::Held::new(!also.is_empty(), k.clone(), st.clone(), wants.clone());
                #[cfg(target_os = "linux")]
                let here_at_all = x11.here_at_all();
                #[cfg(not(any(target_os = "linux", windows)))]
                let state = device_query::DeviceState::checked_new();
                #[cfg(not(any(target_os = "linux", windows)))]
                let here_at_all = state.is_some();
                #[cfg(windows)]
                let here_at_all = true;
                #[cfg(windows)]
                let (mut keeper, mut looked) = (win_keys::Keeper::default(), Instant::now());
                #[cfg(windows)]
                win_keys::goes_first();
                if !here_at_all {
                    if also.is_empty() {
                        tracing::warn!("push-to-talk unavailable: can't read keyboard state");
                        return;
                    }
                    tracing::info!("push-to-talk: no X display: the desktop's shortcut and Pyr's own window only");
                }
                let mut was = false;
                while !st.load(Ordering::Relaxed) {
                    if !wants.load(Ordering::Relaxed) {
                        if std::mem::take(&mut was) {
                            down.store(false, Ordering::Relaxed);
                            on_change();
                        }
                        #[cfg(windows)]
                        keeps.lock().take();
                        std::thread::sleep(RESTS);
                        continue;
                    }
                    let name = k.lock().clone();
                    #[cfg(target_os = "linux")]
                    let here = x11.now(&name);
                    #[cfg(windows)]
                    let here = match name.as_str() {
                        "Mouse4" => win_keys::side_button(false),
                        "Mouse5" => win_keys::side_button(true),
                        other => Keycode::from_str(other).is_ok_and(|c| win_keys::talks(&c)),
                    };
                    #[cfg(not(any(target_os = "linux", windows)))]
                    let here = match &state {
                        None => false,
                        Some(state) => match name.as_str() {
                            "Mouse4" => mouse_side(state, false),
                            "Mouse5" => mouse_side(state, true),
                            other => match Keycode::from_str(other) {
                                Ok(code) => {
                                    use device_query::DeviceQuery;
                                    state.get_keys().contains(&code)
                                }
                                Err(_) => false,
                            },
                        },
                    };
                    let pressed = here || also.iter().any(|a| a.load(Ordering::Relaxed));
                    if pressed != was {
                        was = pressed;
                        down.store(pressed, Ordering::Relaxed);
                        tracing::debug!("push to talk: {}", if pressed { "held" } else { "let go" });
                        on_change();
                    }
                    // (Once the key's been passed on: who's in front takes a look at their file, and the microphone isn't to be open for that long.)
                    #[cfg(windows)]
                    if looked.elapsed() > RESTS * 2 {
                        looked = Instant::now();
                        let by = keeper.look(here);
                        let mut had = keeps.lock();
                        if had.as_ref().map(|h| h.0.as_str()) != by {
                            match (by, had.take()) {
                                (Some(name), _) => {
                                    tracing::info!("push to talk: {name} is in front and runs as administrator, so Windows keeps the keys from Pyr");
                                    *had = Some((name.to_string(), Instant::now()));
                                }
                                (None, Some((name, since))) => tracing::info!("push to talk: the keys are heard again ({name} had them for {} s)", since.elapsed().as_secs()),
                                (None, None) => {}
                            }
                            drop(had);
                            on_change();
                        }
                    }
                    std::thread::sleep(Duration::from_millis(8));
                }
            })
            .ok();
        let w = PttWatcher {
            stop,
            key,
            on: wanted,
            window,
            #[cfg(target_os = "linux")]
            wayland,
            kept,
            thread,
        };
        w.set(&first, on);
        w
    }

    pub fn set_key(&self, key: &str) {
        *self.key.lock() = key.to_string();
    }

    /// Pyr's closing, or the one an update put in is about to open: what the desktop had for it is let go of, so that the next one can have it.
    pub fn let_go(&self) {
        self.on.store(false, Ordering::Relaxed);
        #[cfg(target_os = "linux")]
        if let Some(w) = &self.wayland {
            w.let_go();
        }
    }

    /// The key, and whether push to talk's the input mode (on Wayland the desktop's shortcut is
    /// bound only then).
    pub fn set(&self, key: &str, on: bool) {
        self.set_key(key);
        self.on.store(on, Ordering::Relaxed);
        #[cfg(target_os = "linux")]
        if let Some(w) = &self.wayland {
            w.set(on.then_some(key));
        }
    }

    /// The program that has the keys to itself now, so that push to talk's isn't heard, and for how long it's had them.
    pub fn kept(&self) -> Option<(String, Duration)> {
        self.kept.lock().as_ref().map(|(name, since)| (name.clone(), since.elapsed()))
    }

    /// On Wayland, what the desktop does with the key, for the settings (None elsewhere).
    pub fn wayland_note(&self) -> Option<WaylandNote> {
        #[cfg(target_os = "linux")]
        if let Some(w) = &self.wayland {
            return Some(w.note().into());
        }
        None
    }
}

#[cfg(target_os = "linux")]
impl From<wayland::Note> for WaylandNote {
    fn from(n: wayland::Note) -> WaylandNote {
        match n {
            wayland::Note::Idle | wayland::Note::Asking => WaylandNote::Asking,
            wayland::Note::Desktop(says) => WaylandNote::Desktop(says),
            wayland::Note::Hyprland(key) => WaylandNote::Hyprland(key),
            wayland::Note::Without(why) => WaylandNote::Without(why),
        }
    }
}

/// What the desktop does with push to talk's key, on Wayland (see `wayland`; the AFK key's too,
/// 0.16.23).
#[derive(Clone, Debug, PartialEq)]
pub enum WaylandNote {
    /// Asking the desktop for its shortcut.
    Asking,
    /// The desktop has it (KDE, GNOME): what it says sets it off, if it says.
    Desktop(String),
    /// Hyprland: Pyr bound it (Hyprland's name for the key).
    Hyprland(String),
    /// No shortcut from the desktop (why): the key works in Pyr's own window only.
    Without(String),
}

/// A mouse side button held: macOS's 4 and 5 (on Linux X11's 8 and 9, see `x11keys`: what
/// device_query calls 4 and 5 there are the wheel's).
#[cfg(not(any(target_os = "linux", windows)))]
fn mouse_side(state: &device_query::DeviceState, forward: bool) -> bool {
    use device_query::DeviceQuery;
    state.get_mouse().button_pressed.get(if forward { 5 } else { 4 }).copied().unwrap_or(false)
}

impl Drop for PttWatcher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Shortcuts that work anywhere: the keys that play soundboard sounds and the mute shortcut
/// (0.13.20), key combinations ("LControl+Key1") polled like push-to-talk, so they work in
/// games without taking the keys away from them. `fire(i)` is called when combination `i` goes
/// down (all its keys held, at least one just now), unless a longer one going off with it holds
/// it (Ctrl + M inside Ctrl + Shift + M), or it's a key you type with on its own and Pyr's own
/// message box has the keys (`typing`): there it just types. It can also record the next
/// combination pressed, for setting one.
pub struct ComboWatcher {
    stop: Arc<AtomicBool>,
    combos: Arc<Mutex<Vec<Vec<device_query::Keycode>>>>,
    recording: Recording,
    recorded: Arc<Mutex<Option<String>>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

/// (0.16.23) How a shortcut's press was heard. On Wayland one press can be heard more than one way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeardBy {
    /// The keys the system says are held ([`ComboWatcher`]; X11's on Linux).
    Keys,
    /// Hyprland, which passes it on (`anywhere`).
    Desktop,
    /// Pyr's own window.
    Window,
}

/// Heard another way within this long, it's the same press.
const SAME_PRESS: Duration = Duration::from_millis(300);

/// (0.16.23) The last shortcut that went off, so that one press heard two ways goes off once.
#[derive(Default)]
pub struct LastPress(Option<(usize, HeardBy, Instant)>);

impl LastPress {
    /// Whether shortcut `i`'s press is one no other way has heard already.
    pub fn is_new(&mut self, i: usize, by: HeardBy, now: Instant) -> bool {
        let heard = self.0.is_some_and(|(j, other, at)| j == i && other != by && now.saturating_duration_since(at) < SAME_PRESS);
        if !heard {
            self.0 = Some((i, by, now));
        }
        !heard
    }
}

/// Whether the next combination pressed is being recorded.
#[derive(Clone, Default)]
pub struct Recording {
    on: Arc<AtomicBool>,
    done: Arc<Mutex<Option<Instant>>>,
}

impl Recording {
    fn set(&self, on: bool) {
        self.on.store(on, Ordering::Relaxed);
    }

    /// One's been pressed: whether it was being recorded (it isn't any more).
    fn take(&self) -> bool {
        let taken = self.on.swap(false, Ordering::Relaxed);
        if taken {
            *self.done.lock() = Some(Instant::now());
        }
        taken
    }

    /// For whoever else hears it (0.16.23): it is, or it was till just now (the press it was may be
    /// heard there a little later). What it sets off already doesn't go off meanwhile.
    pub fn now(&self) -> bool {
        self.on.load(Ordering::Relaxed) || self.done.lock().is_some_and(|t| t.elapsed() < SAME_PRESS)
    }
}

/// Every key in `combos`, once.
fn keys_of(combos: &[Vec<device_query::Keycode>]) -> Vec<device_query::Keycode> {
    let mut all: Vec<device_query::Keycode> = Vec::new();
    for k in combos.iter().flatten() {
        if !all.contains(k) {
            all.push(k.clone());
        }
    }
    all
}

/// Which of `combos` go off when the keys `now` are held, `new` of them just pressed: every one
/// whose keys are all held, one of them just now, except one inside a longer one that's going
/// off too, and a key you type with on its own while Pyr's own message box has the keys.
pub fn going_off(combos: &[Vec<device_query::Keycode>], now: &[device_query::Keycode], new: &[device_query::Keycode], typing: bool) -> Vec<usize> {
    let held: Vec<usize> = (0..combos.len()).filter(|&i| !combos[i].is_empty() && combos[i].iter().all(|k| now.contains(k)) && combos[i].iter().any(|k| new.contains(k))).collect();
    held.iter()
        .copied()
        .filter(|&i| {
            let c = &combos[i];
            let inside_longer = held.iter().any(|&j| combos[j].len() > c.len() && c.iter().all(|k| combos[j].contains(k)));
            let typed = typing && types_alone(c);
            !inside_longer && !typed
        })
        .collect()
}

/// Whether keys are one you type with, on its own (a letter, a digit, Space, Enter…), not a
/// function key, the number pad or Insert/Home/End/Page Up/Page Down, and nothing held with it.
fn types_alone(keys: &[device_query::Keycode]) -> bool {
    use device_query::Keycode::*;
    if keys.is_empty() || keys.iter().any(is_modifier) {
        return false;
    }
    !keys.iter().all(|k| {
        matches!(
            k,
            F1 | F2 | F3 | F4 | F5 | F6 | F7 | F8 | F9 | F10 | F11 | F12 | F13 | F14 | F15 | F16 | F17 | F18 | F19 | F20 | Insert | Home | End | PageUp | PageDown
        ) || k.to_string().starts_with("Numpad")
    })
}

/// What a combination does in most apps (Copy, Paste…), when it's one of those: a shortcut that
/// works anywhere can't go on it, as it would go off every time (0.13.28's list).
pub fn taken_by_apps(combo: &str) -> Option<&'static str> {
    use device_query::Keycode::*;
    let keys = parse_combo(combo)?;
    let mods: Vec<_> = keys.iter().filter(|k| is_modifier(k)).collect();
    let rest: Vec<_> = keys.iter().filter(|k| !is_modifier(k)).collect();
    let [m] = mods[..] else { return None };
    let [key] = rest[..] else { return None };
    match (m, key) {
        (LControl | RControl, C) => Some("Copy"),
        (LControl | RControl, X) => Some("Cut"),
        (LControl | RControl, V) => Some("Paste"),
        (LControl | RControl, A) => Some("Select all"),
        (LControl | RControl, Z) => Some("Undo"),
        (LControl | RControl, Y) => Some("Redo"),
        (LControl | RControl, S) => Some("Save"),
        (LControl | RControl, F) => Some("Find"),
        (LAlt | RAlt, Tab) => Some("Switch windows"),
        (LAlt | RAlt, F4) => Some("Close the window"),
        _ => None,
    }
}

/// Whether a recorded combination is Esc pressed to stop recording (Esc on its own, with Alt
/// or Shift too; with Ctrl it's a shortcut, as 0.13.28 has it).
pub fn is_cancel(combo: &str) -> bool {
    use device_query::Keycode::*;
    parse_combo(combo).is_some_and(|keys| keys.contains(&Escape) && !keys.iter().any(|k| matches!(k, LControl | RControl)))
}

/// Modifier keys: held with another key, they make a combination; alone they're never one.
fn is_modifier(k: &device_query::Keycode) -> bool {
    use device_query::Keycode::*;
    matches!(k, LControl | RControl | LShift | RShift | LAlt | RAlt | LMeta | RMeta | Command | RCommand | LOption | ROption)
}

/// "LControl+Key1" as keys (None if a name isn't a key).
pub fn parse_combo(combo: &str) -> Option<Vec<device_query::Keycode>> {
    combo.split('+').map(|k| device_query::Keycode::from_str(k.trim()).ok()).collect()
}

/// Whether a combination is a key you type with, pressed on its own (a letter, a digit, Space,
/// Enter…). Since 0.13.22 it's allowed, as in Discord: in Pyr's own message boxes it still
/// types, and anywhere else it goes off (and the settings say so). Function keys, the number
/// pad and Insert/Home/End/Page Up/Page Down work alone without a word.
pub fn needs_modifier(combo: &str) -> bool {
    parse_combo(combo).is_some_and(|keys| types_alone(&keys))
}

/// "Left Ctrl + 1" for "LControl+Key1".
pub fn combo_label(combo: &str) -> String {
    combo
        .split('+')
        .map(|k| match k {
            k if k.starts_with("Key") && k.len() == 4 => k[3..].to_string(),
            k if k.starts_with("Numpad") => format!("Num {}", &k[6..]),
            k => key_label(k),
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

impl ComboWatcher {
    pub fn start(combos: &[String], fire: Arc<dyn Fn(usize) + Send + Sync>, on_recorded: Arc<dyn Fn() + Send + Sync>, typing: Arc<dyn Fn() -> bool + Send + Sync>) -> ComboWatcher {
        let stop = Arc::new(AtomicBool::new(false));
        let combos = Arc::new(Mutex::new(combos.iter().map(|c| parse_combo(c).unwrap_or_default()).collect::<Vec<_>>()));
        let recording = Recording::default();
        let recorded = Arc::new(Mutex::new(None));
        let (st, cs, rec, out) = (stop.clone(), combos.clone(), recording.clone(), recorded.clone());
        let thread = std::thread::Builder::new()
            .name("pyr-sound-keys".into())
            .spawn(move || {
                // (Linux, 0.16.7: X11 asked through x11rb, see `x11keys`; reconnected if the X
                // server goes away, where Xlib ended Pyr.)
                #[cfg(target_os = "linux")]
                let mut state = {
                    let s = x11keys::X11Input::new();
                    if !s.here() {
                        tracing::warn!("the mute shortcut and soundboard keys are unavailable: can't read keyboard state");
                        return;
                    }
                    s
                };
                #[cfg(not(target_os = "linux"))]
                let Some(state) = device_query::DeviceState::checked_new() else {
                    tracing::warn!("the mute shortcut and soundboard keys are unavailable: can't read keyboard state");
                    return;
                };
                #[cfg(windows)]
                win_keys::goes_first();
                let mut was: Vec<device_query::Keycode> = Vec::new();
                let mut every_before = false;
                while !st.load(Ordering::Relaxed) {
                    // (0.16.24) The keys that matter: those of the combinations set, or, for setting
                    // one, every key. With none set, nothing's asked.
                    let every = rec.on.load(Ordering::Relaxed);
                    let matter = if every { Vec::new() } else { keys_of(&cs.lock()) };
                    if !every && matter.is_empty() {
                        (was, every_before) = (Vec::new(), false);
                        std::thread::sleep(RESTS);
                        continue;
                    }
                    #[cfg(target_os = "linux")]
                    let now = state.keys();
                    #[cfg(windows)]
                    let now: Vec<device_query::Keycode> = if every {
                        use device_query::DeviceQuery;
                        state.get_keys()
                    } else {
                        matter.iter().filter(|k| win_keys::pressed(k)).cloned().collect()
                    };
                    #[cfg(not(any(target_os = "linux", windows)))]
                    let now = {
                        use device_query::DeviceQuery;
                        state.get_keys()
                    };
                    // (What's held already as setting one begins, Enter on its button say, isn't it.)
                    if every && !every_before {
                        was = now.clone();
                    }
                    every_before = every;
                    let new: Vec<_> = now.iter().filter(|k| !was.contains(k)).cloned().collect();
                    if !new.is_empty() {
                        if rec.on.load(Ordering::Relaxed) {
                            // The first key that isn't a modifier, with the modifiers held.
                            if let Some(key) = new.iter().find(|k| !is_modifier(k)) {
                                let mut parts: Vec<String> = now.iter().filter(|k| is_modifier(k)).map(|k| k.to_string()).collect();
                                parts.sort();
                                parts.push(key.to_string());
                                *out.lock() = Some(parts.join("+"));
                                rec.take();
                                on_recorded();
                            }
                        } else {
                            let fired = going_off(&cs.lock(), &now, &new, typing());
                            for i in fired {
                                fire(i);
                            }
                        }
                    }
                    was = now;
                    std::thread::sleep(Duration::from_millis(12));
                }
            })
            .ok();
        ComboWatcher { stop, combos, recording, recorded, thread }
    }

    pub fn set_combos(&self, combos: &[String]) {
        *self.combos.lock() = combos.iter().map(|c| parse_combo(c).unwrap_or_default()).collect();
    }

    /// Record the next combination pressed (`take_recorded` gets it).
    pub fn record(&self, on: bool) {
        *self.recorded.lock() = None;
        self.recording.set(on);
    }

    /// Whether one's being recorded, for whoever else hears shortcuts.
    pub fn recording(&self) -> Recording {
        self.recording.clone()
    }

    /// A combination pressed in Pyr's own window (the app says, on Wayland, where nothing else hears
    /// keys there: 0.16.23), taken if one's being recorded. Whether it was.
    pub fn record_here(&self, combo: &str) -> bool {
        let taken = self.recording.take();
        if taken {
            *self.recorded.lock() = Some(combo.to_string());
        }
        taken
    }

    pub fn take_recorded(&self) -> Option<String> {
        self.recorded.lock().take()
    }
}

/// Which of `combos` go off when `now` ("LControl+F9") is pressed in Pyr's own window, on Wayland,
/// where a modifier's left, whichever it was: by [`going_off`]'s rules. (More held is fine, but not
/// one inside a longer one, nor one that types while Pyr's own box has the keys.)
pub fn going_off_here(combos: &[String], now: &str, typing: bool) -> Vec<usize> {
    let parts = |c: &str| -> Option<(Vec<device_query::Keycode>, Vec<device_query::Keycode>)> {
        use device_query::Keycode::*;
        let left = |k| match k {
            RControl => LControl,
            RShift => LShift,
            RAlt => LAlt,
            RMeta => LMeta,
            other => other,
        };
        Some(parse_combo(c)?.into_iter().map(left).partition(is_modifier))
    };
    let Some((held, key)) = parts(now).filter(|(_, key)| !key.is_empty()) else { return Vec::new() };
    let off: Vec<(usize, Vec<device_query::Keycode>)> = combos
        .iter()
        .enumerate()
        .filter_map(|(i, c)| parts(c).filter(|(m, k)| *k == key && m.iter().all(|m| held.contains(m))).map(|(m, _)| (i, m)))
        .collect();
    let inside = |m: &[device_query::Keycode]| off.iter().any(|(_, longer)| longer.len() > m.len() && m.iter().all(|k| longer.contains(k)));
    off.iter().filter(|(i, m)| !inside(m) && !(typing && needs_modifier(&combos[*i]))).map(|(i, _)| *i).collect()
}

impl Drop for ComboWatcher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combos_read_and_say() {
        use device_query::Keycode;
        assert_eq!(parse_combo("LControl+Key1"), Some(vec![Keycode::LControl, Keycode::Key1]));
        assert_eq!(parse_combo("F13"), Some(vec![Keycode::F13]));
        assert_eq!(parse_combo("LControl+Nope"), None);
        assert_eq!(combo_label("LControl+Key1"), "Left Ctrl + 1");
        assert_eq!(combo_label("LAlt+Numpad3"), "Left Alt + Num 3");
        assert_eq!(combo_label("F13"), "F13");
        // Keys you type with, on their own (they type in Pyr's message boxes); others don't.
        for typing in ["A", "Key1", "Space", "Enter", "Slash", "Backspace", "Up"] {
            assert!(needs_modifier(typing), "{typing}");
        }
        for fine in ["F8", "Numpad7", "PageUp", "LControl+A", "LShift+Key1", "RAlt+Space"] {
            assert!(!needs_modifier(fine), "{fine}");
        }
    }

    /// (0.16.23) What Pyr's own window hears on Wayland sets off the shortcuts as X11 would: either
    /// side's modifier, more held or not, the longer one of two, and one that types not while a box of
    /// Pyr's has the keys. And it can be recorded.
    #[test]
    fn a_key_in_pyrs_own_window_on_wayland() {
        let off = |combos: &[&str], now: &str, typing: bool| going_off_here(&combos.iter().map(|c| c.to_string()).collect::<Vec<_>>(), now, typing);
        assert_eq!(off(&["F9", "F10", "", "Nope"], "F9", true), [0]);
        assert_eq!(off(&["F9"], "LControl+F9", false), [0]);
        assert_eq!(off(&["LAlt+M", "RControl+F9"], "LControl+F9", false), [1]);
        assert_eq!(off(&["LAlt+LControl+F9"], "LAlt+LControl+LShift+F9", false), [0]);
        assert!(off(&["LControl+F9"], "F9", false).is_empty() && off(&["F9"], "", false).is_empty());
        assert_eq!(off(&["M", "LControl+M"], "LControl+M", false), [1], "the longer one alone");
        assert_eq!(off(&["M", "LControl+M"], "LShift+M", false), [0]);
        assert!(off(&["M"], "M", true).is_empty(), "it types");
        assert_eq!(off(&["LControl+M"], "LControl+M", true), [0]);
        let w = ComboWatcher { stop: Arc::default(), combos: Arc::default(), recording: Recording::default(), recorded: Arc::default(), thread: None };
        let recording = w.recording();
        assert!(!w.record_here("F9") && w.take_recorded().is_none() && !recording.now(), "nothing's being recorded");
        w.record(true);
        assert!(recording.now());
        assert!(w.record_here("LControl+F9"));
        assert!(recording.now(), "the press recorded sets nothing off either, heard a little later");
        assert!(!w.record_here("F10"), "one, and no more");
        assert_eq!(w.take_recorded().as_deref(), Some("LControl+F9"));
        w.record(true);
        w.record(false);
        std::thread::sleep(SAME_PRESS);
        assert!(!recording.now(), "stopped");
    }

    /// (0.16.23) One press heard two ways (Hyprland passes it on, and X11 has it held) goes off once;
    /// two quick presses, twice, whichever way hears each first.
    #[test]
    fn one_press_heard_two_ways_goes_off_once() {
        use HeardBy::*;
        let (mut l, t) = (LastPress::default(), Instant::now());
        let at = |ms: u64| t + Duration::from_millis(ms);
        assert!(l.is_new(2, Desktop, at(0)));
        assert!(!l.is_new(2, Keys, at(9)) && !l.is_new(2, Window, at(16)));
        assert!(l.is_new(1, Keys, at(20)), "another shortcut");
        assert!(l.is_new(2, Desktop, at(1000)));
        assert!(!l.is_new(2, Keys, at(1150)), "pressed again, X11 first");
        assert!(l.is_new(2, Desktop, at(1158)), "and Hyprland's word on that one");
        assert!(l.is_new(2, Keys, at(1500)), "X11 alone, later");
        assert!(l.is_new(2, Keys, at(1600)), "and again");
    }

    /// 0.13.28's: Copy, Paste and the like are taken (with exactly their modifier); a longer
    /// combination holds a shorter one inside it; a single key types in Pyr's message boxes.
    #[test]
    fn shortcuts_that_work_anywhere_as_0_13_28s() {
        use device_query::Keycode::*;
        for (combo, what) in [
            ("LControl+C", "Copy"),
            ("LControl+X", "Cut"),
            ("RControl+V", "Paste"),
            ("LControl+A", "Select all"),
            ("LControl+Z", "Undo"),
            ("LControl+Y", "Redo"),
            ("LControl+S", "Save"),
            ("LControl+F", "Find"),
            ("LAlt+Tab", "Switch windows"),
            ("LAlt+F4", "Close the window"),
        ] {
            assert_eq!(taken_by_apps(combo), Some(what), "{combo}");
        }
        for free in ["LControl+LShift+V", "LControl+W", "LControl+N", "LControl+Tab", "LShift+Insert", "LControl+Escape", "C", "LAlt+C"] {
            assert_eq!(taken_by_apps(free), None, "{free}");
        }
        assert!(is_cancel("Escape") && is_cancel("LAlt+Escape") && !is_cancel("LControl+Escape") && !is_cancel("M"));
        let combos = vec![vec![LControl, M], vec![LControl, LShift, M], vec![M], vec![F9]];
        // Ctrl + Shift + M: the longer one only (Ctrl + M and M are inside it).
        assert_eq!(going_off(&combos, &[LControl, LShift, M], &[M], false), vec![1]);
        // Ctrl + M: it, not M inside it.
        assert_eq!(going_off(&combos, &[LControl, M], &[M], false), vec![0]);
        // Shift + M (nothing longer going off): M, extra keys or not.
        assert_eq!(going_off(&combos, &[LShift, M], &[M], false), vec![2]);
        // M typed in Pyr's message box: it types; F9 there still goes off.
        assert!(going_off(&combos, &[M], &[M], true).is_empty());
        assert_eq!(going_off(&combos, &[F9], &[F9], true), vec![3]);
        // Keys held from before don't go off again.
        assert!(going_off(&combos, &[LControl, M], &[], false).is_empty());
    }
}
