//! (0.16.23) A key or a click anywhere on Hyprland, to end AFK (`afk`). Blue: "when you come back,
//! pressing any key or mouseclick would take you out of AFK"; and, Dec 22: "AFK key on Hyprland".
//!
//! On Wayland a program isn't told of the keys pressed in others. What a compositor does tell is that
//! nobody has touched anything for a while, and then that someone has (ext-idle-notify, what screen
//! lockers go by): asked with a tenth of a second for a while ([`QUIET`]), each thing touched after a
//! pause is heard by itself. Whether that was only the mouse being moved (a nudged desk, which
//! doesn't end AFK) Hyprland says too: where the pointer is before and after. And whether the PC was
//! being locked, on the way out.
//!
//! Told apart no further: a turn of the wheel counts as a press here, and so does moving the mouse in
//! a game of Wayland's own that holds the pointer in place. (In one that runs through X11, as most
//! do, the keys are read from X11 as before, and this stays out of it.)

use std::time::{Duration, Instant};

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};
use wayland_protocols::ext::idle_notify::v1::client::ext_idle_notification_v1::{self, ExtIdleNotificationV1};
use wayland_protocols::ext::idle_notify::v1::client::ext_idle_notifier_v1::ExtIdleNotifierV1;

use super::wayland::hyprland;

/// Nothing touched for this long (milliseconds), and the next thing touched is heard by itself.
const QUIET: u32 = 100;
/// How long after something's touched the pointer's looked for again: a mouse being moved has moved
/// it by then.
const SETTLES: Duration = Duration::from_millis(40);
/// Nothing counts for this long after the AFK key's let go, or the screen locks: the keys that did it
/// are being let go.
const LETS_GO: Duration = Duration::from_secs(1);
/// For this long after AFK's set, a press may be the PC being locked on the way out...
const LEAVING: Duration = Duration::from_secs(10);
/// ...so it waits this long for that, before it counts.
const LOCKS: Duration = Duration::from_secs(3);
/// How often it looks meanwhile.
const LOOKS: Duration = Duration::from_millis(100);

/// What the desktop says when it's asked.
trait Desk {
    /// Where the pointer is (None: it doesn't say).
    fn pointer(&self) -> Option<(i32, i32)>;
    /// Whether the screen's locked (None: it doesn't say).
    fn locked(&self) -> Option<bool>;
    /// Whether the window in front runs through X11.
    fn x11_in_front(&self) -> bool;
}

impl Desk for hyprland::Ipc {
    fn pointer(&self) -> Option<(i32, i32)> {
        let said = self.request("cursorpos").ok()?;
        let (x, y) = said.trim().split_once(',')?;
        Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
    }

    fn locked(&self) -> Option<bool> {
        self.request("locked").ok()?.trim().parse().ok()
    }

    fn x11_in_front(&self) -> bool {
        self.request("j/activewindow").is_ok_and(|w| x11_window(&w))
    }
}

/// Whether Hyprland's word on a window (`j/activewindow`) says it runs through X11.
fn x11_window(json: &str) -> bool {
    json.split("\"xwayland\"").nth(1).is_some_and(|rest| rest.trim_start_matches([':', ' ']).starts_with("true"))
}

/// What the compositor's clock told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Told {
    Quiet,
    Touched,
}

/// How it was when it last went quiet.
#[derive(Clone, Copy)]
struct Still {
    pointer: Option<(i32, i32)>,
    locked: Option<bool>,
}

/// What's known of the AFK going on, for [`Sense::step`].
#[derive(Clone, Copy, Default)]
pub struct Going {
    /// When it was set here (None: on another PC of mine).
    pub went: Option<Instant>,
    /// The AFK key's still held.
    pub key_held: bool,
    /// The keys and buttons X11's programs get are read too (`x11keys`).
    pub x11_heard: bool,
}

/// What's made of what's told.
#[derive(Default)]
struct Sense {
    still: Option<Still>,
    /// Something was touched, then.
    touched: Option<Instant>,
    /// Nothing counts until then.
    deaf: Option<Instant>,
    /// A press that may be the PC being locked: when that's looked at next, and when it's decided.
    leaving: Option<(Instant, Instant)>,
}

