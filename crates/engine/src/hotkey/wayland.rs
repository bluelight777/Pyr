//! Push to talk on Wayland (Linux). Blue, Nov 20 2026: "The push to talk keys don't really work
//! on my friends version of linux, Omarchy." Omarchy is Hyprland, a Wayland desktop. On Wayland a
//! program only sees keys while its own window has them, and the way `PttWatcher` reads keys (X11)
//! sees them only while an X11 program has them (a game through Proton, say): in Pyr's own window
//! and in every Wayland program, push to talk never went down. So on Wayland:
//!
//! - Pyr asks the desktop for a global shortcut, "Push to talk (Pyr)" (the XDG GlobalShortcuts
//!   portal), and hears it go down and come back up. KDE and GNOME ask you which key (Pyr suggests
//!   yours). Hyprland's portal only takes keys from Hyprland's binds, so there Pyr adds the bind
//!   itself while push to talk's on (`hyprctl keyword`): one that leaves the key to your game too
//!   (`n`), whatever else is held (`i`, Shift to run, say) and even when a game asks for every key
//!   (`p`). Hyprland forgets binds made that way when its config's read again, so then Pyr makes
//!   it again; and takes it away when push to talk's off or Pyr closes.
//! - In Pyr's own window the key works anyway: the app says when it's held (`PttWatcher::window`).
//!
//! (0.16.19) Blue, Dec 9: "Push to talk on Omarchy doesn't work when not focused on Pyr, allow push
//! to talk to work no matter what as long as Pyr is running in the background." Hyprland reads its
//! config as Lua now (from 0.55; 0.57 reads nothing else), and its `hyprctl keyword` "will not work
//! if your config provider is lua (refer to eval)": the bind was never made. So on Hyprland:
//!
//! - Pyr asks Hyprland for the shortcut itself (`direct`: its hyprland-global-shortcuts-v1
//!   protocol, the one its portal uses, on a Wayland connection of Pyr's own), with no portal in
//!   between, and hears it go down and up from Hyprland. One for each key (`pyr:<id>-<key>`), so a
//!   bind left on a key that's no longer push to talk's sets nothing off.
//! - The bind (`bind`): through `keyword` where the config is Hyprland's own language, else Lua
//!   (`hyprctl eval`, `hl.bind(<key>, hl.dsp.global(<name>), { non_consuming = true, ... })`), and
//!   either way looked for in Hyprland's list of binds before it's taken as made.
//! - The portal stays for KDE and GNOME, and for a Hyprland that doesn't offer its own.
//!
//! (0.16.23) The AFK key, the mute shortcut and the soundboard's keys go the same way (`anywhere`), and
//! all of it's tried on Hyprland itself since (0.57.2, headless). Its list of binds says nothing of
//! the shortcut a Lua bind is for, so push to talk's bind was made three times over whenever it was
//! turned on, and the settings said Hyprland wouldn't bind it, though it did. So a Lua bind now has
//! its shortcut's name in its description, which the list does say, and is kept by that name in a
//! table of Pyr's own there (`pyr_binds`): never two for one shortcut, and gone when the key changes
//! or Pyr closes.
//!
//! (0.17.2) Blue, Dec 26: "can you find any complication that is preventing him from being able to successfully use push to talk every time?" (That was Windows, `win_keys::Keeper`; these are
//! what was found here on the way.) Once Hyprland's connection was gone, for whatever reason, push to talk was over till Pyr was opened again: it's asked for again every second now, till it's
//! had. And the bind can go with nobody told of it (a script's `unbind`; the Pyr an update came from takes the one of that name away as it closes, where the new one had found it there and
//! left it): so it's looked for every 15 seconds, and the old Pyr lets go of it before the new one opens. (Tried on Hyprland 0.57.2: it lets two programs have a shortcut of the same name,
//! though its protocol has an error for that, which ends the connection.)

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use parking_lot::Mutex;

/// (0.16.19) Hyprland's global shortcuts protocol (hyprland-global-shortcuts-v1.xml, beside this),
/// as Rust: what `direct` asks Hyprland with.
#[allow(dead_code, non_camel_case_types, unused_unsafe, unused_variables, non_upper_case_globals, non_snake_case, unused_imports, missing_docs, clippy::all)]
pub mod hypr_proto {
    use wayland_client;
    use wayland_client::protocol::*;
    pub mod __interfaces {
        use wayland_client::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("src/hotkey/hyprland-global-shortcuts-v1.xml");
    }
    use self::__interfaces::*;
    wayland_scanner::generate_client_code!("src/hotkey/hyprland-global-shortcuts-v1.xml");
}

/// Whether this is a Wayland desktop.
pub fn is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var("XDG_SESSION_TYPE").is_ok_and(|t| t.eq_ignore_ascii_case("wayland"))
}

/// The shortcut's id with the desktop: Pyr's own (Hyprland names it `<app id>:<id>`, and two
/// programs asking for the same name end Hyprland's portal), and each profile's its own.
pub fn shortcut_id(profile: Option<&str>) -> String {
    match profile.map(|p| p.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect::<String>()).filter(|p| !p.is_empty()) {
        Some(p) => format!("pyr-push-to-talk-{p}"),
        None => "pyr-push-to-talk".into(),
    }
}

/// What the desktop does with push to talk, for the settings to say.
#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    /// Push to talk's off: not asked.
    Idle,
    /// Asking the desktop.
    Asking,
    /// The desktop has the shortcut (KDE, GNOME): what it says sets it off, if it says.
    Desktop(String),
    /// Hyprland: bound by Pyr, to this key (Hyprland's name for it).
    Hyprland(String),
    /// No shortcut from the desktop: why.
    Without(String),
}

struct Inner {
    /// The key (Pyr's name for it) while push to talk's on.
    want: Option<String>,
    asked: bool,
    note: Note,
    /// Hyprland: the shortcut's whole name once it's there, and the key bound to it now.
    hypr_name: Option<String>,
    hypr_bound: Option<String>,
    /// (0.16.19) That bind made through Lua (`eval`), so taken away through it too ([`lua_unbind`]).
    hypr_lua: bool,
}

impl Inner {
    fn new() -> Inner {
        Inner { want: None, asked: false, note: Note::Idle, hypr_name: None, hypr_bound: None, hypr_lua: false }
    }
}

pub struct WaylandPtt {
    /// Held: the desktop's shortcut is down.
    pub down: Arc<AtomicBool>,
    inner: Arc<Mutex<Inner>>,
    rt: tokio::runtime::Handle,
    id: String,
    on_change: Arc<dyn Fn() + Send + Sync>,
    /// (0.16.19) Hyprland: the shortcut asked of Hyprland itself (none: the portal's way).
    direct: Option<direct::Direct>,
}

impl WaylandPtt {
    /// Pyr's closing, or the one an update put in is about to open: what it had with Hyprland is let go of, now.
    pub fn let_go(&self) {
        if let Some(d) = &self.direct {
            d.let_go();
        }
    }

    pub fn new(rt: tokio::runtime::Handle, profile: Option<&str>, on_change: Arc<dyn Fn() + Send + Sync>) -> WaylandPtt {
        let (inner, down, id) = (Arc::new(Mutex::new(Inner::new())), Arc::new(AtomicBool::new(false)), shortcut_id(profile));
        let direct = hyprland::Ipc::here().and_then(|ipc| direct::Direct::start(ipc, id.clone(), inner.clone(), down.clone(), on_change.clone()));
        WaylandPtt { down, inner, rt, id, on_change, direct }
    }

