//! (0.16.28) Pyr's own window on Hyprland, Omarchy's desktop, which gives every window its size and its place itself, tiled
//! or floating, whatever the program asks for: compact mode's slim window stayed as wide there as the full one was.
//!
//! So Hyprland is asked, as `hyprctl` asks it: the slim one off the tiles and floating, as big as it's to be and where it
//! was left, kept over the others on every workspace if that's wanted; and after, back in its tile, or floating as it did.
//! Its config is Lua since 0.55 and so are the words for these; before it, words of its own. Whichever it takes.

#[cfg(target_os = "linux")]
pub use hyprland::Desk;

/// How the title ends of a window that has a share in it, beside Pyr's own (0.17.3): it isn't the one that's asked for here.
pub const ASIDE: &str = "screen - Pyr";

/// Elsewhere a window's as big as it says and where it says.
#[cfg(not(target_os = "linux"))]
pub enum Desk {}

#[cfg(not(target_os = "linux"))]
impl Desk {
    pub fn here() -> Option<Desk> {
        None
    }
    pub fn window(&self) -> Option<Win> {
        match *self {}
    }
    pub fn rooms(&self) -> Vec<(i64, [i32; 4])> {
        match *self {}
    }
    pub fn ask(&self, _: Want) -> Option<bool> {
        match *self {}
    }
}

/// The window as the desktop has it: its corner and its size are in the desktop's points, which are the window's own.
#[derive(Clone, Debug, PartialEq)]
pub struct Win {
    pub at: (i32, i32),
    pub size: (i32, i32),
    /// Not in a tile.
    pub floating: bool,
    /// Kept over the others, on every workspace.
    pub pinned: bool,
    /// Maximized, or over the whole screen.
    pub filling: bool,
    /// The monitor it's on (`Desk::rooms`).
    pub monitor: i64,
    pub address: String,
}

/// How it's to be. (`filling`: maximized, over that.)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Want {
    Floating { at: (i32, i32), size: (i32, i32), pinned: bool, filling: bool },
    /// In its tile, as big as that is.
    Tiled { filling: bool },
    /// As it is, and kept over the others or not. (One that's maximized can't be: it's out of that then.)
    Pinned(bool),
}

#[cfg(target_os = "linux")]
mod hyprland {
    use serde_json::Value;

    use super::{Want, Win};
    use crate::hotkey::wayland::hyprland::Ipc;

    pub struct Desk {
        ipc: Ipc,
        pid: i64,
    }

    impl Desk {
        /// The Hyprland this runs in, if it's one, and Pyr's window is its own (not through X11).
        pub fn here() -> Option<Desk> {
            if !crate::hotkey::wayland::is_wayland() {
                return None;
            }
            Some(Desk { ipc: Ipc::here()?, pid: std::process::id() as i64 })
        }

        #[cfg(test)]
        pub fn with(ipc: Ipc, pid: i64) -> Desk {
            Desk { ipc, pid }
        }

        fn list(&self, what: &str) -> Vec<Value> {
            self.ipc.request(what).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
        }

        /// Pyr's window, while it's there (not hidden to the tray).
        pub fn window(&self) -> Option<Win> {
            let all = self.list("j/clients");
            let aside = |c: &Value| c["title"].as_str().is_some_and(|t| t.ends_with(super::ASIDE));
            let mine = || all.iter().filter(|c| c["pid"].as_i64() == Some(self.pid) && c["mapped"] != false && c["xwayland"] != true && !aside(c));
            let c = mine().find(|c| c["title"] == "Pyr").or_else(|| mine().next())?;
            let two = |k: &str| Some((c[k][0].as_i64()? as i32, c[k][1].as_i64()? as i32));
            // (A number since 0.42, of how; before that, yes or no.)
            let filling = c["fullscreen"].as_i64().map_or(c["fullscreen"] == true, |n| n != 0);
            Some(Win {
                at: two("at")?,
                size: two("size")?,
                floating: c["floating"] == true,
                pinned: c["pinned"] == true,
                filling,
                monitor: c["monitor"].as_i64().unwrap_or(-1),
                address: c["address"].as_str()?.to_string(),
            })
        }

