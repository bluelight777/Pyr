//! (0.16.23) The shortcuts that work anywhere (the soundboard's keys, the mute shortcut and the AFK
//! key: `ComboWatcher`'s) on Hyprland, Omarchy's desktop. Blue, Dec 22: "AFK key on Hyprland", then
//! "Mute shortcut and soundboard keys" there too.
//!
//! On Wayland a program isn't told of the keys pressed in others, so Pyr heard these only while a
//! program that runs through X11 was in front. On Hyprland they go the way push to talk's key does
//! (`wayland::direct`): each is a global shortcut of Pyr's own there, with a bind on its keys that sets
//! it off whatever program's in front and leaves the keys to that program too. They're all asked for on
//! one Wayland connection of Pyr's own, which one thread waits on; Hyprland's config read again, their
//! binds are made again; and they go when Pyr does.
//!
//! What goes off goes by `ComboWatcher`'s rules: not one inside a longer one that goes off with it (M,
//! in Ctrl + M), nor one that types on its own while Pyr's own message box has the keys.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry;
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};

use super::wayland::hypr_proto::hyprland_global_shortcut_v1::{self, HyprlandGlobalShortcutV1};
use super::wayland::hypr_proto::hyprland_global_shortcuts_manager_v1::HyprlandGlobalShortcutsManagerV1;
use super::wayland::direct::{AGAIN, LOOKS, Reach};
use super::wayland::{self, APP_ID, Keys, Note, hyprland};

/// What a shortcut's for, as Hyprland's told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Sound,
    Mute,
    Afk,
}

impl What {
    fn title(self) -> &'static str {
        match self {
            What::Sound => "Soundboard (Pyr)",
            What::Mute => "Mute (Pyr)",
            What::Afk => "AFK (Pyr)",
        }
    }

    /// What it's pressed to do.
    fn does(self) -> &'static str {
        match self {
            What::Sound => "play a sound",
            What::Mute => "mute or unmute",
            What::Afk => "be AFK",
        }
    }
}

/// What's done with what's heard.
pub struct Ears {
    /// One went off: which, by its place in what's wanted ([`Shortcuts::set`]).
    pub fire: Arc<dyn Fn(usize) + Send + Sync>,
    /// Whether Pyr's own message box has the keys now.
    pub typing: Arc<dyn Fn() -> bool + Send + Sync>,
    /// What [`Shortcuts::note`] says changed.
    pub on_change: Arc<dyn Fn() + Send + Sync>,
}

#[derive(Default)]
struct Table {
    /// Each as it's set ("LControl+F9"; an empty one is none) and what it's for.
    wanted: Vec<(String, What)>,
    /// What came of each with Hyprland.
    notes: HashMap<String, Note>,
    /// Those held down now.
    held: Vec<String>,
    /// Hyprland stopped passing them on: why.
    gone: Option<String>,
}

/// Whether a shortcut's held down now, for those who ask without keeping [`Shortcuts`] itself.
#[derive(Clone)]
pub struct Held(Arc<Mutex<Table>>);

impl Held {
    pub fn is(&self, combo: &str) -> bool {
        self.0.lock().held.iter().any(|c| c == combo)
    }
}

enum Cmd {
    /// What's wanted changed.
    Wanted,
    /// Hyprland's config read again: the binds made again.
    Rebind,
    /// All of them let go of, and said when they are.
    LetGo(mpsc::Sender<()>),
}

pub struct Shortcuts {
    tx: mpsc::Sender<Cmd>,
    table: Arc<Mutex<Table>>,
}

impl Shortcuts {
    /// On Hyprland, if it offers its shortcuts (None elsewhere). `profile`: each its own names there.
    pub fn new(profile: Option<&str>, ears: Ears) -> Option<Shortcuts> {
        let ipc = hyprland::Ipc::here()?;
        match Shortcuts::on(Box::new(|| Connection::connect_to_env().map_err(|e| e.to_string())), ipc, base(profile), ears) {
            Ok(s) => Some(s),
            Err(e) => {
                tracing::info!("the shortcuts that work anywhere: Hyprland doesn't pass them on ({e})");
                None
            }
        }
    }