impl Sense {
    /// Whether a key or a button was pressed, by what's been `told` since the last step.
    fn step(&mut self, told: &[Told], now: Instant, going: Going, desk: &impl Desk) -> bool {
        for t in told {
            match t {
                Told::Quiet => self.still = Some(Still { pointer: desk.pointer(), locked: desk.locked() }),
                Told::Touched => self.touched = self.touched.or(Some(now)),
            }
        }
        if going.key_held {
            self.deaf = self.deaf.max(Some(now + LETS_GO));
        }
        if self.deaf.max(going.went.map(|w| w + LETS_GO)).is_some_and(|d| now < d) {
            self.touched = None;
            return false;
        }
        if let Some((look, until)) = self.leaving {
            if now >= look {
                self.leaving = Some((now + LOOKS, until));
                if desk.locked() == Some(true) {
                    return self.was_locking(now);
                }
            }
            if now >= until {
                self.leaving = None;
                self.touched = None;
                return true;
            }
            return false;
        }
        if self.touched.is_none_or(|t| now < t + SETTLES) {
            return false;
        }
        self.touched = None;
        let Some(still) = self.still else { return false };
        // (The mouse moved. Nothing else is told till it's still again.)
        if still.pointer.zip(desk.pointer()).is_some_and(|(a, b)| a != b) {
            return false;
        }
        match desk.locked() {
            Some(true) if still.locked == Some(false) => self.was_locking(now),
            Some(true) => true,
            _ if going.x11_heard && desk.x11_in_front() => false,
            Some(false) if going.went.is_some_and(|w| now < w + LEAVING) => {
                self.leaving = Some((now + LOOKS, now + LOCKS));
                false
            }
            _ => true,
        }
    }

    /// It was the PC being locked: the next press is me back.
    fn was_locking(&mut self, now: Instant) -> bool {
        self.leaving = None;
        self.touched = None;
        self.deaf = Some(now + LETS_GO);
        false
    }
}

#[derive(Default)]
struct State {
    told: Vec<Told>,
}

/// Hears a key or a click anywhere, while there's an AFK to end.
pub struct Presses {
    queue: EventQueue<State>,
    state: State,
    sense: Sense,
    ipc: hyprland::Ipc,
    _clock: ExtIdleNotificationV1,
}

impl Presses {
    /// On Hyprland, where it tells (None elsewhere).
    pub fn here() -> Option<Presses> {
        let ipc = hyprland::Ipc::here()?;
        let conn = Connection::connect_to_env().map_err(|e| e.to_string());
        match conn.and_then(|c| Presses::on(&c, ipc)) {
            Ok(p) => Some(p),
            Err(e) => {
                tracing::info!("AFK: Hyprland doesn't tell of a press in its programs ({e})");
                None
            }
        }
    }

    fn on(conn: &Connection, ipc: hyprland::Ipc) -> Result<Presses, String> {
        let (globals, queue) = registry_queue_init::<State>(conn).map_err(|e| e.to_string())?;
        let qh = queue.handle();
        let clock: ExtIdleNotifierV1 = globals.bind(&qh, 1..=2, ()).map_err(|e| format!("ext-idle-notify: {e}"))?;
        let seat: wl_seat::WlSeat = globals.bind(&qh, 1..=1, ()).map_err(|e| format!("a seat: {e}"))?;
        // (Version 2 has one that goes by what's touched alone, whatever keeps the screen awake: a
        // film playing, say.)
        let clock = if clock.version() >= 2 { clock.get_input_idle_notification(QUIET, &seat, &qh, ()) } else { clock.get_idle_notification(QUIET, &seat, &qh, ()) };
        conn.flush().map_err(|e| e.to_string())?;
        Ok(Presses { queue, state: State::default(), sense: Sense::default(), ipc, _clock: clock })
    }

    /// Whether a key or a button was pressed since the last look (an error: it stopped telling).
    pub fn pressed(&mut self, going: Going) -> Result<bool, String> {
        crate::wl::pump(&mut self.queue, &mut self.state, 0)?;
        let told = std::mem::take(&mut self.state.told);
        Ok(self.sense.step(&told, Instant::now(), going, &self.ipc))
    }
}

