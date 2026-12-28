//! Development builds: a film of the window as it draws it, each of its frames (`PYR_DEV_FILM=<folder>`). Photographed from outside, a window that draws a hundred and twenty
//! frames a second comes to twenty.
//!
//! A file called `go` in the folder starts it: how many seconds, and which part of the window (left, top, how wide and how high, in the screen's dots): `5 0 0 1200 900`. Its
//! pictures are written once it's over, `0000.jpg` and on, and after them `when.txt`: when each was drawn, in milliseconds from the first.
//!
//! `12 all` films every window Pyr has in compact mode for as long (0.17.3), each by itself: `pyr-0001234.jpg` is Pyr's own as it was drawn 12.34 ms in, `share1-0001250.jpg` that
//! of a share that's out. And `moves.txt` says where each of them was all the while, and the mouse (a line each time that's something else: when, whose, left, top, width, height).
//! `tools/film-windows.py` puts them together as they stood on the screen.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant};

use eframe::egui::{self, Event, UserData, ViewportCommand};

/// A picture on its way to being small: when it was drawn, which part of it's wanted, all of it, and how many there are of these.
type Raw = (f64, [usize; 4], Arc<egui::ColorImage>, Arc<AtomicUsize>);

struct Film {
    since: Instant,
    long: Duration,
    part: [usize; 4],
    /// Asked for and not come yet; and come, and not small yet: each is fourteen megabytes till then.
    due: usize,
    big: Arc<AtomicUsize>,
    to: mpsc::Sender<Raw>,
}

#[derive(Default)]
struct Kept {
    looked: Option<Instant>,
    film: Option<Film>,
}

fn dir() -> Option<&'static PathBuf> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| std::env::var_os("PYR_DEV_FILM").map(PathBuf::from)).as_ref()
}

/// One window's picture: whose, and when it was drawn (milliseconds).
#[derive(Clone)]
struct Shot {
    whose: String,
    at: f64,
}

/// A film of all the windows there are.
struct All {
    since: Instant,
    long: Duration,
    /// When each of them was last asked for its picture: sixty a second and a few are enough.
    asked: HashMap<String, f64>,
    due: usize,
    big: Arc<AtomicUsize>,
    to: mpsc::Sender<(Shot, Arc<egui::ColorImage>)>,
}

static ALL: Mutex<Option<All>> = Mutex::new(None);
/// What the mouse did in one of them: when, in whose, what, and where in it (its own pixels).
static MOUSE: Mutex<Vec<(f64, String, &'static str, f32, f32)>> = Mutex::new(Vec::new());

fn all(secs: f64, dir: &std::path::Path) {
    let (since, long) = (Instant::now(), Duration::from_secs_f64(secs));
    let (to, from) = mpsc::channel::<(Shot, Arc<egui::ColorImage>)>();
    let (from, big) = (Arc::new(Mutex::new(from)), Arc::<AtomicUsize>::default());
    // (Written as they come: a few megabytes a second, and none of it kept.)
    for _ in 0..6 {
        let (from, big, dir) = (from.clone(), big.clone(), dir.to_path_buf());
        std::thread::spawn(move || {
            loop {
                let got = from.lock().ok().and_then(|f| f.recv().ok());
                let Some((shot, image)) = got else { break };
                let dots: Vec<u8> = image.pixels.iter().flat_map(|c| [c.r(), c.g(), c.b()]).collect();
                let [w, h] = image.size;
                drop(image);
                big.fetch_sub(1, Ordering::AcqRel);
                let mut jpeg = Vec::new();
                if image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 93).encode(&dots, w as u32, h as u32, image::ExtendedColorType::Rgb8).is_ok() {
                    let _ = std::fs::write(dir.join(format!("{}-{:07}.jpg", shot.whose, (shot.at * 100.0) as u32)), jpeg);
                }
            }
        });
    }
    if let Ok(mut m) = MOUSE.lock() {
        m.clear();
    }
    let dir = dir.to_path_buf();
    std::thread::spawn(move || {
        let (mut said, mut last) = (String::new(), HashMap::<String, String>::new());
        while since.elapsed() < long {
            let t = since.elapsed().as_secs_f64() * 1000.0;
            let (windows, hand) = crate::popped::seen_now();
            let mut now: HashMap<String, String> = windows.into_iter().map(|(n, r)| (n, format!("{} {} {} {}", r.min.x, r.min.y, r.width(), r.height()))).collect();
            if let Some(p) = hand {
                now.insert("hand".into(), format!("{:.1} {:.1}", p.x, p.y));
            }
            for (n, at) in &now {
                if last.get(n) != Some(at) {
                    let _ = writeln!(said, "{t:.2} {n} {at}");
                }
            }
            for n in last.keys().filter(|n| !now.contains_key(*n)) {
                let _ = writeln!(said, "{t:.2} {n} gone");
            }
            last = now;
            std::thread::sleep(Duration::from_millis(3));
        }
        if let Ok(m) = MOUSE.lock() {
            for (t, whose, what, x, y) in m.iter() {
                let _ = writeln!(said, "{t:.2} mouse {whose} {what} {x:.1} {y:.1}");
            }
        }
        let _ = std::fs::write(dir.join("moves.txt"), said);
    });
    if let Ok(mut a) = ALL.lock() {
        *a = Some(All { since, long, asked: HashMap::new(), due: 0, big, to });
    }
}

