//! Where Pyr's window was, for the next time it opens (0.16.29).
//!
//! Gonz, Dec 24, 2026: "If I am in full screen mode (not windowed) and I update, the updated pyr starts in windowed mode. … when updating
//! pyr, keep the same window size and positioning. (in case someone likes it in a small area on one screen)". It was opened 1280 by 800
//! wherever the system put it, every time.
//!
//! So its place is kept a moment after it's moved, made bigger or smaller, or maximized, and the next Pyr's window is there from its first
//! frame: after an update, and any other time. (Compact mode's slim window has a place of its own, `compact.rs`; and while a video, a share or
//! a game is over the whole screen, that's not the window's.)

use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui::{self, Rect, ViewportBuilder, pos2, vec2};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

const FILE: &str = "window.json";
/// It's kept once it's been the same this long (seconds).
const SETTLED: f64 = 0.7;

/// In the screens' own pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    /// Its corner (none where nobody can say: Wayland).
    pub at: Option<[i32; 2]>,
    /// How big what's in it is.
    pub size: [u32; 2],
    /// How many of those a point was there, before Pyr's own zoom.
    pub scale: f32,
    /// Over its whole screen: the corner and the size are what it goes back to.
    #[serde(default)]
    pub maximized: bool,
}

impl Place {
    /// One that could be a window's.
    fn sound(&self) -> bool {
        (200..20_000).contains(&self.size[0]) && (150..20_000).contains(&self.size[1]) && (0.5..=6.0).contains(&self.scale) && self.at.is_none_or(|[x, y]| x.abs() < 100_000 && y.abs() < 100_000)
    }
}

pub fn read(dir: &Path) -> Option<Place> {
    serde_json::from_slice::<Place>(&std::fs::read(dir.join(FILE)).ok()?).ok().filter(Place::sound)
}

fn write(dir: &Path, place: &Place) {
    let Ok(b) = serde_json::to_vec(place) else { return };
    // (Whole or not at all: Pyr may be closed any moment.)
    let new = dir.join(format!("{FILE}.new"));
    if std::fs::write(&new, b).is_ok() {
        let _ = std::fs::rename(&new, dir.join(FILE));
    }
}

/// The window Pyr opens with (`v`), as it was left.
pub fn window(v: ViewportBuilder, was: Option<Place>) -> ViewportBuilder {
    let Some(was) = was else { return v };
    if cfg!(windows) {
        // (Which knows of several screens of different scales: in pixels, as the window's made.)
        eframe::place::open(Some(opens(&was)));
        return v;
    }
    let point = |n: f32| n / was.scale;
    let v = v.with_inner_size(vec2(point(was.size[0] as f32), point(was.size[1] as f32))).with_maximized(was.maximized);
    match was.at {
        Some([x, y]) if on_a_screen([x, y], was.size) => v.with_position(pos2(point(x as f32), point(y as f32))),
        // (On a screen that's not there now: wherever the system puts it.)
        _ => v,
    }
}

#[cfg(not(windows))]
fn on_a_screen([x, y]: [i32; 2], size: [u32; 2]) -> bool {
    crate::compact::on_a_screen(pos2(x as f32, y as f32), vec2(size[0] as f32, size[1] as f32))
}

/// (Windows' own is in `eframe::place`, where the window's made.)
#[cfg(windows)]
fn on_a_screen(_at: [i32; 2], _size: [u32; 2]) -> bool {
    true
}

/// Where a maximized window goes back to (`back`), if that's on the screen it's maximized on (`on`: all of that one); on another, the middle of this one.
/// Dragged to the top of another screen and maximized there, Windows says it goes back to where the drag began, and Pyr would open again on that one.
fn on_this_screen(back: Rect, on: Option<Rect>) -> Rect {
    match on {
        Some(on) if on.is_positive() && !on.expand(1.0).contains(pos2(back.center().x, back.top() + 16.0)) => Rect::from_center_size(on.center(), back.size().min(on.size() * 0.9)),
        _ => back,
    }
}

fn opens(p: &Place) -> eframe::place::Opens {
    eframe::place::Opens { at: p.at, size: p.size, maximized: p.maximized }
}

/// Keeps it.
#[derive(Default)]
pub struct Keeper {
    dir: PathBuf,
    /// As it's kept.
    kept: Option<Place>,
    /// As it is, and since when.
    seen: Option<(Place, f64)>,
    /// What the window last said of itself, so it's only looked at when that's changed.
    said: Option<(Option<Rect>, egui::Vec2, bool, f32)>,
    /// What's to be on the disk, and what's been put there: by one at a time, and always the newest there is, so an older one that was slow isn't what
    /// stays.
    to_write: Arc<Mutex<Option<Place>>>,
    written: Arc<Mutex<Option<Place>>>,
}

/// Puts the newest of them on the disk, if it isn't there.
fn put(dir: &Path, newest: &Mutex<Option<Place>>, written: &Mutex<Option<Place>>) {
    let mut written = written.lock();
    let newest = *newest.lock();
    if let Some(p) = newest.filter(|_| *written != newest) {
        write(dir, &p);
        *written = newest;
    }
}