impl Dispatch<ExtIdleNotificationV1, ()> for State {
    fn event(state: &mut Self, _: &ExtIdleNotificationV1, event: ext_idle_notification_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            ext_idle_notification_v1::Event::Idled => state.told.push(Told::Quiet),
            ext_idle_notification_v1::Event::Resumed => state.told.push(Told::Touched),
            _ => {}
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ExtIdleNotifierV1, ()> for State {
    fn event(_: &mut Self, _: &ExtIdleNotifierV1, _: <ExtIdleNotifierV1 as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(_: &mut Self, _: &wl_seat::WlSeat, _: wl_seat::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// A desktop that says what the test sets.
    struct Desktop {
        pointer: Cell<Option<(i32, i32)>>,
        locked: Cell<Option<bool>>,
        x11: Cell<bool>,
    }

    impl Desk for Desktop {
        fn pointer(&self) -> Option<(i32, i32)> {
            self.pointer.get()
        }
        fn locked(&self) -> Option<bool> {
            self.locked.get()
        }
        fn x11_in_front(&self) -> bool {
            self.x11.get()
        }
    }

    /// AFK going on, looked at every 8 ms as `afk` does: what's told, and when, in milliseconds since
    /// it was set.
    struct Run {
        sense: Sense,
        desk: Desktop,
        going: Going,
        t0: Instant,
        at: u64,
    }

    impl Run {
        fn new() -> Run {
            let t0 = Instant::now();
            Run { sense: Sense::default(), desk: Desktop { pointer: Cell::new(Some((640, 360))), locked: Cell::new(Some(false)), x11: Cell::new(false) }, going: Going { went: Some(t0), key_held: false, x11_heard: true }, t0, at: 0 }
        }
        /// On to `ms`, `told` this then: whether a press was heard on the way, and when.
        fn to(&mut self, ms: u64, told: &[Told]) -> Option<u64> {
            while self.at + 8 < ms {
                self.at += 8;
                if self.sense.step(&[], self.t0 + Duration::from_millis(self.at), self.going, &self.desk) {
                    return Some(self.at);
                }
            }
            self.at = ms;
            self.sense.step(told, self.t0 + Duration::from_millis(ms), self.going, &self.desk).then_some(ms)
        }
    }

    use Told::{Quiet, Touched};

    /// The key that set it let go isn't me back, however long it was held; the next key is, at once
    /// once I've been gone a while.
    #[test]
    fn a_key_after_a_while_is_me_back_and_the_afk_keys_own_isnt() {
        let mut r = Run::new();
        r.going.key_held = true;
        assert_eq!(r.to(105, &[Quiet]), None, "held");
        assert_eq!(r.to(2300, &[]), None);
        r.going.key_held = false;
        assert_eq!(r.to(2310, &[Touched]), None, "let go");
        assert_eq!(r.to(2415, &[Quiet]), None);
        assert_eq!(r.to(60_000, &[Touched]), None);
        let back = r.to(60_200, &[]).expect("a key: back");
        assert!((60_040..60_060).contains(&back), "{back}");
        // Let go and pressed quickly (never quiet while held).
        let mut r = Run::new();
        assert_eq!(r.to(180, &[Quiet]), None);
        assert_eq!(r.to(900, &[Touched]), None, "Ctrl of Ctrl + F9 let go last");
        assert_eq!(r.to(1005, &[Quiet]), None);
        assert_eq!(r.to(30_000, &[]), None, "nothing touched, nothing heard");
    }

    /// The mouse moved doesn't end it (a nudged desk); a click after it does.
    #[test]
    fn a_moved_mouse_isnt_a_press() {
        let mut r = Run::new();
        assert_eq!(r.to(300, &[Quiet]), None);
        for i in 0..20u64 {
            let t = 20_000 + i * 500;
            assert_eq!(r.to(t, &[Touched]), None);
            r.desk.pointer.set(Some((640 + i as i32 + 1, 360)));
            assert_eq!(r.to(t + 200, &[Quiet]), None, "nudge {i}");
        }
        assert_eq!(r.to(40_000, &[Touched]), None);
        assert!(r.to(40_100, &[]).is_some(), "a click, the mouse still");
        // Where the desktop won't say where the pointer is, whatever's touched is me back.
        let mut r = Run::new();
        r.desk.pointer.set(None);
        r.to(1500, &[Quiet]);
        r.to(20_000, &[Touched]);
        assert!(r.to(20_100, &[]).is_some());
    }

    /// With an X11 program in front its keys are read from X11: a game's locked pointer, moved, isn't
    /// taken for a press here. On the lock screen over it, a key is.
    #[test]
    fn an_x11_programs_keys_are_x11s() {
        let mut r = Run::new();
        r.desk.x11.set(true);
        r.to(1500, &[Quiet]);
        r.to(20_000, &[Touched]);
        assert_eq!(r.to(20_200, &[Quiet]), None);
        r.going.x11_heard = false;
        r.to(21_000, &[Touched]);
        assert!(r.to(21_100, &[]).is_some(), "X11 not read: heard here");
        let mut r = Run::new();
        r.desk.x11.set(true);
        r.desk.locked.set(Some(true));
        r.to(20_000, &[Quiet]);
        r.to(30_000, &[Touched]);
        assert!(r.to(30_100, &[]).is_some());
        assert!(x11_window(r#"{"class": "steam_app_1", "xwayland": true, "pinned": false}"#));
        assert!(!x11_window(r#"{"class": "foot", "xwayland": false, "pinned": true}"#));
        assert!(!x11_window("{}"));
    }

    /// The PC locked on the way out (Super + Ctrl + L and the like) keeps me AFK: whether the lock
    /// comes after the keys, while they're still held, or right after the AFK key; then a key at the
    /// lock screen is me back. A key that locks nothing is me back, a little later.
    #[test]
    fn locking_the_pc_on_the_way_out_isnt_coming_back() {
        // The keys at 2.0 s, the lock at 2.6 s, the keys let go before it.
        let mut r = Run::new();
        assert_eq!(r.to(300, &[Quiet]), None);
        assert_eq!(r.to(2000, &[Touched]), None);
        assert_eq!(r.to(2300, &[Quiet]), None);
        r.at = 2600;
        r.desk.locked.set(Some(true));
        assert_eq!(r.to(2800, &[]), None);
        assert_eq!(r.to(3000, &[Touched]), None, "one of them let go late");
        assert_eq!(r.to(600_000, &[Quiet]), None);
        assert_eq!(r.to(700_000, &[Touched]), None);
        assert!(r.to(700_100, &[]).is_some(), "a key at the lock screen");
        // Within the first second, the keys held till it's locked.
        let mut r = Run::new();
        assert_eq!(r.to(300, &[Quiet]), None);
        assert_eq!(r.to(700, &[Touched]), None);
        assert_eq!(r.to(800, &[Quiet]), None);
        r.at = 1100;
        r.desk.locked.set(Some(true));
        assert_eq!(r.to(1300, &[Touched]), None);
        assert_eq!(r.to(1400, &[Quiet]), None);
        assert_eq!(r.to(1600, &[Touched]), None);
        assert_eq!(r.to(9000, &[Quiet]), None);
        r.to(9500, &[Touched]);
        assert!(r.to(9600, &[]).is_some(), "locked already: at once");
        // Nothing locked: back, three seconds after the key.
        let mut r = Run::new();
        assert_eq!(r.to(300, &[Quiet]), None);
        assert_eq!(r.to(3000, &[Touched]), None);
        let back = r.to(9000, &[]).expect("back");
        assert!((6000..6100).contains(&back), "{back}");
        // A Hyprland that doesn't say whether it's locked: at once.
        let mut r = Run::new();
        r.desk.locked.set(None);
        assert_eq!(r.to(300, &[Quiet]), None);
        assert_eq!(r.to(3000, &[Touched]), None);
        assert!(r.to(3100, &[]).is_some());
    }
}
