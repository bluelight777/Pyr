//! Stand-ins for a Wayland desktop, for the tests: Hyprland's own socket (what `hyprctl` talks to),
//! and a compositor on the other end of a Wayland socket.

use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use parking_lot::Mutex;

use super::wayland::hyprland::Ipc;

/// Waits up to five seconds for it: whether it came.
pub fn until(what: &dyn Fn() -> bool) -> bool {
    let t = Instant::now();
    while !what() && t.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(20));
    }
    what()
}

/// The binds there: (keys, what the list says it's for).
pub type Binds = Arc<Mutex<Vec<(String, String)>>>;

/// A stand-in for Hyprland's socket. Its config Hyprland's own language (`lua` false: as before
/// 0.55, with no `p` flag): its binds listed as `hyprctl binds -j` lists them. Or Lua, as 0.57.2
/// answers (asked the same things in Dec 2026): `keyword` unknown, `eval` taken, a bind's list
/// saying nothing of its shortcut but in its description. Every request written down, and its
/// binds there.
pub fn hyprland(lua: bool) -> (Ipc, Arc<Mutex<Vec<String>>>, Binds) {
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
                    binds.retain(|(_, what)| !what.starts_with("Pyr: ") || !super::wayland::hyprland::names(what, &old));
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
    (Ipc { dir }, heard, binds)
}

/// What the stand-in compositor's told to do.
pub enum Do {
    /// The last shortcut asked for, pressed or let go.
    Press,
    LetGo,
    /// These, by their whole names ("pyr:pyr-key-code75"), all at once.
    PressOf(Vec<String>),
    LetGoOf(Vec<String>),
    /// Its idle clock: nothing touched for as long as was asked, or something just now.
    Quiet,
    Touched,
    /// It ends the connection.
    HangUp,
}

/// What it says to whoever asks for a shortcut that's somebody else's (Hyprland's own words).
pub const TAKEN: &str = "Combination is taken";

/// A stand-in's end of a connection: what it was asked, and what tells it what to do.
pub type End = (Arc<Mutex<Vec<String>>>, mpsc::Sender<Do>);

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

/// What the stand-in offers: (its number, interface, version).
const OFFERS: [(u32, &str, u32); 3] = [(5, "wl_seat", 7), (7, "hyprland_global_shortcuts_manager_v1", 1), (9, "ext_idle_notifier_v1", 2)];

/// A stand-in compositor on its end of a Wayland socket, on a thread of its own. Its registry offers a
/// seat, Hyprland's global shortcuts and the idle clock; what's asked of it is written down as the
/// protocol has it (its wire: each message the object, the size and the request, then its arguments);
/// and it does what it's told.
pub fn wayland(s: UnixStream) -> End {
    wayland_where(s, Arc::default())
}

/// The same, where these shortcuts are taken already: it ends the connection of whoever asks for one
/// of them, as Hyprland does.
pub fn wayland_where(mut s: UnixStream, taken: Arc<Mutex<Vec<String>>>) -> End {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let (tx, rx) = mpsc::channel::<Do>();
    let h = heard.clone();
    s.set_read_timeout(Some(Duration::from_millis(20))).unwrap();
    std::thread::spawn(move || {
        let (mut registry, mut manager, mut notifier, mut clock) = (0u32, 0u32, 0u32, 0u32);
        let mut shortcuts: Vec<(u32, String)> = Vec::new();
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
                    // wl_display.get_registry: what there is.
                    registry = u(&b, &mut at);
                    for (name, interface, version) in OFFERS {
                        let mut a = name.to_ne_bytes().to_vec();
                        a.extend(arg_str(interface));
                        a.extend_from_slice(&version.to_ne_bytes());
                        out.extend(msg(registry, 0, &a));
                    }
                } else if obj == registry && op == 0 {
                    // wl_registry.bind: name, interface, version, new id.
                    let (name, iface, version, id) = (u(&b, &mut at), string(&b, &mut at), u(&b, &mut at), u(&b, &mut at));
                    h.lock().push(format!("bind {name} {iface} v{version}"));
                    match name {
                        7 => manager = id,
                        9 => notifier = id,
                        _ => {}
                    }
                } else if obj == manager && op == 0 {
                    // register_shortcut: new id, id, app id, description, trigger.
                    let id = u(&b, &mut at);
                    let (sid, app, desc, trig) = (string(&b, &mut at), string(&b, &mut at), string(&b, &mut at), string(&b, &mut at));
                    h.lock().push(format!("register {app}:{sid} ({desc}; {trig})"));
                    if taken.lock().contains(&format!("{app}:{sid}")) {
                        // wl_display.error: which object, the code, and why; and that's the end of it.
                        let mut a = manager.to_ne_bytes().to_vec();
                        a.extend_from_slice(&0u32.to_ne_bytes());
                        a.extend(arg_str(TAKEN));
                        out.extend(msg(1, 0, &a));
                        let _ = s.write_all(&out);
                        return;
                    }
                    shortcuts.push((id, format!("{app}:{sid}")));
                } else if obj == notifier && (op == 1 || op == 2) {
                    // get_idle_notification, get_input_idle_notification: new id, after how long, seat.
                    clock = u(&b, &mut at);
                    h.lock().push(format!("a clock for {} ms{}", u(&b, &mut at), if op == 2 { ", by what's touched" } else { "" }));
                } else if shortcuts.iter().any(|(id, _)| *id == obj) && op == 0 {
                    h.lock().push(format!("destroy {obj}"));
                    shortcuts.retain(|(id, _)| *id != obj);
                    out.extend(msg(1, 1, &obj.to_ne_bytes()));
                } else {
                    h.lock().push(format!("? {obj}.{op}"));
                }
            }
            while let Ok(d) = rx.try_recv() {
                // (pressed and released: when, in three parts)
                let when: Vec<u8> = [0u32, 1, 2].iter().flat_map(|x| x.to_ne_bytes()).collect();
                let last = shortcuts.last().map_or(0, |(id, _)| *id);
                let of = |names: Vec<String>| names.iter().filter_map(|n| shortcuts.iter().find(|(_, s)| s == n)).map(|(id, _)| *id).collect::<Vec<u32>>();
                match d {
                    Do::Press => out.extend(msg(last, 0, &when)),
                    Do::LetGo => out.extend(msg(last, 1, &when)),
                    Do::PressOf(names) => of(names).into_iter().for_each(|id| out.extend(msg(id, 0, &when))),
                    Do::LetGoOf(names) => of(names).into_iter().for_each(|id| out.extend(msg(id, 1, &when))),
                    Do::Quiet => out.extend(msg(clock, 0, &[])),
                    Do::Touched => out.extend(msg(clock, 1, &[])),
                    Do::HangUp => return,
                }
            }
            if !out.is_empty() && s.write_all(&out).is_err() {
                return;
            }
        }
    });
    (heard, tx)
}