    /// Push to talk on this key (Pyr's name for it), or off (`None`). The first time it's on, the
    /// desktop's asked for the shortcut.
    pub fn set(&self, key: Option<&str>) {
        if let Some(d) = &self.direct {
            {
                let mut g = self.inner.lock();
                g.want = key.map(str::to_string);
                if key.is_some() && g.note == Note::Idle {
                    g.note = Note::Asking;
                }
            }
            d.want(key.map(str::to_string));
            return;
        }
        let start = {
            let mut g = self.inner.lock();
            g.want = key.map(str::to_string);
            let start = key.is_some() && !g.asked;
            if start {
                g.asked = true;
                g.note = Note::Asking;
            }
            start
        };
        if start {
            let (inner, down, id, on_change) = (self.inner.clone(), self.down.clone(), self.id.clone(), self.on_change.clone());
            let trigger = key.and_then(trigger);
            self.rt.spawn(async move { portal(inner, down, id, trigger, on_change).await });
        } else {
            let inner = self.inner.clone();
            let on_change = self.on_change.clone();
            self.rt.spawn_blocking(move || {
                rebind(&inner, &hyprland::Ipc::here());
                on_change();
            });
        }
    }

    pub fn note(&self) -> Note {
        self.inner.lock().note.clone()
    }
}

impl Drop for WaylandPtt {
    /// Pyr closing: the bind it made goes (left behind it would do nothing, as the shortcut's gone
    /// with Pyr, but it's not Pyr's to leave). (`direct`'s thread takes its own away, those made
    /// through Lua: one through `keyword` stays, as taking it away by its key would take the key's
    /// other binds with it.)
    fn drop(&mut self) {
        if self.direct.is_some() {
            return;
        }
        let mut g = self.inner.lock();
        if let (Some(old), Some(ipc)) = (g.hypr_bound.take(), hyprland::Ipc::here()) {
            let _ = match &g.hypr_name {
                Some(name) if g.hypr_lua => ipc.request(&lua_unbind(name)),
                _ => ipc.request(&format!("keyword unbind ,{old}")),
            };
        }
    }
}

/// The app id Pyr's shortcuts go by with Hyprland.
pub const APP_ID: &str = "pyr";

/// What push to talk's bind is for, as Hyprland's list of binds says it.
const TO_TALK: &str = "push to talk";

/// (0.16.23) A bind's keys, as Hyprland names them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keys {
    /// Held with it ("CTRL", "SHIFT", "ALT", "SUPER"). None: a key on its own, which goes off
    /// whatever else is held.
    pub mods: Vec<&'static str>,
    pub key: String,
}

impl Keys {
    pub fn alone(key: String) -> Keys {
        Keys { mods: Vec::new(), key }
    }

    /// Whether the other's inside it: the same key, with less held.
    pub fn holds(&self, other: &Keys) -> bool {
        self.key == other.key && self.mods.len() > other.mods.len() && other.mods.iter().all(|m| self.mods.contains(m))
    }

    /// As Hyprland's own config language has them ("CTRL SHIFT,code:75").
    fn keyword(&self) -> String {
        format!("{},{}", self.mods.join(" "), self.key)
    }
}

/// As Lua has them ("CTRL + SHIFT + code:75").
impl std::fmt::Display for Keys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for m in &self.mods {
            write!(f, "{m} + ")?;
        }
        f.write_str(&self.key)
    }
}

/// (0.16.23) A combination ("LControl+F9") as Hyprland's binds have it: the key by its place on the
/// keyboard (`code:75`: X11's number for it, whatever the layout writes on it, as `x11keys` reads
/// keys), and what's held with it, left or right (Hyprland doesn't tell them apart).
pub fn hypr_combo(combo: &str) -> Option<Keys> {
    use device_query::Keycode::*;
    let mut mods = Vec::new();
    let mut key = None;
    for k in super::parse_combo(combo)? {
        let m = match k {
            LControl | RControl => "CTRL",
            LShift | RShift => "SHIFT",
            LAlt | RAlt | LOption | ROption => "ALT",
            LMeta | RMeta | Command | RCommand => "SUPER",
            other if key.is_none() => {
                key = Some(format!("code:{}", super::x11keys::number(&other)?));
                continue;
            }
            _ => return None,
        };
        if !mods.contains(&m) {
            mods.push(m);
        }
    }
    Some(Keys { mods, key: key? })
}

/// The key as the XDG shortcuts spec names it, for the desktop to suggest (KDE, GNOME): not the
/// mouse's buttons or a modifier on its own, which they don't take.
pub fn trigger(key: &str) -> Option<String> {
    Some(match key {
        "Grave" => "grave".into(),
        "CapsLock" => "Caps_Lock".into(),
        "Space" => "space".into(),
        "Tab" => "Tab".into(),
        "V" | "B" | "T" => key.to_lowercase(),
        k if k.starts_with('F') && k[1..].parse::<u8>().is_ok() => k.into(),
        _ => return None,
    })
}

/// The key as Hyprland's binds name it (its name in the keyboard's layout, or the mouse button's
/// code: BTN_SIDE, back, is 275 and BTN_EXTRA, forward, 276).
pub fn hypr_key(key: &str) -> Option<String> {
    Some(match key {
        "Grave" => "grave".into(),
        "CapsLock" => "Caps_Lock".into(),
        "LControl" => "Control_L".into(),
        "RControl" => "Control_R".into(),
        "LAlt" => "Alt_L".into(),
        "RAlt" => "Alt_R".into(),
        "LShift" => "Shift_L".into(),
        "RShift" => "Shift_R".into(),
        "Space" => "space".into(),
        "Tab" => "Tab".into(),
        "Mouse4" => "mouse:275".into(),
        "Mouse5" => "mouse:276".into(),
        "V" | "B" | "T" => key.into(),
        k if k.starts_with('F') && k[1..].parse::<u8>().is_ok() => k.into(),
        _ => return None,
    })
}

/// The bind Pyr asks Hyprland for, the best first: `n` leaves the key to the program in front too,
/// `i` goes off whatever else is held, `p` even when a program asks for every key (a game, a
/// remote desktop). An older Hyprland that doesn't know a flag says so, and the next is tried.
pub const BIND_FLAGS: [&str; 3] = ["bindnip", "bindni", "bindn"];
/// The same for keys held together: those and no others (without `i`).
const COMBO_BIND_FLAGS: [&str; 2] = ["bindnp", "bindn"];

/// Bring Hyprland's bind into line with what's wanted: the key bound to the shortcut while push to
/// talk's on, none while it's off. (One at a time; the state's not held while Hyprland's asked.)
fn rebind(inner: &Mutex<Inner>, ipc: &Option<hyprland::Ipc>) {
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let Some(ipc) = ipc else { return };
    let (name, want, bound) = {
        let g = inner.lock();
        (g.hypr_name.clone(), g.want.as_deref().and_then(hypr_key), g.hypr_bound.clone())
    };
    let Some(name) = name else { return };
    if bound == want {
        return;
    }
    if let Some(old) = bound {
        let away = if inner.lock().hypr_lua { lua_unbind(&name) } else { format!("keyword unbind ,{old}") };
        match ipc.request(&away) {
            Ok(r) if r.trim() == "ok" => {}
            r => tracing::info!(reply = ?r, "push to talk: Hyprland didn't take the old key's bind away"),
        }
        let mut g = inner.lock();
        g.hypr_bound = None;
        g.hypr_lua = false;
    }
    let Some(key) = want else {
        inner.lock().note = Note::Idle;
        return;
    };
    match bind(ipc, &Keys::alone(key.clone()), &name, TO_TALK, false) {
        Ok(how) => {
            let mut g = inner.lock();
            g.hypr_bound = Some(key.clone());
            g.hypr_lua = how == Bound::Lua;
            g.note = Note::Hyprland(key);
        }
        Err(why) => inner.lock().note = Note::Without(format!("Hyprland wouldn't bind {key}: {why}")),
    }
}