/// At the start of each frame of any of Pyr's windows: `whose` it is.
pub fn window(ctx: &egui::Context, whose: &str) {
    if dir().is_none() {
        return;
    }
    let Ok(mut all) = ALL.lock() else { return };
    let Some(film) = all.as_mut() else { return };
    // (Whichever window's drawn first gets them all.)
    let came: Vec<(Shot, Arc<egui::ColorImage>)> = ctx.input(|i| {
        let shot = |e: &Event| match e {
            Event::Screenshot { user_data, image, .. } => user_data.data.as_ref().and_then(|d| d.downcast_ref::<Shot>()).map(|s| (s.clone(), image.clone())),
            _ => None,
        };
        i.raw.events.iter().filter_map(shot).collect()
    });
    for c in came {
        film.due = film.due.saturating_sub(1);
        film.big.fetch_add(1, Ordering::AcqRel);
        let _ = film.to.send(c);
    }
    let gone = film.since.elapsed();
    if gone < film.long {
        let at = gone.as_secs_f64() * 1000.0;
        let ppp = ctx.pixels_per_point();
        let (pos, pressed, released) = ctx.input(|i| (i.pointer.latest_pos(), i.pointer.any_pressed(), i.pointer.any_released()));
        if let (Some(p), Ok(mut m)) = (pos, MOUSE.lock()) {
            let (x, y) = (p.x * ppp, p.y * ppp);
            if pressed || released || m.iter().rev().find(|l| l.1 == whose).is_none_or(|l| (l.3, l.4) != (x, y)) {
                m.push((at, whose.into(), if pressed { "press" } else if released { "release" } else { "at" }, x, y));
            }
        }
        if film.due + film.big.load(Ordering::Acquire) < 64 && film.asked.get(whose).is_none_or(|t| at - t > 11.0) {
            film.due += 1;
            film.asked.insert(whose.into(), at);
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(UserData::new(Shot { whose: whose.into(), at })));
        }
        ctx.request_repaint();
    } else if film.due == 0 || gone > film.long + Duration::from_secs(3) {
        *all = None;
    } else {
        ctx.request_repaint();
    }
}

/// At the start of each of the window's frames.
pub fn step(ctx: &egui::Context) {
    window(ctx, "pyr");
    static KEPT: Mutex<Kept> = Mutex::new(Kept { looked: None, film: None });
    let Some(dir) = dir() else { return };
    let Ok(mut kept) = KEPT.lock() else { return };
    if kept.film.is_none() {
        if kept.looked.is_some_and(|t| t.elapsed() < Duration::from_millis(100)) {
            return;
        }
        kept.looked = Some(Instant::now());
        ctx.request_repaint_after(Duration::from_millis(120));
        let Ok(go) = std::fs::read_to_string(dir.join("go")) else { return };
        let _ = std::fs::remove_file(dir.join("go"));
        if let Some(secs) = go.trim().strip_suffix("all").and_then(|s| s.trim().parse().ok()) {
            all(secs, dir);
            ctx.request_repaint();
            return;
        }
        let n: Vec<f64> = go.split_whitespace().filter_map(|w| w.parse().ok()).collect();
        let [secs, x, y, w, h] = n[..] else { return };
        kept.film = Some(Film { since: Instant::now(), long: Duration::from_secs_f64(secs), part: [x, y, w, h].map(|v| v as usize), due: 0, big: Arc::default(), to: small(dir.clone()) });
    }
    let Some(film) = &mut kept.film else { return };
    mouse(ctx);
    let came: Vec<(f64, Arc<egui::ColorImage>)> = ctx.input(|i| {
        let shot = |e: &Event| match e {
            Event::Screenshot { user_data, image, .. } => user_data.data.as_ref().and_then(|d| d.downcast_ref::<f64>()).map(|t| (*t, image.clone())),
            _ => None,
        };
        i.raw.events.iter().filter_map(shot).collect()
    });
    for (t, image) in came {
        film.due = film.due.saturating_sub(1);
        film.big.fetch_add(1, Ordering::AcqRel);
        let _ = film.to.send((t, film.part, image, film.big.clone()));
    }
    if film.since.elapsed() < film.long {
        let t = film.since.elapsed().as_secs_f64() * 1000.0;
        // (With more of them than can be kept up with, some are left out rather than all the PC's memory taken.)
        if film.due + film.big.load(Ordering::Acquire) < 48 {
            film.due += 1;
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(UserData::new(t)));
        }
        ctx.request_repaint();
    } else if film.due == 0 || film.since.elapsed() > film.long + Duration::from_secs(3) {
        // (Its sender goes with it, and that's the end of the pictures for whoever makes them small.)
        kept.film = None;
    } else {
        ctx.request_repaint();
    }
}