    /// The same on connections given.
    fn on(mut reach: Reach, ipc: hyprland::Ipc, base: String, ears: Ears) -> Result<Shortcuts, String> {
        let line = Line::open(&mut reach)?;
        let (tx, rx) = mpsc::channel();
        let (reload, again) = (ipc.clone(), tx.clone());
        let _ = std::thread::Builder::new().name("pyr-keys-reload".into()).spawn(move || reload.on_reload(|| again.send(Cmd::Rebind).is_ok()));
        let table = Arc::new(Mutex::new(Table::default()));
        let hypr = Hypr { reach, line, state: State::default(), ipc, base, table: table.clone(), slots: Vec::new(), n: 0, looked: Instant::now() };
        std::thread::Builder::new().name("pyr-keys-hypr".into()).spawn(move || hypr.run(rx, ears)).map_err(|e| e.to_string())?;
        Ok(Shortcuts { tx, table })
    }

    /// What's wanted, in the settings' order (an empty combination: none there).
    pub fn set(&self, wanted: Vec<(String, What)>) {
        {
            let mut t = self.table.lock();
            if t.wanted == wanted {
                return;
            }
            t.wanted = wanted;
        }
        let _ = self.tx.send(Cmd::Wanted);
    }

    /// What Hyprland does with one of them, for the settings.
    pub fn note(&self, combo: &str) -> Note {
        let t = self.table.lock();
        match (&t.gone, t.notes.get(combo)) {
            _ if combo.is_empty() => Note::Idle,
            (Some(why), _) => Note::Without(why.clone()),
            (None, Some(n)) => n.clone(),
            (None, None) => Note::Asking,
        }
    }

    pub fn held(&self) -> Held {
        Held(self.table.clone())
    }

    /// Pyr's closing, or the next one's about to open: they're let go of, now. (It's waited for, but
    /// not for long.)
    pub fn let_go(&self) {
        let (tx, done) = mpsc::channel();
        if self.tx.send(Cmd::LetGo(tx)).is_ok() {
            let _ = done.recv_timeout(Duration::from_millis(700));
        }
    }
}

/// How the shortcuts' names start with Hyprland, each profile's its own (as push to talk's).
fn base(profile: Option<&str>) -> String {
    wayland::shortcut_id(profile).replacen("push-to-talk", "key", 1)
}

#[derive(Default)]
struct State {
    /// What went down (true) and came back up since the last look, in order, by its number.
    heard: Vec<(u64, bool)>,
}