/// How a bind was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    /// It was there already.
    Already,
    /// Through `keyword` (a config in Hyprland's own language).
    Keyword,
    /// Through Lua (`eval`: a Lua config, Hyprland 0.55 and on).
    Lua,
}

/// What Pyr asks of a Lua bind, the best first: `non_consuming` leaves the key to the program in
/// front too, `ignore_mods` goes off whatever else is held, `dont_inhibit` even when a program asks
/// for every key. A Hyprland that doesn't take one says so, and the next is tried.
pub const LUA_OPTS: [&str; 3] = ["non_consuming = true, ignore_mods = true, dont_inhibit = true", "non_consuming = true, ignore_mods = true", "non_consuming = true"];
/// The same for keys held together: those and no others.
const COMBO_LUA_OPTS: [&str; 2] = ["non_consuming = true, dont_inhibit = true", "non_consuming = true"];

/// (0.16.23) `keys` bound to the shortcut `name` in Lua, for `eval`: the one bound to it before gone
/// first, and this one kept by its name, to be taken away by it ([`lua_unbind`]). Its description has
/// what it `does` and the shortcut's name: all Hyprland's list of binds (0.57's) says of it.
fn lua_bind(keys: &Keys, name: &str, does: &str, opts: &str) -> String {
    format!("{}; pyr_binds = pyr_binds or {{}}; pyr_binds[\"{name}\"] = hl.bind(\"{keys}\", hl.dsp.global(\"{name}\"), {{ {opts}, description = \"Pyr: {does} ({name})\" }})", lua_unbind(name))
}

/// (0.16.23) The bind [`lua_bind`] made for the shortcut `name` taken away, if there is one.
pub(super) fn lua_unbind(name: &str) -> String {
    format!("eval if pyr_binds and pyr_binds[\"{name}\"] then pcall(function() pyr_binds[\"{name}\"]:unbind() end) pyr_binds[\"{name}\"] = nil end")
}

/// (0.16.19) `keys` bound to the global shortcut `name` (`<app id>:<id>`) the way this Hyprland takes
/// binds: `keyword` (its own config language), else Lua (`eval`). One made with `keyword` is taken as
/// made only once Hyprland's list of binds has it, where it gives one (a Lua config's `keyword` may
/// say "ok" and bind nothing). `does`: what it's for, for that list. `own`: the shortcut is these keys'
/// alone (`direct`'s and `anywhere`'s), so one already in the list is this bind, made before.
pub fn bind(ipc: &hyprland::Ipc, keys: &Keys, name: &str, does: &str, own: bool) -> Result<Bound, String> {
    if own && ipc.has_bind(name) == Some(true) {
        return Ok(Bound::Already);
    }
    let alone = keys.mods.is_empty();
    let mut why = String::new();
    for flags in if alone { &BIND_FLAGS[..] } else { &COMBO_BIND_FLAGS[..] } {
        match ipc.request(&format!("keyword {flags} {},global,{name}", keys.keyword())) {
            Ok(r) if r.trim() == "ok" && ipc.has_bind(name) != Some(false) => {
                tracing::info!(%flags, %keys, %name, "Hyprland binds it");
                return Ok(Bound::Keyword);
            }
            Ok(r) if r.trim() == "ok" => why = "it said ok, and bound nothing (a Lua config)".into(),
            Ok(r) => why = r.trim().to_string(),
            Err(e) => why = e.to_string(),
        }
    }
    for opts in if alone { &LUA_OPTS[..] } else { &COMBO_LUA_OPTS[..] } {
        match ipc.request(&lua_bind(keys, name, does, opts)) {
            // (Lua's "ok": it ran, and hl.bind fails with an error.)
            Ok(r) if r.trim() == "ok" => {
                tracing::info!(%opts, %keys, %name, "Hyprland binds it (Lua)");
                return Ok(Bound::Lua);
            }
            Ok(r) => why = r.trim().to_string(),
            Err(e) => why = e.to_string(),
        }
    }
    tracing::warn!(%keys, %name, %why, "Hyprland wouldn't bind it");
    Err(why)
}

/// A key's part of its shortcut's id (`pyr-push-to-talk-mouse275`).
pub(super) fn key_slug(key: &str) -> String {
    key.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase()
}