impl Keeper {
    pub fn new(dir: &Path) -> Keeper {
        Keeper { dir: dir.to_path_buf(), kept: read(dir), ..Default::default() }
    }

    pub fn kept(&self) -> Option<Place> {
        self.kept
    }

    /// Each frame. `other`: the window's not its own just now (the slim one, or something's over the whole screen).
    pub fn look(&mut self, ctx: &egui::Context, other: bool, before_maximized: impl Fn() -> Option<Rect>) {
        let (now, said, away) = ctx.input(|i| {
            let v = i.viewport();
            let inner = v.inner_rect.map_or(i.viewport_rect().size(), |r| r.size());
            (i.time, (v.outer_rect, inner, v.maximized == Some(true), i.pixels_per_point()), v.minimized == Some(true) || v.fullscreen == Some(true))
        });
        if other || away {
            self.seen = None;
            self.said = None;
            return;
        }
        if self.said != Some(said) {
            self.said = Some(said);
            let (outer, inner, maximized, ppp) = said;
            let scale = ctx.native_pixels_per_point().unwrap_or(1.0);
            let px = |v: f32| (v * ppp).round();
            let place = if maximized {
                // (What it goes back to: what the system says that is, or what it was before.)
                let on = outer.map(|r| Rect::from_min_max(pos2(px(r.left()), px(r.top())), pos2(px(r.right()), px(r.bottom()))));
                match (before_maximized().map(|r| on_this_screen(r, on)), self.kept.or(self.seen.map(|s| s.0))) {
                    (Some(r), _) => Place { at: Some([r.left().round() as i32, r.top().round() as i32]), size: [r.width().round() as u32, r.height().round() as u32], scale, maximized },
                    (None, Some(was)) => Place { maximized, ..was },
                    (None, None) => Place { at: None, size: [px(crate::compact::FULL.x) as u32, px(crate::compact::FULL.y) as u32], scale, maximized },
                }
            } else {
                Place { at: outer.map(|r| [px(r.left()) as i32, px(r.top()) as i32]), size: [px(inner.x) as u32, px(inner.y) as u32], scale, maximized }
            };
            if place.sound() && self.seen.is_none_or(|(p, _)| p != place) {
                self.seen = Some((place, now));
            }
        }
        let Some((place, since)) = self.seen.filter(|(p, _)| Some(*p) != self.kept) else { return };
        if now - since < SETTLED {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(SETTLED - (now - since) + 0.02));
            return;
        }
        self.kept = Some(place);
        if cfg!(windows) {
            eframe::place::open(Some(opens(&place)));
        }
        // (Never the disk in a frame.)
        *self.to_write.lock() = Some(place);
        let (dir, newest, written) = (self.dir.clone(), self.to_write.clone(), self.written.clone());
        let _ = std::thread::Builder::new().name("pyr-window-place".into()).spawn(move || put(&dir, &newest, &written));
    }

    /// Pyr's closing: moved just before that, it's kept too.
    pub fn leave(&mut self) {
        if let Some((place, _)) = self.seen.filter(|(p, _)| Some(*p) != self.kept) {
            self.kept = Some(place);
            *self.to_write.lock() = Some(place);
            put(&self.dir, &self.to_write, &self.written);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window at `outer` (pixels) on a screen of 150%.
    fn input(time: f64, outer: Rect, maximized: bool, minimized: bool) -> egui::RawInput {
        let points = Rect::from_min_max((outer.min.to_vec2() / 1.5).to_pos2(), (outer.max.to_vec2() / 1.5).to_pos2());
        let mut i = egui::RawInput { time: Some(time), screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), points.size())), ..Default::default() };
        let v = i.viewports.entry(egui::ViewportId::ROOT).or_default();
        (v.outer_rect, v.inner_rect, v.maximized, v.minimized, v.native_pixels_per_point) = (Some(points), Some(points), Some(maximized), Some(minimized), Some(1.5));
        i
    }

    /// Moved, sized, maximized: kept once it's settled, and the next Pyr opens like that; what it was before it was maximized is what it goes
    /// back to; and out of the way it's as it was.
    #[test]
    fn the_window_is_where_it_was_left() {
        let dir = std::env::temp_dir().join(format!("pyr-place-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ctx = egui::Context::default();
        let mut k = Keeper::new(&dir);
        assert_eq!((k.kept(), read(&dir)), (None, None));
        let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x, y), vec2(w, h));
        let mut time = 0.0;
        let mut show = |k: &mut Keeper, r: Rect, max: bool, min: bool, other: bool, own: Option<Rect>, secs: f64| {
            for _ in 0..(secs / 0.1).round() as usize {
                time += 0.1;
                let _ = ctx.run(input(time, r, max, min), |ctx| k.look(ctx, other, || own));
            }
        };
        let small = at(-900.0, 30.0, 630.0, 450.0);
        show(&mut k, small, false, false, false, None, 0.5);
        assert_eq!(k.kept(), None, "it's still being moved, for all anybody knows");
        show(&mut k, small, false, false, false, None, 0.6);
        let want = Place { at: Some([-900, 30]), size: [630, 450], scale: 1.5, maximized: false };
        assert_eq!(k.kept(), Some(want));
        // Minimized, or somebody else's, it's where it was.
        show(&mut k, at(-32000.0, -32000.0, 300.0, 200.0), false, true, false, None, 2.0);
        show(&mut k, at(0.0, 0.0, 360.0, 700.0), false, false, true, None, 2.0);
        assert_eq!(k.kept(), Some(want));
        // Maximized: what Windows says it goes back to; where nobody can say, what it was.
        show(&mut k, at(0.0, 0.0, 2560.0, 1600.0), true, false, false, Some(at(100.0, 50.0, 1200.0, 900.0)), 1.0);
        assert_eq!(k.kept(), Some(Place { at: Some([100, 50]), size: [1200, 900], scale: 1.5, maximized: true }));
        show(&mut k, small, false, false, false, None, 1.0);
        show(&mut k, at(0.0, 0.0, 2560.0, 1600.0), true, false, false, None, 1.0);
        assert_eq!(k.kept(), Some(Place { maximized: true, ..want }));
        // It's on the disk by then; and one that's moved and closed at once is as well.
        for _ in 0..100 {
            if read(&dir) == k.kept() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(read(&dir), k.kept());
        show(&mut k, at(15.0, 30.0, 1200.0, 900.0), false, false, false, None, 0.2);
        k.leave();
        assert_eq!(read(&dir), Some(Place { at: Some([15, 30]), size: [1200, 900], scale: 1.5, maximized: false }));
        assert_eq!(Keeper::new(&dir).kept(), k.kept());
        // One that's nonsense isn't believed.
        for bad in [&b"not that"[..], br#"{"at":[0,0],"size":[3,3],"scale":1.0}"#, br#"{"at":[0,0],"size":[900,700],"scale":0.0}"#] {
            std::fs::write(dir.join(FILE), bad).unwrap();
            assert_eq!(read(&dir), None);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Off Windows it's the builder that's told, in points.
    #[test]
    #[cfg(not(windows))]
    fn the_next_window_opens_there() {
        let v = window(ViewportBuilder::default(), Some(Place { at: Some([300, 150]), size: [1500, 900], scale: 1.5, maximized: true }));
        assert_eq!((v.inner_size, v.position, v.maximized), (Some(vec2(1000.0, 600.0)), Some(pos2(200.0, 100.0)), Some(true)));
        assert_eq!(window(ViewportBuilder::default().with_inner_size(vec2(1280.0, 800.0)), None).inner_size, Some(vec2(1280.0, 800.0)));
    }

    #[test]
    fn a_window_opens_where_it_was_if_that_is_still_there() {
        use eframe::place::{Opens, fitted};
        let two = [[0, 0, 2560, 1440], [2560, -200, 4480, 880]];
        let how = |at: Option<[i32; 2]>, size: [u32; 2]| fitted(Opens { at, size, maximized: false }, &two);
        assert_eq!(how(Some([100, 100]), [1280, 800]), (Some([100, 100]), [1280, 800]));
        assert_eq!(how(Some([3000, -150]), [1280, 800]), (Some([3000, -150]), [1280, 800]), "on the second one, over the first's top");
        // Hanging off the side a little is where it was; on a screen that's gone, it's wherever the system has it.
        assert_eq!(how(Some([-300, 50]), [1280, 800]).0, Some([-300, 50]));
        assert_eq!(how(Some([5000, 100]), [1280, 800]), (None, [1280, 800]));
        assert_eq!(how(Some([100, 1500]), [1280, 800]).0, None, "its top's under the screen");
        assert_eq!(how(None, [1280, 800]).0, None);
        // From a bigger screen: no bigger than the one that's there now.
        assert_eq!(how(Some([0, 0]), [3840, 2100]).1, [2560, 1440]);
        assert_eq!(fitted(Opens { at: None, size: [900, 700], maximized: true }, &[]), (None, [900, 700]));
        // With its own screen gone it's as big as the main one lets it be, whichever's told of first.
        let small_first = [[-1280, 0, 0, 720], [0, 0, 2560, 1440]];
        assert_eq!(fitted(Opens { at: Some([5000, 0]), size: [1900, 1200], maximized: false }, &small_first), (None, [1900, 1200]));
    }

    /// Maximized on another screen than the one it goes back to: it opens on the one it was on.
    #[test]
    fn a_maximized_window_is_kept_on_its_own_screen() {
        let rect = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x, y), vec2(w, h));
        let (first, second) = (rect(0.0, 0.0, 2560.0, 1400.0), rect(2560.0, 0.0, 1920.0, 1040.0));
        let back = rect(300.0, 200.0, 1280.0, 800.0);
        assert_eq!(on_this_screen(back, Some(first)), back);
        assert_eq!(on_this_screen(back, None), back);
        let moved = on_this_screen(back, Some(second));
        assert!(second.contains_rect(moved) && moved.size() == back.size(), "{moved:?}");
        // (One too big for it is made to fit.)
        let big = on_this_screen(rect(10.0, 10.0, 2500.0, 1300.0), Some(second));
        assert!(second.contains_rect(big) && big.width() > 1700.0, "{big:?}");
    }
}