/// The mouse, drawn where it is while a film's being made: a picture of the window hasn't got one in it.
fn mouse(ctx: &egui::Context) {
    use eframe::egui::{Color32, Shape, Stroke, vec2};
    let Some(at) = ctx.pointer_latest_pos() else { return };
    let to = |v: &[(f32, f32)]| v.iter().map(|(x, y)| at + vec2(*x, *y) * 1.25).collect::<Vec<_>>();
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Debug, egui::Id::new("film-mouse")));
    p.add(Shape::closed_line(to(&[(0.0, 0.0), (0.0, 16.5), (3.8, 13.0), (6.4, 19.0), (9.2, 17.8), (6.6, 12.0), (11.8, 12.0)]), Stroke::new(2.6f32, Color32::from_rgb(20, 16, 14))));
    p.add(Shape::convex_polygon(to(&[(3.0, 11.0), (6.4, 19.0), (9.2, 17.8), (5.8, 10.0)]), Color32::WHITE, Stroke::NONE));
    p.add(Shape::convex_polygon(to(&[(0.0, 0.0), (0.0, 16.5), (4.4, 12.4), (11.8, 12.0)]), Color32::WHITE, Stroke::NONE));
}

/// Makes pictures small as they come, several at a time, and writes them all once there are no more.
fn small(dir: PathBuf) -> mpsc::Sender<Raw> {
    let (to, from) = mpsc::channel::<Raw>();
    let (from, done, left) = (Arc::new(Mutex::new(from)), Arc::new(Mutex::new(Vec::<(f64, Vec<u8>)>::new())), Arc::new(AtomicUsize::new(8)));
    for _ in 0..8 {
        let (from, done, left, dir) = (from.clone(), done.clone(), left.clone(), dir.clone());
        std::thread::spawn(move || {
            loop {
                let got = from.lock().ok().and_then(|f| f.recv().ok());
                let Some((t, [x, y, w, h], image, big)) = got else { break };
                let (w, h) = (w.min(image.size[0].saturating_sub(x)), h.min(image.size[1].saturating_sub(y)));
                let mut dots = Vec::with_capacity(w * h * 3);
                for row in 0..h {
                    dots.extend(image.pixels[(y + row) * image.size[0] + x..][..w].iter().flat_map(|c| [c.r(), c.g(), c.b()]));
                }
                drop(image);
                big.fetch_sub(1, Ordering::AcqRel);
                let mut jpeg = Vec::new();
                if image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 94).encode(&dots, w as u32, h as u32, image::ExtendedColorType::Rgb8).is_ok()
                    && let Ok(mut d) = done.lock()
                {
                    d.push((t, jpeg));
                }
            }
            if left.fetch_sub(1, Ordering::AcqRel) == 1
                && let Ok(mut d) = done.lock()
            {
                d.sort_by(|a, b| a.0.total_cmp(&b.0));
                let first = d.first().map_or(0.0, |p| p.0);
                for (i, (_, jpeg)) in d.iter().enumerate() {
                    let _ = std::fs::write(dir.join(format!("{i:04}.jpg")), jpeg);
                }
                let when: String = d.iter().map(|(t, _)| format!("{:.2}\n", t - first)).collect();
                let _ = std::fs::write(dir.join("when.txt"), when);
            }
        });
    }
    to
}