        /// Each monitor, and the part of it that windows have (bars aside): its left, top, right and bottom, in points.
        pub fn rooms(&self) -> Vec<(i64, [i32; 4])> {
            let room = |m: &Value| {
                let n = |v: &Value| v.as_f64();
                let (x, y, w, h, k) = (n(&m["x"])?, n(&m["y"])?, n(&m["width"])?, n(&m["height"])?, n(&m["scale"]).filter(|k| *k > 0.0)?);
                // (Turned on its side, what's across is down. The bars: at its left, top, right and bottom.)
                let (w, h) = if m["transform"].as_i64().unwrap_or(0) % 2 == 1 { (h, w) } else { (w, h) };
                let bar = |i: usize| m["reserved"][i].as_f64().unwrap_or(0.0);
                let r = [x + bar(0), y + bar(1), x + w / k - bar(2), y + h / k - bar(3)];
                Some((m["id"].as_i64()?, r.map(|v| v.round() as i32)))
            };
            self.list("j/monitors").iter().filter_map(room).collect()
        }

        /// Asks for what of `want` it isn't yet. True: it's all so, and nothing was asked. None: there's no telling.
        pub fn ask(&self, want: Want) -> Option<bool> {
            let w = self.window()?;
            let a = &w.address;
            let mut so = true;
            // (In its config's words where that's Lua, else in its own: whichever it takes.)
            let mut say = |does: &str, how: String, old: String| {
                so = false;
                let took = |what: String| self.ipc.request(&what).is_ok_and(|r| r.trim() == "ok");
                let _ = took(format!("dispatch hl.dsp.window.{does}({{ {how}, window = 'address:{a}' }})")) || took(format!("dispatch {old}address:{a}"));
            };
            let on = |yes: bool| format!("action = '{}'", if yes { "on" } else { "off" });
            let (floating, filling) = match want {
                Want::Floating { filling, .. } => (true, filling),
                Want::Tiled { filling } => (false, filling),
                Want::Pinned(on) => (w.floating, w.filling && !on),
            };
            if w.filling && filling && w.floating == floating {
                return Some(true);
            }
            // (Out of that first: in it, it takes neither a tile nor a size.)
            if w.filling {
                say("fullscreen_state", "internal = 0, client = 0".into(), "fullscreenstate 0 0,".into());
            }
            let near = |a: (i32, i32), b: (i32, i32)| (a.0 - b.0).abs() <= 1 && (a.1 - b.1).abs() <= 1;
            match want {
                Want::Floating { at, size, pinned, .. } => {
                    if !w.floating {
                        say("float", on(true), "setfloating ".into());
                    }
                    let sized = w.floating && near(w.size, size) && !w.filling;
                    if !sized {
                        say("resize", format!("x = {}, y = {}", size.0, size.1), format!("resizewindowpixel exact {} {},", size.0, size.1));
                    }
                    // (Made another size, it keeps its middle: its corner's wherever that leaves it.)
                    if !sized || !near(w.at, at) {
                        say("move", format!("x = {}, y = {}", at.0, at.1), format!("movewindowpixel exact {} {},", at.0, at.1));
                    }
                    if w.pinned != pinned {
                        say("pin", on(pinned), "pin ".into());
                    }
                }
                Want::Tiled { .. } => {
                    if w.pinned {
                        say("pin", on(false), "pin ".into());
                    }
                    if w.floating {
                        say("float", on(false), "settiled ".into());
                    }
                }
                Want::Pinned(pinned) => {
                    if w.pinned != pinned {
                        say("pin", on(pinned), "pin ".into());
                    }
                }
            }
            if filling {
                say("fullscreen_state", "internal = 1, client = 1".into(), "fullscreenstate 1 1,".into());
            }
            Some(so)
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::io::{Read, Write};
    use std::os::unix::net::UnixListener;
    use std::sync::Arc;

    use parking_lot::Mutex;

    use super::*;
    use crate::hotkey::wayland::hyprland::Ipc;

    /// A window on a stand-in Hyprland: where it is, how big, and the rest; the least it may be.
    struct Its {
        at: (i32, i32),
        size: (i32, i32),
        floating: bool,
        pinned: bool,
        full: i32,
        least: (i32, i32),
        heard: Vec<String>,
    }

    /// Hyprland's socket, with one window of Pyr's and one of something else's: `lua`, as 0.57.2 answers (asked in
    /// Dec 2026), or as before 0.55.
    fn stand_in(lua: bool, name: &str) -> (Desk, Arc<Mutex<Its>>) {
        let dir = std::env::temp_dir().join(format!("pyr-hypr-win-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let listener = UnixListener::bind(dir.join(".socket.sock")).unwrap();
        let its = Arc::new(Mutex::new(Its { at: (22, 40), size: (1876, 1018), floating: false, pinned: false, full: 0, least: (300, 380), heard: Vec::new() }));
        let kept = its.clone();
        std::thread::spawn(move || {
            for s in listener.incoming() {
                let Ok(mut s) = s else { return };
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let mut w = kept.lock();
                let reply = match req.as_str() {
                    "j/clients" => format!(
                        r#"[{{"address":"0xaaa","mapped":true,"at":[0,0],"size":[900,900],"floating":false,"monitor":0,"title":"Pyr","pid":7,"xwayland":false,"pinned":false,"fullscreen":0}},
                            {{"address":"0xbbb","mapped":true,"at":[{},{}],"size":[{},{}],"floating":{},"monitor":1,"title":"Pyr","pid":4242,"xwayland":false,"pinned":{},"fullscreen":{}}}]"#,
                        w.at.0, w.at.1, w.size.0, w.size.1, w.floating, w.pinned, w.full
                    ),
                    "j/monitors" => r#"[{"id":0,"width":1920,"height":1080,"x":0,"y":0,"reserved":[0,26,0,0],"scale":1.0,"transform":0},
                                        {"id":1,"width":2160,"height":3840,"x":1920,"y":0,"reserved":[0,0,10,0],"scale":1.5,"transform":1}]"#
                        .to_string(),
                    _ => {
                        let said = req.strip_prefix("dispatch ").unwrap_or("").to_string();
                        let is_lua = said.starts_with("hl.dsp.window.");
                        if is_lua != lua || !said.contains("address:0xbbb") {
                            if lua { "error: ')' expected near 'exact'".to_string() } else { "Invalid dispatcher".to_string() }
                        } else {
                            let numbers: Vec<i32> = said.split("address:").next().unwrap().split(|c: char| !c.is_ascii_digit() && c != '-').filter_map(|n| n.parse().ok()).collect();
                            let does = |lua: &str, old: &str| said.starts_with(&format!("hl.dsp.window.{lua}(")) || said.starts_with(old);
                            let off = said.contains("action = 'off'");
                            if does("fullscreen_state", "fullscreenstate ") {
                                w.full = numbers[0];
                            } else if (does("float", "setfloating ") || said.starts_with("settiled ")) && w.full == 0 {
                                w.floating = !off && !said.starts_with("settiled ");
                                if w.floating { (w.at, w.size) = ((480, 210), (960, 660)) } else { (w.at, w.size) = ((22, 40), (1876, 1018)) }
                            } else if does("resize", "resizewindowpixel exact ") && w.full == 0 {
                                // (About its middle, and no smaller than its program has it be.)
                                let size = (numbers[0].max(w.least.0), numbers[1].max(w.least.1));
                                w.at = (w.at.0 + (w.size.0 - size.0) / 2, w.at.1 + (w.size.1 - size.1) / 2);
                                w.size = size;
                            } else if does("move", "movewindowpixel exact ") {
                                w.at = (numbers[0], numbers[1]);
                            } else if does("pin", "pin ") && w.full == 0 && w.floating {
                                w.pinned = if lua { !off } else { !w.pinned };
                            } else {
                                panic!("what's this: {said}");
                            }
                            "ok".to_string()
                        }
                    }
                };
                w.heard.push(req);
                drop(w);
                let _ = s.write_all(reply.as_bytes());
            }
        });
        (Desk::with(Ipc { dir }, 4242), its)
    }

    /// Folded out of its tile, it floats where it's told and as big; opened out, it's back in it; and floating before, as it
    /// floated. In both of Hyprland's languages.
    #[test]
    fn hyprland_gives_the_window_its_size_and_place() {
        for (lua, name) in [(true, "lua"), (false, "own")] {
            let (desk, its) = stand_in(lua, name);
            let was = desk.window().unwrap();
            assert_eq!((was.at, was.size, was.floating, was.pinned, was.filling, was.monitor), ((22, 40), (1876, 1018), false, false, false, 1), "{name}: its own, not another Pyr's");
            // (The one on its side is as wide as it's high; its bar's on its right.)
            assert_eq!(desk.rooms(), [(0, [0, 26, 1920, 1080]), (1, [1920, 0, 1920 + 2560 - 10, 1440])]);
            let slim = Want::Floating { at: (1558, 40), size: (340, 660), pinned: true, filling: false };
            let tiled = Want::Tiled { filling: false };
            assert_eq!(desk.ask(slim), Some(false));
            let w = desk.window().unwrap();
            assert_eq!((w.at, w.size, w.floating, w.pinned), ((1558, 40), (340, 660), true, true), "{name}");
            let said = its.lock().heard.len();
            assert_eq!(desk.ask(slim), Some(true), "{name}: nothing more to ask");
            assert_eq!(its.lock().heard.len(), said + 1);
            // Moved since by hand: that's all that's asked.
            its.lock().at = (100, 100);
            assert_eq!((desk.ask(slim), desk.ask(slim)), (Some(false), Some(true)));
            // Back in its tile, over nothing.
            assert_eq!((desk.ask(tiled), desk.ask(tiled)), (Some(false), Some(true)));
            let w = desk.window().unwrap();
            assert_eq!((w.at, w.size, w.floating, w.pinned), ((22, 40), (1876, 1018), false, false), "{name}");
            // Its program hasn't said yet how small it may be: not so till it has, and then it is.
            its.lock().least = (960, 600);
            assert_eq!((desk.ask(slim), desk.ask(slim)), (Some(false), Some(false)));
            its.lock().least = (300, 380);
            assert_eq!((desk.ask(slim), desk.ask(slim)), (Some(false), Some(true)), "{name}");
            // Maximized with the desktop's keys, it's out of that first.
            its.lock().full = 1;
            assert!(desk.window().unwrap().filling);
            let full = Want::Floating { at: (300, 100), size: (1280, 800), pinned: false, filling: false };
            assert_eq!((desk.ask(full), desk.ask(full)), (Some(false), Some(true)));
            let w = desk.window().unwrap();
            assert_eq!((w.at, w.size, w.floating, w.pinned, w.filling), ((300, 100), (1280, 800), true, false, false), "{name}");
            // Kept over the others, and that's all: it's where it is, as big as it is.
            assert_eq!((desk.ask(Want::Pinned(true)), desk.ask(Want::Pinned(true))), (Some(false), Some(true)));
            let w = desk.window().unwrap();
            assert_eq!((w.at, w.size, w.floating, w.pinned), ((300, 100), (1280, 800), true, true), "{name}");
            assert_eq!((desk.ask(Want::Pinned(false)), desk.ask(Want::Pinned(false))), (Some(false), Some(true)));
            // One that's maximized is out of that to be pinned, and is let be when it's not to be.
            its.lock().full = 1;
            assert_eq!(desk.ask(Want::Pinned(false)), Some(true));
            assert_eq!((desk.ask(Want::Pinned(true)), desk.ask(Want::Pinned(true))), (Some(false), Some(true)));
            let w = desk.window().unwrap();
            assert_eq!((w.size, w.pinned, w.filling), ((1280, 800), true, false), "{name}");
            // The full window was maximized in its tile: it's back in that, and maximized over it, whoever maximized it first.
            let filling = Want::Tiled { filling: true };
            for already in [0, 1] {
                its.lock().full = already;
                assert_eq!((desk.ask(filling), desk.ask(filling)), (Some(false), Some(true)), "{name}");
                assert!(its.lock().full == 1 && !its.lock().floating && !its.lock().pinned, "{name}");
                (its.lock().floating, its.lock().full) = (true, 0);
            }
        }
        // Nobody there.
        assert_eq!(Desk::with(Ipc { dir: "/nowhere".into() }, 1).ask(Want::Tiled { filling: false }), None);
    }
}