impl Dispatch<HyprlandGlobalShortcutV1, u64> for State {
    fn event(state: &mut Self, _: &HyprlandGlobalShortcutV1, event: hyprland_global_shortcut_v1::Event, n: &u64, _: &Connection, _: &QueueHandle<Self>) {
        state.heard.push((*n, matches!(event, hyprland_global_shortcut_v1::Event::Pressed { .. })));
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<HyprlandGlobalShortcutsManagerV1, ()> for State {
    fn event(_: &mut Self, _: &HyprlandGlobalShortcutsManagerV1, _: <HyprlandGlobalShortcutsManagerV1 as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

/// One of them, asked for.
struct Slot {
    combo: String,
    what: What,
    keys: Keys,
    /// Its whole name with Hyprland, and its number here.
    name: String,
    n: u64,
    shortcut: HyprlandGlobalShortcutV1,
    down: bool,
}

/// A connection to Hyprland, and its shortcuts' manager.
struct Line {
    queue: EventQueue<State>,
    manager: HyprlandGlobalShortcutsManagerV1,
    _conn: Connection,
}

impl Line {
    fn open(reach: &mut Reach) -> Result<Line, String> {
        let conn = reach()?;
        let (globals, queue) = registry_queue_init::<State>(&conn).map_err(|e| e.to_string())?;
        let manager = globals.bind(&queue.handle(), 1..=1, ()).map_err(|_| "it doesn't offer its global shortcuts here".to_string())?;
        Ok(Line { queue, manager, _conn: conn })
    }
}

/// Hyprland, for the thread that waits on it.
struct Hypr {
    reach: Reach,
    line: Line,
    state: State,
    ipc: hyprland::Ipc,
    base: String,
    table: Arc<Mutex<Table>>,
    /// The longer combinations first: Hyprland tells of them in the order they're bound.
    slots: Vec<Slot>,
    n: u64,
    /// Their binds were looked for then.
    looked: Instant,
}

impl Hypr {
    /// What's asked, and what Hyprland says, until Pyr's done with it ([`Shortcuts`] dropped: the
    /// shortcuts and their binds go with it).
    fn run(mut self, rx: mpsc::Receiver<Cmd>, ears: Ears) {
        loop {
            loop {
                match rx.try_recv() {
                    Ok(Cmd::Wanted) => self.line_up(),
                    Ok(Cmd::Rebind) => {
                        tracing::info!("the shortcuts that work anywhere: Hyprland read its config again: binding them again");
                        self.bind_all();
                    }
                    Ok(Cmd::LetGo(done)) => {
                        self.table.lock().wanted.clear();
                        self.line_up();
                        let _ = done.send(());
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        for s in std::mem::take(&mut self.slots) {
                            self.let_go(s);
                        }
                        return;
                    }
                }
                (ears.on_change)();
            }
            if let Err(e) = crate::wl::pump(&mut self.line.queue, &mut self.state, 200) {
                // (0.18.0: that was the end of them, till Pyr was opened again. Another Pyr that has
                // the same ones, as there is for a moment after an update, is one way to it: see
                // `wayland`.)
                if !self.back(&e, &rx, &ears) {
                    return;
                }
                continue;
            }
            if self.looked.elapsed() > LOOKS {
                self.looked = Instant::now();
                if self.slots.iter().any(|s| self.ipc.has_bind(&s.name) == Some(false)) {
                    tracing::warn!("the shortcuts that work anywhere: a bind of Hyprland's was gone: binding them again");
                    self.bind_all();
                }
            }
            let heard = std::mem::take(&mut self.state.heard);
            if !heard.is_empty() {
                for i in self.went_off(heard, (ears.typing)()) {
                    (ears.fire)(i);
                }
            }
        }
    }

    /// The connection's gone: another one, and all of them asked for on it, tried every second till
    /// they're had. (False: Pyr's done with them meanwhile.)
    fn back(&mut self, why: &str, rx: &mpsc::Receiver<Cmd>, ears: &Ears) -> bool {
        tracing::warn!("the shortcuts that work anywhere: Hyprland's went away ({why}): asking again every second");
        {
            let mut t = self.table.lock();
            t.gone = Some(format!("Hyprland's shortcuts went away ({why})"));
            t.held.clear();
        }
        (ears.on_change)();
        loop {
            match rx.recv_timeout(AGAIN) {
                Err(mpsc::RecvTimeoutError::Disconnected) => return false,
                Ok(Cmd::LetGo(done)) => {
                    self.table.lock().wanted.clear();
                    let _ = done.send(());
                    continue;
                }
                // (What's wanted by then is what's asked for, once there's somebody to ask.)
                Ok(_) => continue,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            let Ok(line) = Line::open(&mut self.reach) else { continue };
            // (The old ones went with the old connection. Their binds are there yet, and do for the
            // new ones.)
            (self.line, self.state) = (line, State::default());
            self.slots.clear();
            self.line_up();
            if crate::wl::pump(&mut self.line.queue, &mut self.state, 0).is_ok() {
                break;
            }
        }
        tracing::info!("the shortcuts that work anywhere: Hyprland passes them on again");
        self.table.lock().gone = None;
        (ears.on_change)();
        true
    }

    fn bind_all(&mut self) {
        let notes: Vec<_> = self.slots.iter().map(|s| (s.combo.clone(), self.bind(s))).collect();
        self.table.lock().notes.extend(notes);
    }

    /// What's asked of Hyprland, brought into line with what's wanted.
    fn line_up(&mut self) {
        let wanted: Vec<(String, What)> = self.table.lock().wanted.iter().filter(|(c, _)| !c.is_empty()).cloned().collect();
        let (kept, gone): (Vec<Slot>, Vec<Slot>) = std::mem::take(&mut self.slots).into_iter().partition(|s| wanted.iter().any(|(c, w)| *c == s.combo && *w == s.what));
        self.slots = kept;
        for s in gone {
            self.let_go(s);
        }
        let mut longest_first = wanted.clone();
        longest_first.sort_by_key(|(c, _)| Reverse(c.matches('+').count()));
        for (combo, what) in longest_first {
            if !self.slots.iter().any(|s| s.combo == combo) {
                let note = self.ask(&combo, what);
                self.table.lock().notes.insert(combo, note);
            }
        }
        self.slots.sort_by_key(|s| Reverse(s.keys.mods.len()));
        let mut t = self.table.lock();
        t.notes.retain(|c, _| wanted.iter().any(|(w, _)| w == c));
        t.held.retain(|c| self.slots.iter().any(|s| s.combo == *c));
    }

    /// One more asked for, and its keys bound to it.
    fn ask(&mut self, combo: &str, what: What) -> Note {
        let Some(keys) = wayland::hypr_combo(combo) else {
            return Note::Without(format!("Hyprland has no name for {}", super::combo_label(combo)));
        };
        // (Left Ctrl and right are one to Hyprland.)
        if let Some(s) = self.slots.iter().find(|s| s.keys == keys) {
            return Note::Without(format!("Hyprland can't tell it from {}", super::combo_label(&s.combo)));
        }
        self.n += 1;
        let id = format!("{}-{}", self.base, wayland::key_slug(&keys.to_string()));
        let shortcut = self.line.manager.register_shortcut(id.clone(), APP_ID.into(), what.title().into(), format!("Press {keys} to {} in Pyr", what.does()), &self.line.queue.handle(), self.n);
        if let Err(e) = self.line.queue.roundtrip(&mut self.state) {
            return Note::Without(format!("Hyprland didn't take Pyr's shortcut ({e})"));
        }
        let slot = Slot { combo: combo.to_string(), what, keys, name: format!("{APP_ID}:{id}"), n: self.n, shortcut, down: false };
        let note = self.bind(&slot);
        self.slots.push(slot);
        note
    }

    fn bind(&self, s: &Slot) -> Note {
        match wayland::bind(&self.ipc, &s.keys, &s.name, s.what.does(), true) {
            Ok(_) => Note::Hyprland(s.keys.to_string()),
            Err(why) => Note::Without(format!("Hyprland wouldn't bind {}: {why}", s.keys)),
        }
    }

    /// One gone, and its bind (where it's Lua's: another Hyprland says it knows no such request, and
    /// its bind does nothing without its shortcut).
    fn let_go(&mut self, s: Slot) {
        let _ = self.ipc.request(&wayland::lua_unbind(&s.name));
        s.shortcut.destroy();
        let _ = self.line.queue.flush();
    }

    /// Which go off by what's `heard`, by their places in what's wanted.
    fn went_off(&mut self, heard: Vec<(u64, bool)>, typing: bool) -> Vec<usize> {
        let mut pressed = Vec::new();
        for (n, down) in heard {
            let Some(i) = self.slots.iter().position(|s| s.n == n) else { continue };
            if down && !self.slots[i].down {
                pressed.push(i);
            }
            self.slots[i].down = down;
        }
        // (All of a key press's come at once. One let go already was still down with the others.)
        let down: Vec<&Keys> = (0..self.slots.len()).filter(|i| self.slots[*i].down || pressed.contains(i)).map(|i| &self.slots[i].keys).collect();
        let goes = |s: &Slot| !down.iter().any(|d| d.holds(&s.keys)) && !(typing && super::needs_modifier(&s.combo));
        let mut t = self.table.lock();
        t.held = self.slots.iter().filter(|s| s.down).map(|s| s.combo.clone()).collect();
        pressed.iter().map(|i| &self.slots[*i]).filter(|s| goes(s)).filter_map(|s| t.wanted.iter().position(|(c, _)| *c == s.combo)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::stand_in::{Do, hyprland as stand_in_hyprland, until, wayland as stand_in_wayland};
    use super::*;
    use std::os::unix::net::UnixStream;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// Pyr's shortcuts with a stand-in Hyprland, and what's gone off.
    struct Desk {
        s: Shortcuts,
        asked: Arc<Mutex<Vec<String>>>,
        press: mpsc::Sender<Do>,
        binds: super::super::stand_in::Binds,
        off: Arc<Mutex<Vec<usize>>>,
        typing: Arc<AtomicBool>,
    }

    fn desk() -> Desk {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let (asked, press) = stand_in_wayland(theirs);
        let (ipc, _, binds) = stand_in_hyprland(true);
        let (off, typing) = (Arc::new(Mutex::new(Vec::new())), Arc::new(AtomicBool::new(false)));
        let (o, t) = (off.clone(), typing.clone());
        let ears = Ears { fire: Arc::new(move |i| o.lock().push(i)), typing: Arc::new(move || t.load(Ordering::Relaxed)), on_change: Arc::new(|| {}) };
        let mut ours = Some(ours);
        let reach = move || ours.take().ok_or("that was the one".to_string()).map(|s| Connection::from_socket(s).unwrap());
        let s = Shortcuts::on(Box::new(reach), ipc, base(None), ears).expect("the stand-in offers them");
        Desk { s, asked, press, binds, off, typing }
    }

    /// (0.18.0) Somebody else has one of them (the Pyr an update came from, for a moment), and
    /// Hyprland ends the connection of whoever asks: they're asked for again till they're had, all of
    /// them; and they go off by what Hyprland says on the new one.
    #[test]
    fn theyre_asked_for_again_till_theyre_had() {
        use super::super::stand_in::{End, wayland_where};
        use What::*;
        let taken = Arc::new(Mutex::new(vec!["pyr:pyr-key-code75".to_string()]));
        let (ipc, _, binds) = stand_in_hyprland(true);
        let off = Arc::new(Mutex::new(Vec::new()));
        let o = off.clone();
        let ears = Ears { fire: Arc::new(move |i| o.lock().push(i)), typing: Arc::new(|| false), on_change: Arc::new(|| {}) };
        let ends: Arc<Mutex<Vec<End>>> = Arc::default();
        let (e, t) = (ends.clone(), taken.clone());
        let reach = move || {
            let (ours, theirs) = UnixStream::pair().unwrap();
            e.lock().push(wayland_where(theirs, t.clone()));
            Ok(Connection::from_socket(ours).unwrap())
        };
        let s = Shortcuts::on(Box::new(reach), ipc, base(None), ears).unwrap();
        s.set(wanted(&[("F13", Mute), ("F9", Afk)]));
        assert!(until(&|| matches!(s.note("F9"), Note::Without(_)) && ends.lock().len() >= 2), "{:?}", s.note("F9"));
        taken.lock().clear();
        assert!(until(&|| s.note("F9") == Note::Hyprland("code:75".into()) && s.note("F13") == Note::Hyprland("code:191".into())), "{:?}", s.note("F9"));
        let last = ends.lock().last().unwrap().1.clone();
        last.send(Do::PressOf(vec!["pyr:pyr-key-code75".into()])).unwrap();
        assert!(until(&|| *off.lock() == [1]), "{:?}", off.lock());
        assert_eq!(binds.lock().len(), 2);
        s.let_go();
        assert!(binds.lock().is_empty());
    }

    impl Desk {
        /// Keys pressed together, or let go: the shortcuts Hyprland tells of, at once.
        fn press(&self, names: &[&str], down: bool) {
            let names = names.iter().map(|n| format!("pyr:pyr-key-{n}")).collect();
            self.press.send(if down { Do::PressOf(names) } else { Do::LetGoOf(names) }).unwrap();
        }
        fn bound(&self) -> Vec<(String, String)> {
            let mut b = self.binds.lock().clone();
            b.sort();
            b
        }
    }

    fn wanted(w: &[(&str, What)]) -> Vec<(String, What)> {
        w.iter().map(|(c, what)| (c.to_string(), *what)).collect()
    }

    fn bind_of(keys: &str, does: &str, slug: &str) -> (String, String) {
        (keys.to_string(), format!("Pyr: {does} (pyr:pyr-key-{slug})"))
    }

    /// Each asked of Hyprland, and its keys bound to it; pressed, it goes off once by its place in
    /// what's wanted (not as it comes back up); what's wanted changed, only what changed is asked
    /// again; Pyr gone, so are they.
    #[test]
    fn they_go_off_from_hyprland() {
        use What::*;
        let d = desk();
        assert_eq!((d.s.note(""), d.s.note("F9")), (Note::Idle, Note::Asking));
        d.s.set(wanted(&[("LControl+Key1", Sound), ("F13", Sound), ("LAlt+M", Mute), ("", Afk)]));
        assert!(until(&|| d.s.note("F13") == Note::Hyprland("code:191".into())), "{:?}", d.s.note("F13"));
        let made = [bind_of("ALT + code:58", "mute or unmute", "altcode58"), bind_of("CTRL + code:10", "play a sound", "ctrlcode10"), bind_of("code:191", "play a sound", "code191")];
        assert_eq!(d.bound(), made);
        assert!(d.asked.lock().iter().any(|h| h == "register pyr:pyr-key-altcode58 (Mute (Pyr); Press ALT + code:58 to mute or unmute in Pyr)"), "{:?}", d.asked.lock());
        let held = d.s.held();
        for (slug, combo, i) in [("ctrlcode10", "LControl+Key1", 0), ("code191", "F13", 1), ("altcode58", "LAlt+M", 2)] {
            d.press(&[slug], true);
            assert!(until(&|| held.is(combo)), "{combo} held");
            d.press(&[slug], false);
            assert!(until(&|| !held.is(combo)), "{combo} let go");
            assert_eq!(std::mem::take(&mut *d.off.lock()), [i], "{combo}, once");
        }
        // One taken away, one more: the rest aren't asked again.
        let asked = d.asked.lock().len();
        d.s.set(wanted(&[("F13", Sound), ("LAlt+M", Mute), ("F9", Afk)]));
        assert!(until(&|| d.s.note("F9") == Note::Hyprland("code:75".into())));
        assert_eq!(d.bound(), [bind_of("ALT + code:58", "mute or unmute", "altcode58"), bind_of("code:191", "play a sound", "code191"), bind_of("code:75", "be AFK", "code75")]);
        let since = d.asked.lock()[asked..].to_vec();
        assert_eq!(since.len(), 2, "one gone, one more: {since:?}");
        assert!(since[0].starts_with("destroy ") && since[1].starts_with("register pyr:pyr-key-code75 (AFK (Pyr); Press code:75 to be AFK in Pyr)"), "{since:?}");
        d.press(&["code75"], true);
        assert!(until(&|| *d.off.lock() == [2]), "{:?}", d.off.lock());
        // Those Hyprland can't pass on say why.
        d.s.set(wanted(&[("LControl+F9", Sound), ("RControl+F9", Mute), ("", Afk)]));
        assert!(until(&|| matches!(d.s.note("RControl+F9"), Note::Without(_))));
        assert_eq!(d.s.note("RControl+F9"), Note::Without("Hyprland can't tell it from Left Ctrl + F9".into()));
        assert!(!held.is("F9"), "gone, it isn't held");
        drop(d.s);
        assert!(until(&|| d.binds.lock().is_empty()), "Pyr closed: {:?}", d.binds.lock());
    }

    /// By the rules everywhere else: M with Ctrl + M on something too is Ctrl + M alone, whichever
    /// Hyprland tells of first; M typed in Pyr's own message box types, and F9 there goes off.
    #[test]
    fn one_inside_a_longer_one_and_one_being_typed_dont() {
        use What::*;
        let d = desk();
        d.s.set(wanted(&[("M", Sound), ("F9", Sound), ("LControl+M", Mute), ("LControl+LShift+M", Afk)]));
        assert!(until(&|| d.s.note("M") == Note::Hyprland("code:58".into())));
        let all = ["code58", "ctrlcode58", "ctrlshiftcode58", "code75"];
        let go = |names: &[&str], off: &[usize]| {
            d.press(names, true);
            // (F13's not one of them: heard after, all before it have been.)
            assert!(until(&|| d.off.lock().len() >= off.len()), "{names:?}: {:?}", d.off.lock());
            d.press(&all, false);
            std::thread::sleep(std::time::Duration::from_millis(60));
            assert_eq!(std::mem::take(&mut *d.off.lock()), off, "{names:?}");
        };
        go(&["code58"], &[0]);
        go(&["code58", "ctrlcode58"], &[2]);
        go(&["ctrlcode58", "code58"], &[2]);
        go(&["ctrlshiftcode58", "code58"], &[3]);
        d.typing.store(true, Ordering::Relaxed);
        go(&["code58"], &[]);
        go(&["code75"], &[1]);
        go(&["ctrlcode58", "code58"], &[2]);
    }
}