async fn portal(inner: Arc<Mutex<Inner>>, down: Arc<AtomicBool>, id: String, trigger: Option<String>, on_change: Arc<dyn Fn() + Send + Sync>) {
    use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
    use futures_util::StreamExt;
    // (`why` for the settings to say; what went wrong, for pyr.log.)
    let without = |why: &str, detail: String| {
        tracing::info!(%why, %detail, "push to talk: no shortcut from the desktop (the key works in Pyr's own window)");
        inner.lock().note = Note::Without(why.to_string());
        on_change();
    };
    const NONE: &str = "your desktop has no global shortcuts for programs";
    // (A name of its own with the desktop however Pyr was started, so KDE keeps the key you gave
    // it. An older portal can't: then it goes by how Pyr was started. A newer one takes it only
    // with a desktop entry of that name, which the app puts in your apps folder at start; without
    // it, no global shortcuts at all: "An app id is required".)
    if let Ok(app) = ashpd::AppID::try_from(pyr_proto::DESKTOP_ID)
        && let Err(e) = ashpd::register_host_app(app).await
    {
        tracing::info!("push to talk: the portal didn't take Pyr's app id ({}): {e}", pyr_proto::DESKTOP_ID);
    }
    let gs = match GlobalShortcuts::new().await {
        Ok(g) => g,
        Err(e) => return without(NONE, e.to_string()),
    };
    let session = match gs.create_session().await {
        Ok(s) => s,
        Err(e) => return without(NONE, e.to_string()),
    };
    // (Listening first: a key held as it's bound isn't missed.)
    let (Ok(on), Ok(off)) = (gs.receive_activated().await, gs.receive_deactivated().await) else {
        return without(NONE, "couldn't listen to its shortcuts".into());
    };
    let (mut on, mut off) = (Box::pin(on), Box::pin(off));
    let mut shortcut = NewShortcut::new(id.as_str(), "Push to talk (Pyr)");
    if let Some(t) = &trigger {
        shortcut = shortcut.preferred_trigger(t.as_str());
    }
    let mut says = String::new();
    match gs.bind_shortcuts(&session, &[shortcut], None).await.and_then(|r| r.response()) {
        Ok(bound) => {
            if let Some(s) = bound.shortcuts().iter().find(|s| s.id() == id) {
                says = s.trigger_description().to_string();
            }
        }
        Err(ashpd::Error::Response(ashpd::desktop::ResponseError::Cancelled)) => return without("you said no to Pyr's shortcut", "cancelled".into()),
        // (What some desktops answer doesn't read as the portal's spec has it; the shortcut's
        // there all the same.)
        Err(e) => tracing::info!("push to talk: the desktop's answer to binding it: {e}"),
    }
    let ipc = hyprland::Ipc::here();
    if let Some(ipc) = &ipc {
        // Hyprland: the shortcut's whole name (its app id goes by how Pyr was started), once it's
        // there (the portal tells Hyprland a moment later).
        let mut name = None;
        for _ in 0..20 {
            let i = ipc.clone();
            let id = id.clone();
            name = tokio::task::spawn_blocking(move || i.shortcut_name(&id)).await.ok().flatten();
            if name.is_some() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        match name {
            Some(name) => {
                inner.lock().hypr_name = Some(name);
                let (i2, ipc2) = (inner.clone(), Some(ipc.clone()));
                let _ = tokio::task::spawn_blocking(move || rebind(&i2, &ipc2)).await;
                // Hyprland's config read again: its binds are the config's again.
                let (i3, ipc3, oc) = (inner.clone(), ipc.clone(), on_change.clone());
                let _ = std::thread::Builder::new().name("pyr-ptt-hyprland".into()).spawn(move || {
                    ipc3.on_reload(|| {
                        tracing::info!("push to talk: Hyprland read its config again: binding it again");
                        i3.lock().hypr_bound = None;
                        rebind(&i3, &Some(ipc3.clone()));
                        oc();
                        true
                    })
                });
            }
            None => {
                tracing::warn!("push to talk: Hyprland didn't list Pyr's shortcut (hyprctl globalshortcuts)");
                inner.lock().note = Note::Without("Hyprland didn't take Pyr's shortcut".into());
            }
        }
    } else {
        inner.lock().note = Note::Desktop(says);
    }
    on_change();
    // (The portal sends a session's shortcuts to whoever has the session only; the id's Pyr's.)
    loop {
        let (held, which) = tokio::select! {
            a = on.next() => (true, a.map(|a| a.shortcut_id().to_string())),
            d = off.next() => (false, d.map(|d| d.shortcut_id().to_string())),
        };
        let Some(which) = which else { break };
        if which == id {
            down.store(held, Ordering::Relaxed);
            on_change();
        }
    }
    // (The session's kept until then: closed, the desktop drops the shortcut.)
    drop(session);
    down.store(false, Ordering::Relaxed);
    tracing::info!("push to talk: the desktop's shortcuts went away");
}

/// (0.16.19) Push to talk's shortcut asked of Hyprland itself, on a Wayland connection of Pyr's own
/// (its own, so that what Hyprland might say against it ends that connection, not Pyr's window's):
/// one shortcut for the key push to talk's on, `pyr:<id>-<key>`, bound to the key (`bind`), going
/// down and coming back up from Hyprland. A thread of its own waits on Hyprland and on what's
/// asked of it; Hyprland's config read again, the bind's made again.
pub(super) mod direct {
    use super::hypr_proto::hyprland_global_shortcut_v1::{self, HyprlandGlobalShortcutV1};
    use super::hypr_proto::hyprland_global_shortcuts_manager_v1::HyprlandGlobalShortcutsManagerV1;
    use super::{APP_ID, Inner, Keys, Note, hyprland};
    use parking_lot::Mutex;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;
    use std::time::{Duration, Instant};
    use wayland_client::globals::{GlobalListContents, registry_queue_init};
    use wayland_client::protocol::wl_registry;
    use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle};

    enum Cmd {
        /// Push to talk on this key (Pyr's name for it), or off.
        Want(Option<String>),
        /// Hyprland's config read again: the bind made again.
        Rebind,
        /// All of it let go of, and said when it is.
        LetGo(mpsc::Sender<()>),
    }

    pub struct Direct {
        tx: mpsc::Sender<Cmd>,
    }

    /// A connection to Hyprland, made whenever one's wanted.
    pub type Reach = Box<dyn FnMut() -> Result<Connection, String> + Send>;

    /// How long till it's asked again, once it was refused or the connection went.
    pub const AGAIN: Duration = Duration::from_secs(1);
    /// How often the bind's looked for.
    pub const LOOKS: Duration = Duration::from_secs(15);

    struct Current {
        /// Hyprland's name for the key, and the shortcut's whole name.
        key: String,
        name: String,
        shortcut: HyprlandGlobalShortcutV1,
        n: u64,
    }

    pub struct State {
        down: Arc<AtomicBool>,
        on_change: Arc<dyn Fn() + Send + Sync>,
        current: Option<Current>,
    }

    impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
        fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
    }

    impl Dispatch<HyprlandGlobalShortcutsManagerV1, ()> for State {
        fn event(_: &mut Self, _: &HyprlandGlobalShortcutsManagerV1, _: <HyprlandGlobalShortcutsManagerV1 as wayland_client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    }

    impl Dispatch<HyprlandGlobalShortcutV1, u64> for State {
        fn event(state: &mut Self, _: &HyprlandGlobalShortcutV1, event: hyprland_global_shortcut_v1::Event, n: &u64, _: &Connection, _: &QueueHandle<Self>) {
            // (only the shortcut of the key push to talk's on now)
            if state.current.as_ref().is_none_or(|c| c.n != *n) {
                return;
            }
            let held = matches!(event, hyprland_global_shortcut_v1::Event::Pressed { .. });
            if state.down.swap(held, Ordering::Relaxed) != held {
                (state.on_change)();
            }
        }
    }

    /// The connection to Hyprland, and its shortcuts' manager.
    pub struct Wl {
        queue: EventQueue<State>,
        state: State,
        manager: HyprlandGlobalShortcutsManagerV1,
        _conn: Connection,
    }

    impl Wl {
        pub fn open(conn: Connection, down: Arc<AtomicBool>, on_change: Arc<dyn Fn() + Send + Sync>) -> Result<Wl, String> {
            let (globals, queue) = registry_queue_init::<State>(&conn).map_err(|e| format!("the Wayland compositor's list: {e}"))?;
            let qh = queue.handle();
            let manager = globals.bind::<HyprlandGlobalShortcutsManagerV1, _, _>(&qh, 1..=1, ()).map_err(|_| "Hyprland doesn't offer its global shortcuts here".to_string())?;
            Ok(Wl { queue, state: State { down, on_change, current: None }, manager, _conn: conn })
        }

        /// The shortcut for `key` (Hyprland's name for it), the one before gone: its whole name.
        pub fn register(&mut self, base: &str, key: &str, n: u64) -> Result<String, String> {
            self.drop_current();
            let qh = self.queue.handle();
            let id = format!("{base}-{}", super::key_slug(key));
            let shortcut = self.manager.register_shortcut(id.clone(), APP_ID.into(), "Push to talk (Pyr)".into(), format!("Hold {key} to talk in Pyr"), &qh, n);
            self.queue.roundtrip(&mut self.state).map_err(|e| format!("Hyprland didn't take Pyr's shortcut ({e})"))?;
            let name = format!("{APP_ID}:{id}");
            self.state.current = Some(Current { key: key.to_string(), name: name.clone(), shortcut, n });
            Ok(name)
        }

        /// The shortcut there is gone, and push to talk's not held by it.
        pub fn drop_current(&mut self) {
            if let Some(c) = self.state.current.take() {
                c.shortcut.destroy();
                let _ = self.queue.flush();
            }
            if self.state.down.swap(false, Ordering::Relaxed) {
                (self.state.on_change)();
            }
        }

        /// The key and the whole name of the shortcut there is.
        pub fn current(&self) -> Option<(String, String)> {
            self.state.current.as_ref().map(|c| (c.key.clone(), c.name.clone()))
        }

        /// What Hyprland's said, waiting up to `wait_ms` for it.
        pub fn pump(&mut self, wait_ms: i32) -> Result<(), String> {
            crate::wl::pump(&mut self.queue, &mut self.state, wait_ms)
        }
    }

    impl Direct {
        /// On Hyprland: its shortcuts asked of it, if it offers them (None: the portal's way).
        pub fn start(ipc: hyprland::Ipc, base: String, inner: Arc<Mutex<Inner>>, down: Arc<AtomicBool>, on_change: Arc<dyn Fn() + Send + Sync>) -> Option<Direct> {
            Direct::start_on(Box::new(|| Connection::connect_to_env().map_err(|e| format!("no Wayland connection for Hyprland's shortcut ({e})"))), Some(ipc), base, inner, down, on_change)
        }

        /// The same on connections given (a test's stand-in Hyprland), with Hyprland's socket if
        /// there's one to bind keys with.
        pub fn start_on(mut reach: Reach, ipc: Option<hyprland::Ipc>, base: String, inner: Arc<Mutex<Inner>>, down: Arc<AtomicBool>, on_change: Arc<dyn Fn() + Send + Sync>) -> Option<Direct> {
            let wl = match reach().and_then(|c| Wl::open(c, down.clone(), on_change.clone())) {
                Ok(w) => w,
                Err(e) => {
                    tracing::info!("push to talk: {e}: the portal's way");
                    return None;
                }
            };
            let (tx, rx) = mpsc::channel();
            if let Some(ipc) = ipc.clone() {
                let tx = tx.clone();
                let _ = std::thread::Builder::new().name("pyr-ptt-hypr-reload".into()).spawn(move || ipc.on_reload(|| tx.send(Cmd::Rebind).is_ok()));
            }
            let changed = on_change.clone();
            let open = Box::new(move || reach().and_then(|c| Wl::open(c, down.clone(), changed.clone())));
            let asks = Asks { open, wl: Some(wl), ipc, base, inner, on_change, wanted: None, n: 0, next: Instant::now(), looked: Instant::now(), said: String::new() };
            let spawned = std::thread::Builder::new().name("pyr-ptt-hypr".into()).spawn(move || asks.run(rx));
            match spawned {
                Ok(_) => {
                    tracing::info!("push to talk: Hyprland's own shortcuts");
                    Some(Direct { tx })
                }
                Err(_) => None,
            }
        }

        /// Push to talk on this key (Pyr's name for it), or off.
        pub fn want(&self, key: Option<String>) {
            let _ = self.tx.send(Cmd::Want(key));
        }

        /// All of it let go of. (It's waited for, but not for long.)
        pub fn let_go(&self) {
            let (tx, done) = mpsc::channel();
            if self.tx.send(Cmd::LetGo(tx)).is_ok() {
                let _ = done.recv_timeout(Duration::from_millis(700));
            }
        }
    }

    /// What the shortcut's thread goes by.
    struct Asks {
        open: Box<dyn FnMut() -> Result<Wl, String> + Send>,
        /// None: the connection's gone, and there's to be another.
        wl: Option<Wl>,
        ipc: Option<hyprland::Ipc>,
        base: String,
        inner: Arc<Mutex<Inner>>,
        on_change: Arc<dyn Fn() + Send + Sync>,
        /// Hyprland's name for the key push to talk's on.
        wanted: Option<String>,
        n: u64,
        /// It's asked again no sooner than this.
        next: Instant,
        /// The bind was looked for then.
        looked: Instant,
        /// What it was refused with last (in the log once, not every second).
        said: String,
    }

    impl Asks {
        /// What's asked of it, and what Hyprland says, until Pyr's done with it (its `Direct`
        /// dropped: the connection goes, and the shortcut and its bind with it).
        fn run(mut self, rx: mpsc::Receiver<Cmd>) {
            loop {
                loop {
                    match rx.try_recv() {
                        Ok(Cmd::Want(Some(k))) => match super::hypr_key(&k) {
                            None => {
                                self.drops();
                                self.wanted = None;
                                self.note(Note::Without(format!("Hyprland has no name for {k}")));
                            }
                            Some(key) if self.wanted.as_ref() == Some(&key) => self.binds(),
                            Some(key) => {
                                self.drops();
                                (self.wanted, self.next) = (Some(key), Instant::now());
                            }
                        },
                        Ok(Cmd::Want(None)) => {
                            self.drops();
                            self.wanted = None;
                            self.note(Note::Idle);
                        }
                        Ok(Cmd::LetGo(done)) => {
                            self.drops();
                            self.wanted = None;
                            let _ = done.send(());
                        }
                        Ok(Cmd::Rebind) => {
                            tracing::info!("push to talk: Hyprland read its config again: binding it again");
                            self.binds();
                        }
                        Err(mpsc::TryRecvError::Empty) => break,
                        Err(mpsc::TryRecvError::Disconnected) => return self.drops(),
                    }
                }
                if self.wanted.is_some() && self.name().is_none() && Instant::now() >= self.next {
                    self.asks();
                }
                // (Taken off its key, by somebody's script say: Hyprland tells nobody of that.)
                if self.looked.elapsed() > LOOKS {
                    self.looked = Instant::now();
                    if self.name().zip(self.ipc.as_ref()).is_some_and(|(name, ipc)| ipc.has_bind(&name) == Some(false)) {
                        tracing::warn!("push to talk: Hyprland's bind was gone: binding it again");
                        self.binds();
                    }
                }
                match self.wl.as_mut().map(|wl| wl.pump(200)) {
                    Some(Ok(())) => {}
                    Some(Err(e)) => self.lost(format!("Hyprland's shortcut went away ({e})")),
                    None => std::thread::sleep(Duration::from_millis(100)),
                }
            }
        }

        fn note(&self, what: Note) {
            self.inner.lock().note = what;
            (self.on_change)();
        }

        /// The whole name of the shortcut there is.
        fn name(&self) -> Option<String> {
            self.wl.as_ref()?.current().map(|c| c.1)
        }

        /// The shortcut asked for, on another connection if the last one's gone, and the key bound to it.
        fn asks(&mut self) {
            let Some(key) = self.wanted.clone() else { return };
            if self.wl.is_none() {
                match (self.open)() {
                    Ok(wl) => self.wl = Some(wl),
                    Err(e) => return self.lost(e),
                }
            }
            self.n += 1;
            let Some(wl) = self.wl.as_mut() else { return };
            match wl.register(&self.base, &key, self.n) {
                Ok(_) => {
                    if !std::mem::take(&mut self.said).is_empty() {
                        tracing::info!("push to talk: Hyprland's shortcut is Pyr's again");
                    }
                    self.looked = Instant::now();
                    self.binds();
                }
                Err(e) => self.lost(e),
            }
        }

        /// It was refused, or the connection went: there's to be another in a moment.
        fn lost(&mut self, why: String) {
            if self.said != why {
                tracing::warn!("push to talk: {why}: asking again every second");
                self.said = why.clone();
            }
            self.next = Instant::now() + AGAIN;
            // (Not held by it either.)
            if let Some(wl) = self.wl.take() {
                wl.state.down.store(false, Ordering::Relaxed);
            }
            if self.wanted.is_some() {
                self.note(Note::Without(why));
            }
        }

        fn binds(&mut self) {
            let Some((key, name)) = self.wl.as_ref().and_then(|wl| wl.current()) else { return };
            match &self.ipc {
                Some(ipc) => match super::bind(ipc, &Keys::alone(key.clone()), &name, super::TO_TALK, true) {
                    Ok(_) => self.note(Note::Hyprland(key)),
                    Err(why) => self.note(Note::Without(format!("Hyprland wouldn't bind {key}: {why}"))),
                },
                None => self.note(Note::Hyprland(key)),
            }
        }

        /// The shortcut gone, and its bind (0.16.23, where it's Lua's: another Hyprland says it knows
        /// no such request, and nothing's lost).
        fn drops(&mut self) {
            if let (Some(name), Some(ipc)) = (self.name(), &self.ipc) {
                let _ = ipc.request(&super::lua_unbind(&name));
            }
            if let Some(wl) = self.wl.as_mut() {
                wl.drop_current();
            }
        }
    }
}

