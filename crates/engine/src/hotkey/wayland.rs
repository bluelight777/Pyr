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
//! (0.16.23) The AFK key goes the same way ([`AfkShortcut`]; Blue, Dec 22: "AFK key on Hyprland"), and
//! all of it's tried on Hyprland itself since (0.57.2, headless). Its list of binds says nothing of
//! the shortcut a Lua bind is for, so push to talk's bind was made three times over whenever it was
//! turned on, and the settings said Hyprland wouldn't bind it, though it did. So a Lua bind now has
//! its shortcut's name in its description, which the list does say, and is kept by that name in a
//! table of Pyr's own there (`pyr_binds`): never two for one shortcut, and gone when the key changes
//! or Pyr closes.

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
    pub fn new(rt: tokio::runtime::Handle, profile: Option<&str>, on_change: Arc<dyn Fn() + Send + Sync>) -> WaylandPtt {
        let (inner, down, id) = (Arc::new(Mutex::new(Inner::new())), Arc::new(AtomicBool::new(false)), shortcut_id(profile));
        let direct = hyprland::Ipc::here().and_then(|ipc| direct::Direct::start(ipc, PUSH_TO_TALK, id.clone(), inner.clone(), down.clone(), on_change.clone()));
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

/// (0.16.23) What a shortcut's for: what Hyprland calls it and says its key does, and how Pyr's name
/// for its key is Hyprland's.
#[derive(Clone, Copy)]
struct What {
    title: &'static str,
    does: fn(&str) -> String,
    keys: fn(&str) -> Option<Keys>,
}

const PUSH_TO_TALK: What = What { title: "Push to talk (Pyr)", does: |key| format!("Hold {key} to talk in Pyr"), keys: |key| hypr_key(key).map(Keys::alone) };
const AFK: What = What { title: "AFK (Pyr)", does: |keys| format!("Press {keys} to be AFK in Pyr"), keys: hypr_combo };

/// (0.16.23) The AFK key on Hyprland, as push to talk's goes: Hyprland passes it on to Pyr whatever
/// program it's pressed in, and leaves it to that program too.
pub struct AfkShortcut {
    /// It's held now.
    pub down: Arc<AtomicBool>,
    inner: Arc<Mutex<Inner>>,
    direct: direct::Direct,
}

impl AfkShortcut {
    /// On Hyprland, if it offers its shortcuts (None elsewhere). `pressed`: the key went down;
    /// `on_change`: what [`AfkShortcut::note`] says changed.
    pub fn new(profile: Option<&str>, pressed: Arc<dyn Fn() + Send + Sync>, on_change: Arc<dyn Fn() + Send + Sync>) -> Option<AfkShortcut> {
        let ipc = hyprland::Ipc::here()?;
        let (inner, down) = (Arc::new(Mutex::new(Inner::new())), Arc::new(AtomicBool::new(false)));
        let direct = direct::Direct::start(ipc, AFK, afk_id(profile), inner.clone(), down.clone(), went_down(down.clone(), pressed, on_change))?;
        Some(AfkShortcut { down, inner, direct })
    }

    /// The AFK key ("LControl+F9"), or none.
    pub fn set(&self, combo: &str) {
        let want = (!combo.is_empty()).then(|| combo.to_string());
        {
            let mut g = self.inner.lock();
            if g.want == want {
                return;
            }
            g.want = want.clone();
        }
        self.direct.want(want);
    }

    pub fn note(&self) -> Note {
        self.inner.lock().note.clone()
    }
}

/// What a shortcut's `on_change` does when only its going down matters.
fn went_down(down: Arc<AtomicBool>, pressed: Arc<dyn Fn() + Send + Sync>, on_change: Arc<dyn Fn() + Send + Sync>) -> Arc<dyn Fn() + Send + Sync> {
    let was = AtomicBool::new(false);
    Arc::new(move || {
        let now = down.load(Ordering::Relaxed);
        if now && !was.swap(now, Ordering::Relaxed) {
            pressed();
        } else {
            was.store(now, Ordering::Relaxed);
        }
        on_change();
    })
}

/// The AFK key's shortcut's id, each profile's its own (as push to talk's).
fn afk_id(profile: Option<&str>) -> String {
    shortcut_id(profile).replacen("push-to-talk", "afk", 1)
}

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
    match bind(ipc, &Keys::alone(key.clone()), &name, false) {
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
/// the shortcut's name: all Hyprland's list of binds (0.57's) says of it.
fn lua_bind(keys: &Keys, name: &str, opts: &str) -> String {
    format!("{}; pyr_binds = pyr_binds or {{}}; pyr_binds[\"{name}\"] = hl.bind(\"{keys}\", hl.dsp.global(\"{name}\"), {{ {opts}, description = \"Pyr: {name}\" }})", lua_unbind(name))
}

/// (0.16.23) The bind [`lua_bind`] made for the shortcut `name` taken away, if there is one.
fn lua_unbind(name: &str) -> String {
    format!("eval if pyr_binds and pyr_binds[\"{name}\"] then pcall(function() pyr_binds[\"{name}\"]:unbind() end) pyr_binds[\"{name}\"] = nil end")
}

/// (0.16.19) `keys` bound to the global shortcut `name` (`<app id>:<id>`) the way this Hyprland takes
/// binds: `keyword` (its own config language), else Lua (`eval`). One made with `keyword` is taken as
/// made only once Hyprland's list of binds has it, where it gives one (a Lua config's `keyword` may
/// say "ok" and bind nothing). `own`: the shortcut is these keys' alone (`direct`'s), so one already
/// in the list is this bind, made before.
pub fn bind(ipc: &hyprland::Ipc, keys: &Keys, name: &str, own: bool) -> Result<Bound, String> {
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
        match ipc.request(&lua_bind(keys, name, opts)) {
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
fn key_slug(key: &str) -> String {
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
    // it. An older portal can't: then it goes by how Pyr was started.)
    if let Ok(app) = ashpd::AppID::try_from("com.firelitgames.pyr")
        && let Err(e) = ashpd::register_host_app(app).await
    {
        tracing::debug!("push to talk: the portal didn't take Pyr's app id: {e}");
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
/// asked of it; Hyprland's config read again, the bind's made again. (0.16.23: and the AFK key's,
/// [`AFK`], with another of each.)
mod direct {
    use super::hypr_proto::hyprland_global_shortcut_v1::{self, HyprlandGlobalShortcutV1};
    use super::hypr_proto::hyprland_global_shortcuts_manager_v1::HyprlandGlobalShortcutsManagerV1;
    use super::{Inner, Keys, Note, What, hyprland};
    use parking_lot::Mutex;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;
    use wayland_client::globals::{GlobalListContents, registry_queue_init};
    use wayland_client::protocol::wl_registry;
    use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle};

    /// The app id Pyr's shortcuts go by with Hyprland.
    pub const APP_ID: &str = "pyr";

    enum Cmd {
        /// The shortcut on this key (Pyr's name for it), or none.
        Want(Option<String>),
        /// Hyprland's config read again: the bind made again.
        Rebind,
    }

    pub struct Direct {
        tx: mpsc::Sender<Cmd>,
    }

    struct Current {
        /// Hyprland's name for its keys, and the shortcut's whole name.
        keys: Keys,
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
            // (only the shortcut of the key it's on now)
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
    }

    impl Wl {
        pub fn open(conn: &Connection, down: Arc<AtomicBool>, on_change: Arc<dyn Fn() + Send + Sync>) -> Result<Wl, String> {
            let (globals, queue) = registry_queue_init::<State>(conn).map_err(|e| format!("the Wayland compositor's list: {e}"))?;
            let qh = queue.handle();
            let manager = globals.bind::<HyprlandGlobalShortcutsManagerV1, _, _>(&qh, 1..=1, ()).map_err(|_| "Hyprland doesn't offer its global shortcuts here".to_string())?;
            Ok(Wl { queue, state: State { down, on_change, current: None }, manager })
        }

        /// The shortcut for `keys`, the one before gone: its whole name.
        pub fn register(&mut self, what: &What, base: &str, keys: &Keys, n: u64) -> Result<String, String> {
            self.drop_current();
            let qh = self.queue.handle();
            let says = keys.to_string();
            let id = format!("{base}-{}", super::key_slug(&says));
            let shortcut = self.manager.register_shortcut(id.clone(), APP_ID.into(), what.title.into(), (what.does)(&says), &qh, n);
            self.queue.roundtrip(&mut self.state).map_err(|e| format!("Hyprland didn't take Pyr's shortcut ({e})"))?;
            let name = format!("{APP_ID}:{id}");
            self.state.current = Some(Current { keys: keys.clone(), name: name.clone(), shortcut, n });
            Ok(name)
        }

        /// The shortcut there is gone, and it's not held.
        pub fn drop_current(&mut self) {
            if let Some(c) = self.state.current.take() {
                c.shortcut.destroy();
                let _ = self.queue.flush();
            }
            if self.state.down.swap(false, Ordering::Relaxed) {
                (self.state.on_change)();
            }
        }

        /// The keys and the whole name of the shortcut there is.
        pub fn current(&self) -> Option<(Keys, String)> {
            self.state.current.as_ref().map(|c| (c.keys.clone(), c.name.clone()))
        }

        /// What Hyprland's said, waiting up to `wait_ms` for it.
        pub fn pump(&mut self, wait_ms: i32) -> Result<(), String> {
            crate::wl::pump(&mut self.queue, &mut self.state, wait_ms)
        }
    }

    impl Direct {
        /// On Hyprland: its shortcuts asked of it, if it offers them (None: the portal's way).
        pub fn start(ipc: hyprland::Ipc, what: What, base: String, inner: Arc<Mutex<Inner>>, down: Arc<AtomicBool>, on_change: Arc<dyn Fn() + Send + Sync>) -> Option<Direct> {
            let conn = match Connection::connect_to_env() {
                Ok(c) => c,
                Err(e) => {
                    tracing::info!("{}: no Wayland connection for Hyprland's shortcut ({e})", what.title);
                    return None;
                }
            };
            Direct::start_on(conn, Some(ipc), what, base, inner, down, on_change)
        }

        /// The same on a connection given (a test's stand-in Hyprland), with Hyprland's socket if
        /// there's one to bind keys with.
        #[allow(clippy::too_many_arguments)]
        pub fn start_on(conn: Connection, ipc: Option<hyprland::Ipc>, what: What, base: String, inner: Arc<Mutex<Inner>>, down: Arc<AtomicBool>, on_change: Arc<dyn Fn() + Send + Sync>) -> Option<Direct> {
            let wl = match Wl::open(&conn, down, on_change.clone()) {
                Ok(w) => w,
                Err(e) => {
                    tracing::info!("{}: {e}", what.title);
                    return None;
                }
            };
            let (tx, rx) = mpsc::channel();
            if let Some(ipc) = ipc.clone() {
                let tx = tx.clone();
                let _ = std::thread::Builder::new().name("pyr-ptt-hypr-reload".into()).spawn(move || {
                    ipc.on_reload(|| {
                        let _ = tx.send(Cmd::Rebind);
                    })
                });
            }
            let spawned = std::thread::Builder::new().name("pyr-ptt-hypr".into()).spawn(move || run(conn, wl, rx, ipc, what, base, inner, on_change));
            match spawned {
                Ok(_) => {
                    tracing::info!("{}: Hyprland's own shortcuts", what.title);
                    Some(Direct { tx })
                }
                Err(_) => None,
            }
        }

        /// The shortcut on this key (Pyr's name for it), or none.
        pub fn want(&self, key: Option<String>) {
            let _ = self.tx.send(Cmd::Want(key));
        }
    }

    /// The shortcut's thread: what's asked of it, and what Hyprland says, until Pyr's done with it
    /// (its `Direct` dropped: the connection goes, and the shortcut and its bind with it).
    #[allow(clippy::too_many_arguments)]
    fn run(_conn: Connection, mut wl: Wl, rx: mpsc::Receiver<Cmd>, ipc: Option<hyprland::Ipc>, what: What, base: String, inner: Arc<Mutex<Inner>>, on_change: Arc<dyn Fn() + Send + Sync>) {
        let mut n = 0u64;
        let note = |what: Note| {
            inner.lock().note = what;
            on_change();
        };
        let bind_it = |wl: &Wl| {
            let Some((keys, name)) = wl.current() else { return };
            match &ipc {
                Some(ipc) => match super::bind(ipc, &keys, &name, true) {
                    Ok(_) => note(Note::Hyprland(keys.to_string())),
                    Err(why) => note(Note::Without(format!("Hyprland wouldn't bind {keys}: {why}"))),
                },
                None => note(Note::Hyprland(keys.to_string())),
            }
        };
        // The shortcut gone, and its bind (where it's Lua's: another Hyprland says it knows no such
        // request, and nothing's lost).
        let drop_it = |wl: &mut Wl| {
            if let (Some((_, name)), Some(ipc)) = (wl.current(), &ipc) {
                let _ = ipc.request(&super::lua_unbind(&name));
            }
            wl.drop_current();
        };
        loop {
            loop {
                match rx.try_recv() {
                    Ok(Cmd::Want(Some(k))) => {
                        let Some(keys) = (what.keys)(&k) else {
                            drop_it(&mut wl);
                            note(Note::Without(format!("Hyprland has no name for {k}")));
                            continue;
                        };
                        if wl.current().is_some_and(|(have, _)| have == keys) {
                            bind_it(&wl);
                            continue;
                        }
                        n += 1;
                        drop_it(&mut wl);
                        match wl.register(&what, &base, &keys, n) {
                            Ok(_) => bind_it(&wl),
                            Err(why) => {
                                tracing::warn!(%why, "{}: Hyprland's shortcut", what.title);
                                note(Note::Without(why));
                            }
                        }
                    }
                    Ok(Cmd::Want(None)) => {
                        drop_it(&mut wl);
                        note(Note::Idle);
                    }
                    Ok(Cmd::Rebind) => {
                        tracing::info!("{}: Hyprland read its config again: binding it again", what.title);
                        bind_it(&wl);
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        drop_it(&mut wl);
                        return;
                    }
                }
            }
            if let Err(e) = wl.pump(200) {
                tracing::warn!("{}: Hyprland's shortcut went away ({e})", what.title);
                wl.state.current = None;
                if wl.state.down.swap(false, Ordering::Relaxed) {
                    on_change();
                }
                note(Note::Without(format!("Hyprland's shortcut went away ({e})")));
                return;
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
            let list = self.request("j/binds").ok()?;
            list.trim_start().starts_with('[').then(|| names(&list, name))
        }

        /// The whole name Hyprland has for the shortcut `id` (`<app id>:<id>`), once a program's
        /// registered it.
        pub fn shortcut_name(&self, id: &str) -> Option<String> {
            shortcut_name_in(&self.request("globalshortcuts").ok()?, id)
        }

        /// Calls `again` each time Hyprland reads its config again, while Hyprland's there.
        pub fn on_reload(&self, mut again: impl FnMut()) {
            let Ok(s) = UnixStream::connect(self.dir.join(".socket2.sock")) else { return };
            for line in BufReader::new(s).lines() {
                let Ok(line) = line else { return };
                if line.starts_with("configreloaded>>") {
                    again();
                }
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
        assert_eq!((afk_id(None).as_str(), afk_id(Some("test 2")).as_str()), ("pyr-afk", "pyr-afk-test2"));
    }

    #[test]
    fn hyprlands_list_read() {
        let list = "com.obsproject.Studio:record -> Record\ncom.firelitgames.pyr:pyr-push-to-talk -> Push to talk (Pyr)\n:pyr-push-to-talk-x -> Push to talk (Pyr)\n";
        assert_eq!(hyprland::shortcut_name_in(list, "pyr-push-to-talk").as_deref(), Some("com.firelitgames.pyr:pyr-push-to-talk"));
        assert_eq!(hyprland::shortcut_name_in(list, "pyr-push-to-talk-x").as_deref(), Some(":pyr-push-to-talk-x"));
        assert_eq!(hyprland::shortcut_name_in("none", "pyr-push-to-talk"), None);
        assert_eq!(hyprland::shortcut_name_in(list, "record").as_deref(), Some("com.obsproject.Studio:record"));
    }

    /// A stand-in for Hyprland's socket. Its config Hyprland's own language (`lua` false: as before
    /// 0.55, with no `p` flag): its binds listed as `hyprctl binds -j` lists them. Or Lua, as 0.57.2
    /// answers (asked the same things in Dec 2026): `keyword` unknown, `eval` taken, a bind's list
    /// saying nothing of its shortcut but in its description. Every request written down, and its
    /// binds there: (keys, what the list says it's for).
    type Binds = Arc<Mutex<Vec<(String, String)>>>;
    fn stand_in_hyprland(lua: bool) -> (hyprland::Ipc, Arc<Mutex<Vec<String>>>, Binds) {
        use std::io::{Read, Write};
        use std::os::unix::net::UnixListener;
        use std::sync::atomic::AtomicU32;
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("pyr-hypr-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let listener = UnixListener::bind(dir.join(".socket.sock")).unwrap();
        let heard = Arc::new(Mutex::new(Vec::<String>::new()));
        let binds: Binds = Arc::default();
        let (h, kept) = (heard.clone(), binds.clone());
        std::thread::spawn(move || {
            for s in listener.incoming() {
                let Ok(mut s) = s else { return };
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let mut binds = kept.lock();
                let between = |code: &str, a: &str| code.split(a).nth(1).and_then(|r| r.split('"').next()).unwrap_or("").to_string();
                let reply = match req.split_once(' ') {
                    _ if req == "j/binds" => {
                        let one = |(k, what): &(String, String)| match lua {
                            true => format!("{{\"key\": \"{k}\", \"description\": \"{what}\", \"dispatcher\": \"HL.Dispatcher(global)\", \"arg\": \"7\"}}"),
                            false => format!("{{\"key\": \"{k}\", \"dispatcher\": \"global\", \"arg\": \"{what}\"}}"),
                        };
                        format!("[{}]", binds.iter().map(one).collect::<Vec<_>>().join(","))
                    }
                    Some(("keyword", rest)) if !lua => {
                        let known = ["bindni ", "bindn "].iter().find_map(|f| rest.strip_prefix(f));
                        if let Some((mods_key, name)) = known.and_then(|b| b.split_once(",global,")) {
                            binds.push((mods_key.to_string(), name.to_string()));
                            "ok".to_string()
                        } else if let Some(k) = rest.strip_prefix("unbind ") {
                            binds.retain(|(bk, _)| bk != k);
                            "ok".to_string()
                        } else {
                            "Invalid bind flags".to_string()
                        }
                    }
                    Some(("eval", code)) if lua => {
                        // (Pyr's table: the one it kept for that shortcut goes first.)
                        let old = between(code, "pyr_binds[\"");
                        binds.retain(|(_, what)| *what != format!("Pyr: {old}"));
                        if code.contains("hl.bind(") {
                            binds.push((between(code, "hl.bind(\""), between(code, "description = \"")));
                        }
                        "ok".to_string()
                    }
                    _ => "unknown request".to_string(),
                };
                drop(binds);
                h.lock().push(req);
                let _ = s.write_all(reply.as_bytes());
            }
        });
        (hyprland::Ipc { dir }, heard, binds)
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
             { non_consuming = true, ignore_mods = true, dont_inhibit = true, description = \"Pyr: :pyr-push-to-talk\" })"
        );
        assert_eq!(h.len(), 4, "made once: {h:?}");
        // Bound already: found in its list, nothing more asked.
        let mouse = Keys::alone("mouse:275".into());
        assert_eq!(bind(&ipc, &mouse, ":pyr-push-to-talk", true), Ok(Bound::Already));
        assert_eq!(heard.lock().len(), 5);
        // The key changed: the old bind's gone, the new key's made, and the person's own is there still.
        inner.lock().want = Some("F13".into());
        rebind(&inner, &Some(ipc.clone()));
        assert_eq!(inner.lock().note, Note::Hyprland("F13".into()));
        assert_eq!(*binds.lock(), [("mouse:275".to_string(), "the person's own".to_string()), ("F13".to_string(), "Pyr: :pyr-push-to-talk".to_string())]);
        inner.lock().want = None;
        rebind(&inner, &Some(ipc.clone()));
        assert_eq!(binds.lock().len(), 1);
        // A name is found whole, not as the start of another.
        assert!(hyprland::names(r#"[{"arg": "pyr:pyr-push-to-talk-f13"}]"#, "pyr:pyr-push-to-talk-f13"));
        assert!(!hyprland::names(r#"[{"arg": "pyr:pyr-push-to-talk-f13"}]"#, "pyr:pyr-push-to-talk-f1"));
        assert!(hyprland::names(r#"hl.dsp.global(\"pyr:pyr-push-to-talk-f1\")"#, "pyr:pyr-push-to-talk-f1"));
    }

    /// (0.16.23) The AFK key's combinations as Hyprland has them: the key by its place, either
    /// side's modifier; on its own, whatever else is held.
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
        let combo = hypr_combo("LControl+F9").unwrap();
        let (ipc, heard, _) = stand_in_hyprland(false);
        assert_eq!(bind(&ipc, &combo, "pyr:pyr-afk-ctrlcode75", true), Ok(Bound::Keyword));
        assert_eq!(heard.lock()[1..3], ["keyword bindnp CTRL,code:75,global,pyr:pyr-afk-ctrlcode75", "keyword bindn CTRL,code:75,global,pyr:pyr-afk-ctrlcode75"]);
        let (ipc, heard, _) = stand_in_hyprland(true);
        assert_eq!(bind(&ipc, &combo, "pyr:pyr-afk-ctrlcode75", true), Ok(Bound::Lua));
        let made = heard.lock().last().cloned().unwrap();
        assert!(made.ends_with(r#"hl.bind("CTRL + code:75", hl.dsp.global("pyr:pyr-afk-ctrlcode75"), { non_consuming = true, dont_inhibit = true, description = "Pyr: pyr:pyr-afk-ctrlcode75" })"#), "{made}");
    }

    /// A stand-in Hyprland on the other end of a Wayland socket: its registry offers the global
    /// shortcuts' manager; what's asked of it is written down as the protocol has it (its wire:
    /// each message the object, the size and the request, then its arguments); it can press and
    /// let go of the last shortcut asked for.
    mod stand_in_wayland {
        use std::io::{Read, Write};
        use std::os::unix::net::UnixStream;
        use std::sync::Arc;
        use std::sync::mpsc;
        use parking_lot::Mutex;

        pub enum Do {
            Press,
            LetGo,
        }

        fn string(b: &[u8], at: &mut usize) -> String {
            let len = u32::from_ne_bytes(b[*at..*at + 4].try_into().unwrap()) as usize;
            *at += 4;
            let s = String::from_utf8_lossy(&b[*at..*at + len.saturating_sub(1)]).to_string();
            *at += len.div_ceil(4) * 4;
            s
        }
        fn u(b: &[u8], at: &mut usize) -> u32 {
            let v = u32::from_ne_bytes(b[*at..*at + 4].try_into().unwrap());
            *at += 4;
            v
        }
        fn msg(obj: u32, op: u16, args: &[u8]) -> Vec<u8> {
            let mut m = obj.to_ne_bytes().to_vec();
            m.extend_from_slice(&((((8 + args.len()) as u32) << 16) | op as u32).to_ne_bytes());
            m.extend_from_slice(args);
            m
        }
        fn arg_str(s: &str) -> Vec<u8> {
            let mut v = ((s.len() + 1) as u32).to_ne_bytes().to_vec();
            v.extend_from_slice(s.as_bytes());
            v.push(0);
            while v.len() % 4 != 0 {
                v.push(0);
            }
            v
        }

        /// Its end of the socket served on a thread of its own; what it heard, and a way to press.
        pub fn serve(mut s: UnixStream) -> (Arc<Mutex<Vec<String>>>, mpsc::Sender<Do>) {
            let heard = Arc::new(Mutex::new(Vec::new()));
            let (tx, rx) = mpsc::channel::<Do>();
            let h = heard.clone();
            s.set_read_timeout(Some(std::time::Duration::from_millis(20))).unwrap();
            std::thread::spawn(move || {
                let (mut registry, mut manager, mut last) = (0u32, 0u32, 0u32);
                let mut shortcuts: Vec<u32> = Vec::new();
                let mut buf: Vec<u8> = Vec::new();
                loop {
                    let mut chunk = [0u8; 4096];
                    match s.read(&mut chunk) {
                        Ok(0) => return,
                        Ok(n) => buf.extend_from_slice(&chunk[..n]),
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut => {}
                        Err(_) => return,
                    }
                    let mut out: Vec<u8> = Vec::new();
                    while buf.len() >= 8 {
                        let obj = u32::from_ne_bytes(buf[0..4].try_into().unwrap());
                        let w = u32::from_ne_bytes(buf[4..8].try_into().unwrap());
                        let (size, op) = ((w >> 16) as usize, (w & 0xffff) as u16);
                        if buf.len() < size {
                            break;
                        }
                        let b: Vec<u8> = buf.drain(..size).collect();
                        let mut at = 8;
                        if obj == 1 && op == 0 {
                            // wl_display.sync: done, and its id free again.
                            let cb = u(&b, &mut at);
                            out.extend(msg(cb, 0, &0u32.to_ne_bytes()));
                            out.extend(msg(1, 1, &cb.to_ne_bytes()));
                        } else if obj == 1 && op == 1 {
                            // wl_display.get_registry: the manager offered.
                            registry = u(&b, &mut at);
                            let mut a = 7u32.to_ne_bytes().to_vec();
                            a.extend(arg_str("hyprland_global_shortcuts_manager_v1"));
                            a.extend_from_slice(&1u32.to_ne_bytes());
                            out.extend(msg(registry, 0, &a));
                        } else if obj == registry && op == 0 {
                            // wl_registry.bind: name, interface, version, new id.
                            let (name, iface, version, id) = (u(&b, &mut at), string(&b, &mut at), u(&b, &mut at), u(&b, &mut at));
                            h.lock().push(format!("bind {name} {iface} v{version}"));
                            manager = id;
                        } else if obj == manager && op == 0 {
                            // register_shortcut: new id, id, app id, description, trigger.
                            let id = u(&b, &mut at);
                            let (sid, app, desc, trig) = (string(&b, &mut at), string(&b, &mut at), string(&b, &mut at), string(&b, &mut at));
                            h.lock().push(format!("register {app}:{sid} ({desc}; {trig})"));
                            shortcuts.push(id);
                            last = id;
                        } else if shortcuts.contains(&obj) && op == 0 {
                            h.lock().push(format!("destroy {obj}"));
                            shortcuts.retain(|x| *x != obj);
                            out.extend(msg(1, 1, &obj.to_ne_bytes()));
                        } else {
                            h.lock().push(format!("? {obj}.{op}"));
                        }
                    }
                    while let Ok(d) = rx.try_recv() {
                        let a: Vec<u8> = [0u32, 1, 2].iter().flat_map(|x| x.to_ne_bytes()).collect();
                        out.extend(msg(last, match d { Do::Press => 0, Do::LetGo => 1 }, &a));
                    }
                    if !out.is_empty() && s.write_all(&out).is_err() {
                        return;
                    }
                }
            });
            (heard, tx)
        }
    }

    /// (0.16.19) Hyprland's own shortcut, asked of a stand-in Hyprland over Wayland: registered for
    /// the key (`pyr:<id>-<key>`), bound through Lua, held down and let go from Hyprland; another
    /// key, another shortcut (the first gone); off, gone.
    #[test]
    fn hyprlands_own_shortcut_goes_down_and_up() {
        use std::os::unix::net::UnixStream;
        use std::time::{Duration, Instant};
        let (ours, theirs) = UnixStream::pair().unwrap();
        let (heard, press) = stand_in_wayland::serve(theirs);
        let (ipc, ipc_heard, binds) = stand_in_hyprland(true);
        let inner = Arc::new(Mutex::new(Inner::new()));
        let down = Arc::new(AtomicBool::new(false));
        let changes = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let c = changes.clone();
        let conn = wayland_client::Connection::from_socket(ours).unwrap();
        let d = direct::Direct::start_on(conn, Some(ipc), PUSH_TO_TALK, "pyr-push-to-talk".into(), inner.clone(), down.clone(), Arc::new(move || {
            c.fetch_add(1, Ordering::Relaxed);
        }))
        .expect("the stand-in offers the manager");
        let until = |what: &dyn Fn() -> bool| {
            let t = Instant::now();
            while !what() && t.elapsed() < Duration::from_secs(5) {
                std::thread::sleep(Duration::from_millis(20));
            }
            what()
        };
        d.want(Some("Mouse4".into()));
        assert!(until(&|| inner.lock().note == Note::Hyprland("mouse:275".into())), "{:?}", inner.lock().note);
        assert!(heard.lock().iter().any(|h| h == "register pyr:pyr-push-to-talk-mouse275 (Push to talk (Pyr); Hold mouse:275 to talk in Pyr)"), "{:?}", heard.lock());
        assert!(heard.lock()[0].starts_with("bind 7 hyprland_global_shortcuts_manager_v1 v1"));
        assert!(ipc_heard.lock().iter().any(|r| r.contains(r#"hl.dsp.global("pyr:pyr-push-to-talk-mouse275")"#)));
        press.send(stand_in_wayland::Do::Press).unwrap();
        assert!(until(&|| down.load(Ordering::Relaxed)), "held down from Hyprland");
        press.send(stand_in_wayland::Do::LetGo).unwrap();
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
        press.send(stand_in_wayland::Do::Press).unwrap();
        assert!(until(&|| down.load(Ordering::Relaxed)));
        // Off: gone, and let go.
        d.want(None);
        assert!(until(&|| inner.lock().note == Note::Idle && !down.load(Ordering::Relaxed)), "{:?}, down {}, heard {:?}", inner.lock().note, down.load(Ordering::Relaxed), heard.lock());
        assert!(until(&|| heard.lock().iter().filter(|x| x.starts_with("destroy ")).count() == 2));
        assert!(changes.load(Ordering::Relaxed) >= 4);
        assert!(until(&|| binds.lock().is_empty()), "its bind too: {:?}", binds.lock());
    }

    /// (0.16.23) The AFK key the same way: a shortcut of its own, its combination bound, heard once
    /// each time it goes down (not as it comes back up); Pyr gone, its bind too.
    #[test]
    fn the_afk_key_from_hyprland() {
        use std::os::unix::net::UnixStream;
        use std::sync::atomic::AtomicU32;
        use std::time::{Duration, Instant};
        let (ours, theirs) = UnixStream::pair().unwrap();
        let (heard, press) = stand_in_wayland::serve(theirs);
        let (ipc, _, binds) = stand_in_hyprland(true);
        let (inner, down, pressed) = (Arc::new(Mutex::new(Inner::new())), Arc::new(AtomicBool::new(false)), Arc::new(AtomicU32::new(0)));
        let p = pressed.clone();
        let on_change = went_down(down.clone(), Arc::new(move || { p.fetch_add(1, Ordering::Relaxed); }), Arc::new(|| {}));
        let conn = wayland_client::Connection::from_socket(ours).unwrap();
        let direct = direct::Direct::start_on(conn, Some(ipc), AFK, afk_id(None), inner.clone(), down.clone(), on_change).unwrap();
        let a = AfkShortcut { down: down.clone(), inner, direct };
        let until = |what: &dyn Fn() -> bool| {
            let t = Instant::now();
            while !what() && t.elapsed() < Duration::from_secs(5) {
                std::thread::sleep(Duration::from_millis(20));
            }
            what()
        };
        a.set("LControl+F9");
        assert!(until(&|| a.note() == Note::Hyprland("CTRL + code:75".into())), "{:?}", a.note());
        assert!(heard.lock().iter().any(|h| h == "register pyr:pyr-afk-ctrlcode75 (AFK (Pyr); Press CTRL + code:75 to be AFK in Pyr)"), "{:?}", heard.lock());
        for n in 1..=2 {
            press.send(stand_in_wayland::Do::Press).unwrap();
            assert!(until(&|| down.load(Ordering::Relaxed)));
            press.send(stand_in_wayland::Do::LetGo).unwrap();
            assert!(until(&|| !down.load(Ordering::Relaxed)));
            assert!(until(&|| pressed.load(Ordering::Relaxed) == n));
        }
        assert_eq!(*binds.lock(), [("CTRL + code:75".to_string(), "Pyr: pyr:pyr-afk-ctrlcode75".to_string())]);
        a.set("");
        assert!(until(&|| binds.lock().is_empty() && a.note() == Note::Idle));
        a.set("F9");
        assert!(until(&|| binds.lock().len() == 1));
        drop(a);
        assert!(until(&|| binds.lock().is_empty()), "Pyr closed");
        assert_eq!(pressed.load(Ordering::Relaxed), 2);
    }
}