/// Hyprland's own socket (what `hyprctl` talks to).
pub mod hyprland {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::os::unix::net::UnixStream;
    use std::path::PathBuf;
    use std::time::Duration;

    #[derive(Clone, Debug)]
    pub struct Ipc {
        pub dir: PathBuf,
    }

    impl Ipc {
        /// The Hyprland this runs in, if it is one.
        pub fn here() -> Option<Ipc> {
            let sig = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok().filter(|s| !s.is_empty() && !s.contains('/'))?;
            let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
            // (Since Hyprland 0.40 under the runtime folder, before it under /tmp.)
            [runtime.map(|r| r.join("hypr").join(&sig)), Some(PathBuf::from("/tmp/hypr").join(&sig))]
                .into_iter()
                .flatten()
                .find(|d| d.join(".socket.sock").exists())
                .map(|dir| Ipc { dir })
        }

        /// One request (as `hyprctl` sends it: "keyword …", "globalshortcuts") and what Hyprland
        /// says back.
        pub fn request(&self, what: &str) -> std::io::Result<String> {
            let mut s = UnixStream::connect(self.dir.join(".socket.sock"))?;
            s.set_read_timeout(Some(Duration::from_secs(2)))?;
            s.set_write_timeout(Some(Duration::from_secs(2)))?;
            s.write_all(what.as_bytes())?;
            let mut out = String::new();
            s.read_to_string(&mut out)?;
            Ok(out)
        }

        /// (0.16.19) Whether a bind sets off the shortcut `name`, by Hyprland's list of binds (None:
        /// it gave no list).
        pub fn has_bind(&self, name: &str) -> Option<bool> {
            self.has_binds([name])
        }

        /// Whether there's one for each of these. (0.17.2: the list's asked for once, however many there are.)
        pub fn has_binds<'a>(&self, all: impl IntoIterator<Item = &'a str>) -> Option<bool> {
            let list = self.request("j/binds").ok()?;
            list.trim_start().starts_with('[').then(|| all.into_iter().all(|name| names(&list, name)))
        }

        /// The whole name Hyprland has for the shortcut `id` (`<app id>:<id>`), once a program's
        /// registered it.
        pub fn shortcut_name(&self, id: &str) -> Option<String> {
            shortcut_name_in(&self.request("globalshortcuts").ok()?, id)
        }

        /// Calls `again` each time Hyprland reads its config again, till that says it needn't any
        /// more (false).
        ///
        /// (0.17.2: read as bytes. What it tells of has windows' names in it, cut at so many bytes:
        /// half a letter at the end of one was an error, and nothing was heard after it. And it's
        /// listened to again if Hyprland hangs up, as it does on whoever's too slow for it.)
        pub fn on_reload(&self, mut again: impl FnMut() -> bool) {
            let mut before = false;
            loop {
                if let Ok(s) = UnixStream::connect(self.dir.join(".socket2.sock")) {
                    // (It may have been read while nobody was listening.)
                    if before && !again() {
                        return;
                    }
                    let (mut r, mut line) = (BufReader::new(s), Vec::new());
                    while matches!(r.read_until(b'\n', &mut line), Ok(n) if n > 0) {
                        if line.starts_with(b"configreloaded>>") && !again() {
                            return;
                        }
                        line.clear();
                    }
                } else if !before {
                    return;
                }
                before = true;
                std::thread::sleep(Duration::from_secs(1));
            }
        }
    }

    /// Whether `text` names `name` whole (not as the start of a longer one: `...-f1` in `...-f13`).
    pub fn names(text: &str, name: &str) -> bool {
        text.match_indices(name).any(|(i, _)| !text[i + name.len()..].chars().next().is_some_and(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
    }

    /// From `hyprctl globalshortcuts` ("<app id>:<id> -> <description>" a line).
    pub fn shortcut_name_in(list: &str, id: &str) -> Option<String> {
        list.lines()
            .filter_map(|l| l.split(" -> ").next())
            .map(str::trim)
            .find(|name| name.rsplit_once(':').is_some_and(|(_, i)| i == id))
            .map(str::to_string)
    }
}

#[cfg(test)]
mod tests {
    use super::super::stand_in::{Do, hyprland as stand_in_hyprland, until, wayland as stand_in_wayland};
    use super::*;

    #[test]
    fn keys_as_hyprland_and_the_desktop_name_them() {
        assert_eq!(hypr_key("Mouse4").as_deref(), Some("mouse:275"));
        assert_eq!(hypr_key("Mouse5").as_deref(), Some("mouse:276"));
        assert_eq!(hypr_key("Grave").as_deref(), Some("grave"));
        assert_eq!(hypr_key("LControl").as_deref(), Some("Control_L"));
        assert_eq!(hypr_key("F13").as_deref(), Some("F13"));
        assert_eq!(hypr_key("V").as_deref(), Some("V"));
        assert_eq!(hypr_key("Frobnicate"), None);
        // Every key offered has a name in both places it's needed (the mouse's and the modifiers
        // only Hyprland's).
        for k in crate::hotkey::KEY_CHOICES {
            assert!(hypr_key(k).is_some(), "{k}");
            let plain = !k.starts_with("Mouse") && !["LControl", "RControl", "LAlt", "RAlt", "LShift", "RShift"].contains(k);
            assert_eq!(trigger(k).is_some(), plain, "{k}");
        }
        assert_eq!(trigger("V").as_deref(), Some("v"));
        assert_eq!(trigger("Space").as_deref(), Some("space"));
    }

    #[test]
    fn ids_of_their_own() {
        assert_eq!(shortcut_id(None), "pyr-push-to-talk");
        assert_eq!(shortcut_id(Some("test 2")), "pyr-push-to-talk-test2");
        assert_eq!(shortcut_id(Some("//")), "pyr-push-to-talk");
    }

    #[test]
    fn hyprlands_list_read() {
        let list = "com.obsproject.Studio:record -> Record\ncom.firelitgames.pyr:pyr-push-to-talk -> Push to talk (Pyr)\n:pyr-push-to-talk-x -> Push to talk (Pyr)\n";
        assert_eq!(hyprland::shortcut_name_in(list, "pyr-push-to-talk").as_deref(), Some("com.firelitgames.pyr:pyr-push-to-talk"));
        assert_eq!(hyprland::shortcut_name_in(list, "pyr-push-to-talk-x").as_deref(), Some(":pyr-push-to-talk-x"));
        assert_eq!(hyprland::shortcut_name_in("none", "pyr-push-to-talk"), None);
        assert_eq!(hyprland::shortcut_name_in(list, "record").as_deref(), Some("com.obsproject.Studio:record"));
    }

    fn portal_inner(key: &str) -> Mutex<Inner> {
        Mutex::new(Inner { want: Some(key.into()), asked: true, note: Note::Asking, hypr_name: Some(":pyr-push-to-talk".into()), ..Inner::new() })
    }

    /// The portal's way, against a Hyprland whose config is its own language: the bind's made with
    /// the best flags it takes and found in its list, moved when the key changes, taken away when
    /// push to talk's off.
    #[test]
    fn hyprland_binds_it_and_takes_it_away() {
        let (ipc, heard, binds) = stand_in_hyprland(false);
        let ipc = Some(ipc);
        let inner = portal_inner("Mouse4");
        rebind(&inner, &ipc);
        assert_eq!(inner.lock().note, Note::Hyprland("mouse:275".into()));
        inner.lock().want = Some("F13".into());
        rebind(&inner, &ipc);
        rebind(&inner, &ipc);
        inner.lock().want = None;
        rebind(&inner, &ipc);
        assert_eq!(inner.lock().note, Note::Idle);
        assert!(binds.lock().is_empty());
        assert_eq!(
            *heard.lock(),
            [
                "keyword bindnip ,mouse:275,global,:pyr-push-to-talk",
                "keyword bindni ,mouse:275,global,:pyr-push-to-talk",
                "j/binds",
                "keyword unbind ,mouse:275",
                "keyword bindnip ,F13,global,:pyr-push-to-talk",
                "keyword bindni ,F13,global,:pyr-push-to-talk",
                "j/binds",
                "keyword unbind ,F13",
            ]
        );
    }

    /// (0.16.19, and 0.16.23 as Hyprland 0.57.2 has it) A Hyprland whose config is Lua (Omarchy's):
    /// `keyword` unknown, the bind made through `eval`, once: its list says nothing of its shortcut
    /// but in the description Pyr gives it. Never two for one shortcut, moved with the key, and taken
    /// away by Pyr's own handle on it (by its key would take the key's other binds too).
    #[test]
    fn a_lua_hyprland_binds_it_through_eval() {
        let (ipc, heard, binds) = stand_in_hyprland(true);
        binds.lock().push(("mouse:275".into(), "the person's own".into()));
        let inner = portal_inner("Mouse4");
        rebind(&inner, &Some(ipc.clone()));
        assert_eq!(inner.lock().note, Note::Hyprland("mouse:275".into()));
        assert!(inner.lock().hypr_lua);
        let h = heard.lock().clone();
        assert_eq!(h[..3], ["keyword bindnip ,mouse:275,global,:pyr-push-to-talk", "keyword bindni ,mouse:275,global,:pyr-push-to-talk", "keyword bindn ,mouse:275,global,:pyr-push-to-talk"]);
        assert_eq!(
            h[3],
            "eval if pyr_binds and pyr_binds[\":pyr-push-to-talk\"] then pcall(function() pyr_binds[\":pyr-push-to-talk\"]:unbind() end) pyr_binds[\":pyr-push-to-talk\"] = nil end; \
             pyr_binds = pyr_binds or {}; pyr_binds[\":pyr-push-to-talk\"] = hl.bind(\"mouse:275\", hl.dsp.global(\":pyr-push-to-talk\"), \
             { non_consuming = true, ignore_mods = true, dont_inhibit = true, description = \"Pyr: push to talk (:pyr-push-to-talk)\" })"
        );
        assert_eq!(h.len(), 4, "made once: {h:?}");
        // Bound already: found in its list, nothing more asked.
        let mouse = Keys::alone("mouse:275".into());
        assert_eq!(bind(&ipc, &mouse, ":pyr-push-to-talk", TO_TALK, true), Ok(Bound::Already));
        assert_eq!(heard.lock().len(), 5);
        // The key changed: the old bind's gone, the new key's made, and the person's own is there still.
        inner.lock().want = Some("F13".into());
        rebind(&inner, &Some(ipc.clone()));
        assert_eq!(inner.lock().note, Note::Hyprland("F13".into()));
        assert_eq!(*binds.lock(), [("mouse:275".to_string(), "the person's own".to_string()), ("F13".to_string(), "Pyr: push to talk (:pyr-push-to-talk)".to_string())]);
        inner.lock().want = None;
        rebind(&inner, &Some(ipc.clone()));
        assert_eq!(binds.lock().len(), 1);
        // A name is found whole, not as the start of another.
        assert!(hyprland::names(r#"[{"arg": "pyr:pyr-push-to-talk-f13"}]"#, "pyr:pyr-push-to-talk-f13"));
        assert!(!hyprland::names(r#"[{"arg": "pyr:pyr-push-to-talk-f13"}]"#, "pyr:pyr-push-to-talk-f1"));
        assert!(hyprland::names(r#"hl.dsp.global(\"pyr:pyr-push-to-talk-f1\")"#, "pyr:pyr-push-to-talk-f1"));
    }

    /// (0.16.23) Combinations as Hyprland has them: the key by its place, either side's modifier; on its
    /// own, whatever else is held. And one inside another.
    #[test]
    fn combinations_as_hyprland_binds_them() {
        let keys = |c: &str| hypr_combo(c).map(|k| k.to_string());
        assert_eq!(keys("F9").as_deref(), Some("code:75"));
        assert_eq!(keys("LControl+LShift+Numpad7").as_deref(), Some("CTRL + SHIFT + code:79"));
        assert_eq!(keys("LControl+RControl+RAlt+Key1").as_deref(), Some("CTRL + ALT + code:10"));
        assert_eq!(keys("LMeta+Grave").as_deref(), Some("SUPER + code:49"));
        for none in ["", "LControl", "Nope", "A+B", "LControl+Nope"] {
            assert_eq!(keys(none), None, "{none}");
        }
        let k = |c: &str| hypr_combo(c).unwrap();
        assert!(k("LControl+F9").holds(&k("F9")) && k("LControl+LShift+F9").holds(&k("RControl+F9")));
        assert!(!k("F9").holds(&k("F9")) && !k("LControl+F9").holds(&k("LShift+F9")) && !k("LControl+F9").holds(&k("F10")) && !k("F9").holds(&k("LControl+F9")));
        let combo = hypr_combo("LControl+F9").unwrap();
        let (ipc, heard, _) = stand_in_hyprland(false);
        assert_eq!(bind(&ipc, &combo, "pyr:pyr-key-ctrlcode75", "be AFK", true), Ok(Bound::Keyword));
        assert_eq!(heard.lock()[1..3], ["keyword bindnp CTRL,code:75,global,pyr:pyr-key-ctrlcode75", "keyword bindn CTRL,code:75,global,pyr:pyr-key-ctrlcode75"]);
        let (ipc, heard, _) = stand_in_hyprland(true);
        assert_eq!(bind(&ipc, &combo, "pyr:pyr-key-ctrlcode75", "be AFK", true), Ok(Bound::Lua));
        let made = heard.lock().last().cloned().unwrap();
        assert!(made.ends_with(r#"hl.bind("CTRL + code:75", hl.dsp.global("pyr:pyr-key-ctrlcode75"), { non_consuming = true, dont_inhibit = true, description = "Pyr: be AFK (pyr:pyr-key-ctrlcode75)" })"#), "{made}");
    }

    /// (0.16.19) Hyprland's own shortcut, asked of a stand-in Hyprland over Wayland: registered for
    /// the key (`pyr:<id>-<key>`), bound through Lua, held down and let go from Hyprland; another
    /// key, another shortcut (the first gone); off, gone.
    #[test]
    fn hyprlands_own_shortcut_goes_down_and_up() {
        use std::os::unix::net::UnixStream;
        let (ours, theirs) = UnixStream::pair().unwrap();
        let (heard, press) = stand_in_wayland(theirs);
        let (ipc, ipc_heard, binds) = stand_in_hyprland(true);
        let inner = Arc::new(Mutex::new(Inner::new()));
        let down = Arc::new(AtomicBool::new(false));
        let changes = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let c = changes.clone();
        let mut ours = Some(ours);
        let reach = move || ours.take().ok_or("that was the one".to_string()).map(|s| wayland_client::Connection::from_socket(s).unwrap());
        let d = direct::Direct::start_on(Box::new(reach), Some(ipc), "pyr-push-to-talk".into(), inner.clone(), down.clone(), Arc::new(move || {
            c.fetch_add(1, Ordering::Relaxed);
        }))
        .expect("the stand-in offers the manager");
        d.want(Some("Mouse4".into()));
        assert!(until(&|| inner.lock().note == Note::Hyprland("mouse:275".into())), "{:?}", inner.lock().note);
        assert!(heard.lock().iter().any(|h| h == "register pyr:pyr-push-to-talk-mouse275 (Push to talk (Pyr); Hold mouse:275 to talk in Pyr)"), "{:?}", heard.lock());
        assert!(heard.lock()[0].starts_with("bind 7 hyprland_global_shortcuts_manager_v1 v1"));
        assert!(ipc_heard.lock().iter().any(|r| r.contains(r#"hl.dsp.global("pyr:pyr-push-to-talk-mouse275")"#)));
        press.send(Do::Press).unwrap();
        assert!(until(&|| down.load(Ordering::Relaxed)), "held down from Hyprland");
        press.send(Do::LetGo).unwrap();
        assert!(until(&|| !down.load(Ordering::Relaxed)), "let go");
        // (The settings changed, the key the same: nothing's made again.)
        let made = |n: usize| ipc_heard.lock().iter().filter(|r| r.contains("hl.bind(")).count() == n;
        assert!(made(1));
        d.want(Some("Mouse4".into()));
        d.want(Some("Mouse4".into()));
        assert!(until(&|| ipc_heard.lock().iter().filter(|r| *r == "j/binds").count() == 3), "{:?}", ipc_heard.lock());
        assert!(made(1) && binds.lock().len() == 1, "{:?}", binds.lock());
        // Another key: the first shortcut gone, one for the new key.
        d.want(Some("F13".into()));
        assert!(until(&|| inner.lock().note == Note::Hyprland("F13".into())));
        let h = heard.lock().clone();
        let i = h.iter().position(|x| x.starts_with("destroy ")).expect("the first gone");
        assert!(h[i + 1..].iter().any(|x| x.starts_with("register pyr:pyr-push-to-talk-f13 ")), "{h:?}");
        press.send(Do::Press).unwrap();
        assert!(until(&|| down.load(Ordering::Relaxed)));
        // Off: gone, and let go.
        d.want(None);
        assert!(until(&|| inner.lock().note == Note::Idle && !down.load(Ordering::Relaxed)), "{:?}, down {}, heard {:?}", inner.lock().note, down.load(Ordering::Relaxed), heard.lock());
        assert!(until(&|| heard.lock().iter().filter(|x| x.starts_with("destroy ")).count() == 2));
        assert!(changes.load(Ordering::Relaxed) >= 4);
        assert!(until(&|| binds.lock().is_empty()), "its bind too: {:?}", binds.lock());
    }

    /// (0.17.2) A Hyprland that ends the connection of whoever asks for a shortcut somebody else has
    /// (the Pyr an update came from, say): it's asked for again till it's had, on another; and again
    /// when that one goes; and let go of when Pyr is.
    #[test]
    fn whats_refused_or_lost_is_asked_for_again() {
        use super::super::stand_in::{End, TAKEN, wayland_where};
        use std::os::unix::net::UnixStream;
        let taken = Arc::new(Mutex::new(vec!["pyr:pyr-push-to-talk-f13".to_string()]));
        let (ipc, ipc_heard, binds) = stand_in_hyprland(true);
        let inner = Arc::new(Mutex::new(Inner::new()));
        let down = Arc::new(AtomicBool::new(false));
        // (Each connection's a stand-in of its own, and all of them know what's taken.)
        let ends: Arc<Mutex<Vec<End>>> = Arc::default();
        let (e, t) = (ends.clone(), taken.clone());
        let reach = move || {
            let (ours, theirs) = UnixStream::pair().unwrap();
            e.lock().push(wayland_where(theirs, t.clone()));
            Ok(wayland_client::Connection::from_socket(ours).unwrap())
        };
        let d = direct::Direct::start_on(Box::new(reach), Some(ipc), "pyr-push-to-talk".into(), inner.clone(), down.clone(), Arc::new(|| {})).unwrap();
        d.want(Some("F13".into()));
        assert!(until(&|| matches!(&inner.lock().note, Note::Without(why) if why.contains(TAKEN))), "{:?}", inner.lock().note);
        assert!(until(&|| ends.lock().len() >= 2), "and it asks again");
        // The other one closes.
        taken.lock().clear();
        assert!(until(&|| inner.lock().note == Note::Hyprland("F13".into())), "{:?}", inner.lock().note);
        let last = || ends.lock().last().unwrap().1.clone();
        last().send(Do::Press).unwrap();
        assert!(until(&|| down.load(Ordering::Relaxed)), "and it's heard");
        // Hyprland hangs up, the key held: it isn't held any more, and it's asked for once more.
        let n = ends.lock().len();
        last().send(Do::HangUp).unwrap();
        assert!(until(&|| !down.load(Ordering::Relaxed)));
        assert!(until(&|| ends.lock().len() == n + 1 && inner.lock().note == Note::Hyprland("F13".into())));
        last().send(Do::Press).unwrap();
        assert!(until(&|| down.load(Ordering::Relaxed)));
        last().send(Do::LetGo).unwrap();
        assert!(until(&|| !down.load(Ordering::Relaxed)));
        // Let go of, for the next Pyr: its shortcut and its bind are gone as it says so.
        assert_eq!(binds.lock().len(), 1, "one, however often it's been asked for: {:?}", ipc_heard.lock());
        d.let_go();
        assert!(binds.lock().is_empty());
        assert!(until(&|| ends.lock().last().unwrap().0.lock().last().unwrap().starts_with("destroy ")), "{:?}", ends.lock().last().unwrap().0.lock());
    }

    /// What Hyprland tells of goes on being heard after a window's name that's cut in the middle of
    /// a letter, and after it's hung up.
    #[test]
    fn a_config_read_again_is_always_heard() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("pyr-hypr2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let there = std::os::unix::net::UnixListener::bind(dir.join(".socket2.sock")).unwrap();
        let n = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let (heard, ipc) = (n.clone(), hyprland::Ipc { dir: dir.clone() });
        let ears = std::thread::spawn(move || ipc.on_reload(|| heard.fetch_add(1, Ordering::Relaxed) < 3));
        let (mut s, _) = there.accept().unwrap();
        s.write_all(b"activewindow>>foot,caf\xc3\nconfigreloaded>>\nworkspace>>2\n").unwrap();
        assert!(until(&|| n.load(Ordering::Relaxed) == 1));
        drop(s);
        let (mut s, _) = there.accept().unwrap();
        assert!(until(&|| n.load(Ordering::Relaxed) == 2), "it may have been read meanwhile");
        s.write_all(b"configreloaded>>\n").unwrap();
        assert!(until(&|| n.load(Ordering::Relaxed) == 3));
        s.write_all(b"configreloaded>>\n").unwrap();
        ears.join().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
