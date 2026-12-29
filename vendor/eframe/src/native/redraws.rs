//! (Pyr, 0.16.24) Which windows are to be drawn, how and when: what `run.rs` does about it, apart from
//! winit so it can be tried by itself.
//!
//! Before this, a window's redraw was asked of winit and the event loop then polled until it came.
//! Windows sends none to a window that's hidden (Pyr in the tray), so the loop went round and round, a
//! whole core of the processor, until something else happened; and a minimized window was laid out and
//! painted as often as one in front of you. Now:
//!
//! - the loop sleeps till the next thing that's due, whatever the system (as it has on Wayland since
//!   0.16.21): a redraw that comes wakes it;
//! - a window nobody can see (minimized, or hidden on Windows) has the app run without painting, a few
//!   times a second at most, or almost at once when something happened (asked for by another thread: a
//!   message, someone joining the call), so its sounds, title and notices are as prompt as ever;
//! - a redraw that never comes has the app run anyway (`MISSED`), as on Wayland since 0.16.21;
//! - a window whose only news is new pictures on textures it's showing is painted again as it was,
//!   without the app being run (see `again`);
//! - a window being moved about isn't laid out for each step: it looks the same wherever it is. The app's
//!   run once it rests (`moved`);
//! - the pointer going over a window with no button down has it laid out sixty times a second at most, not
//!   for each move (`pointed`).

use std::collections::HashMap;
use std::hash::Hash;
use std::time::{Duration, Instant};

/// How long a window waits for the redraw asked for before the app's run without it, as eframe 0.37
/// has it (egui#5136).
pub const MISSED: Duration = Duration::from_millis(250);
/// How often the app's run at most for a window nobody can see,
const UNSEEN: Duration = Duration::from_millis(250);
/// and when something has happened.
const UNSEEN_SOON: Duration = Duration::from_millis(50);
/// How long a window that's been moved is where it is before the app's run to know of it.
const RESTED: Duration = Duration::from_millis(60);
/// How long after the app was last run it's run for the pointer having moved on, no button down.
const POINTED: Duration = Duration::from_millis(16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sight {
    /// It's on the screen, as far as can be told.
    Seen,
    /// Minimized or hidden.
    Unseen,
    /// There's no such window (any more).
    Gone,
}

/// What a window's redraw is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draw {
    /// The app's run, and the window painted.
    Run,
    /// The app's run, and nothing painted: nobody can see it.
    RunUnseen,
    /// Painted again as it was, with the app's new pictures.
    Again,
    /// Nothing: only new pictures, and nobody can see them.
    Nothing,
}

#[derive(Default)]
struct One {
    /// When the app's to be run,
    run_at: Option<Instant>,
    /// and whether that's for something that happened.
    soon: bool,
    /// When it's rested where it was moved to, if it isn't moved again by then.
    rested_at: Option<Instant>,
    /// When the app was last run and the window painted.
    ran: Option<Instant>,
    /// When it's to be painted again as it is.
    again_at: Option<Instant>,
    /// What the redraw that was asked of winit is for, till it comes.
    asked_run: bool,
    asked_again: bool,
    /// When the app's run without waiting for it any longer.
    overdue_at: Option<Instant>,
    /// It's been painted (till then it's hidden: eframe shows it with its first frame on it).
    painted: bool,
    /// When the app was last run with nobody seeing it.
    ran_unseen: Option<Instant>,
}

pub struct Redraws<Id> {
    windows: HashMap<Id, One>,
}

/// What's due.
#[derive(Debug, PartialEq, Eq)]
pub struct Due<Id> {
    /// Windows to ask winit for a redraw of.
    pub redraw: Vec<Id>,
    /// Windows to run the app for right now, and whether their redraw is overdue (else: nobody can see
    /// them).
    pub run: Vec<(Id, bool)>,
    /// When there's something to do next.
    pub wake: Option<Instant>,
}

impl<Id> Default for Redraws<Id> {
    fn default() -> Self {
        Redraws {
            windows: HashMap::default(),
        }
    }
}

fn sooner(a: &mut Option<Instant>, b: Instant) {
    *a = Some(a.map_or(b, |a| a.min(b)));
}

impl<Id: Copy + Eq + Hash> Redraws<Id> {
    /// The app's to be run for this window at `when` (`soon`: something happened).
    pub fn run_at(&mut self, id: Id, when: Instant, soon: bool) {
        let one = self.windows.entry(id).or_default();
        sooner(&mut one.run_at, when);
        one.soon |= soon;
    }

    /// This window was moved, and nothing else: the app's to be run once it stays where it is. (Windows waits
    /// for each step of a drag to be seen to, so laying the window out for every one had it trail behind the
    /// mouse.)
    pub fn moved(&mut self, id: Id, now: Instant) {
        self.windows.entry(id).or_default().rested_at = Some(now + RESTED);
    }

    /// The pointer moved over this window, no button down: all there's to show is what it's over now. (A mouse
    /// says so up to thousands of times a second, and each had the whole window laid out, as often as the
    /// monitor could show it.) What comes meanwhile is seen to with it, and anything else that has the app run
    /// has it run as soon as ever.
    pub fn pointed(&mut self, id: Id, now: Instant) {
        let one = self.windows.entry(id).or_default();
        sooner(&mut one.run_at, one.ran.map_or(now, |t| now.max(t + POINTED)));
    }

    /// This window's to be painted again as it is at `when`.
    pub fn again_at(&mut self, id: Id, when: Instant) {
        sooner(&mut self.windows.entry(id).or_default().again_at, when);
    }

    /// A window's redraw came: what for.
    pub fn came(&mut self, id: Id, sight: Sight, now: Instant) -> Draw {
        let one = self.windows.entry(id).or_default();
        one.overdue_at = None;
        let run = std::mem::take(&mut one.asked_run);
        let again = std::mem::take(&mut one.asked_again);
        // (One the system asked for by itself is painted whatever's thought of it: it's coming back on
        // the screen.)
        let unseen = sight == Sight::Unseen && one.painted && (run || again);
        match (unseen, run || !again) {
            (true, true) => {
                one.ran_unseen = Some(now);
                Draw::RunUnseen
            }
            (true, false) => Draw::Nothing,
            (false, false) => Draw::Again,
            (false, true) => {
                one.ran = Some(now);
                self.painted(id);
                Draw::Run
            }
        }
    }

    /// The app's run and this window painted: whatever pictures were due are on it.
    pub fn painted(&mut self, id: Id) {
        let one = self.windows.entry(id).or_default();
        one.painted = true;
        one.again_at = None;
    }

    /// What's due by `now`, with how each window is.
    pub fn due(&mut self, now: Instant, mut sight: impl FnMut(Id) -> Sight) -> Due<Id> {
        let mut due = Due {
            redraw: Vec::new(),
            run: Vec::new(),
            wake: None,
        };
        let is_due = |t: Option<Instant>| t.is_some_and(|t| t <= now);
        self.windows.retain(|id, one| {
            if is_due(one.rested_at) {
                one.rested_at = None;
                sooner(&mut one.run_at, now);
            }
            if is_due(one.run_at) || is_due(one.again_at) || is_due(one.overdue_at) {
                let sight = match sight(*id) {
                    Sight::Unseen if !one.painted => Sight::Seen,
                    s => s,
                };
                if sight == Sight::Gone {
                    return false;
                }
                let seen = sight == Sight::Seen;
                if is_due(one.run_at) {
                    let every = if one.soon { UNSEEN_SOON } else { UNSEEN };
                    match one.ran_unseen.map(|t| t + every).filter(|t| !seen && *t > now) {
                        Some(later) => one.run_at = Some(later),
                        None => {
                            (one.run_at, one.soon) = (None, false);
                            if seen {
                                one.asked_run = true;
                                one.overdue_at.get_or_insert(now + MISSED);
                                due.redraw.push(*id);
                            } else {
                                one.ran_unseen = Some(now);
                                due.run.push((*id, false));
                            }
                        }
                    }
                }
                if is_due(one.again_at) {
                    one.again_at = None;
                    if seen {
                        one.asked_again = true;
                        if !due.redraw.contains(id) {
                            due.redraw.push(*id);
                        }
                    }
                }
                if is_due(one.overdue_at) {
                    one.overdue_at = None;
                    if seen {
                        due.run.push((*id, true));
                    }
                }
            }
            true
        });
        due.wake = self
            .windows
            .values()
            .flat_map(|o| [o.run_at, o.rested_at, o.again_at, o.overdue_at])
            .flatten()
            .min();
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Sight::{Gone, Seen, Unseen};

    const W: u32 = 1;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// A window that's been painted once.
    fn painted(t: Instant) -> Redraws<u32> {
        let mut r = Redraws::default();
        r.run_at(W, t, false);
        assert_eq!(r.due(t, |_| Seen).redraw, [W]);
        assert_eq!(r.came(W, Seen, t), Draw::Run);
        r
    }

    #[test]
    fn it_sleeps_till_whats_due() {
        let t = Instant::now();
        let mut r = painted(t);
        assert_eq!(r.due(t, |_| Seen), Due { redraw: vec![], run: vec![], wake: None });
        r.run_at(W, t + ms(30), false);
        r.run_at(W, t + ms(80), false);
        assert_eq!(r.due(t, |_| Seen).wake, Some(t + ms(30)), "the sooner of the two");
        assert_eq!(r.due(t + ms(30), |_| Seen).redraw, [W]);
        assert_eq!(r.came(W, Seen, t + ms(31)), Draw::Run);
        assert_eq!(r.due(t + ms(80), |_| Seen), Due { redraw: vec![], run: vec![], wake: None });
    }

    /// Only new pictures: painted again as it is. Anything to lay out: the app's run, once for both.
    #[test]
    fn new_pictures_dont_run_the_app() {
        let t = Instant::now();
        let mut r = painted(t);
        r.again_at(W, t + ms(16));
        assert_eq!(r.due(t + ms(16), |_| Seen).redraw, [W]);
        assert_eq!(r.came(W, Seen, t + ms(17)), Draw::Again);
        r.again_at(W, t + ms(33));
        r.run_at(W, t + ms(33), true);
        assert_eq!(r.due(t + ms(33), |_| Seen).redraw, [W], "asked for once");
        assert_eq!(r.came(W, Seen, t + ms(34)), Draw::Run);
        // One that was due while the app ran is on the window already.
        r.again_at(W, t + ms(40));
        r.painted(W);
        assert_eq!(r.due(t + ms(50), |_| Seen), Due { redraw: vec![], run: vec![], wake: None });
        // A redraw the system asks for by itself: the app's run, as ever.
        assert_eq!(r.came(W, Seen, t + ms(60)), Draw::Run);
    }

    /// Dragged across the screen: the app isn't run for each step, but once it's let go of. What it asks for
    /// itself meanwhile, it gets.
    #[test]
    fn a_window_being_moved_isnt_laid_out_for_each_step() {
        let t = Instant::now();
        let mut r = painted(t);
        // Two seconds of a gaming mouse.
        for i in 0..1000 {
            let now = t + ms(i * 2);
            r.moved(W, now);
            assert_eq!(r.due(now, |_| Seen), Due { redraw: vec![], run: vec![], wake: Some(now + RESTED) });
        }
        let last = t + ms(1998);
        r.run_at(W, last + ms(10), false);
        assert_eq!(r.due(last + ms(10), |_| Seen).redraw, [W], "an animation goes on");
        assert_eq!(r.came(W, Seen, last + ms(11)), Draw::Run);
        assert_eq!(r.due(last + RESTED, |_| Seen).redraw, [W], "it's told where it is now");
        assert_eq!(r.came(W, Seen, last + RESTED), Draw::Run);
        assert_eq!(r.due(last + ms(500), |_| Seen), Due { redraw: vec![], run: vec![], wake: None }, "once");
    }

    /// The pointer going about over the window: seen to at once after a rest, then sixty times a second at most.
    /// A click among it isn't kept waiting.
    #[test]
    fn the_pointer_going_about_is_seen_to_sixty_times_a_second() {
        let start = Instant::now();
        let mut r = painted(start);
        let t = start + ms(500);
        let mut runs = Vec::new();
        // A tenth of a second of a gaming mouse.
        for i in 0..100 {
            let now = t + ms(i);
            r.pointed(W, now);
            if r.due(now, |_| Seen).redraw == [W] {
                assert_eq!(r.came(W, Seen, now), Draw::Run);
                runs.push(i);
            }
        }
        assert_eq!(runs, [0, 16, 32, 48, 64, 80, 96]);
        // Where it stopped is seen to as well,
        assert_eq!(r.due(t + ms(100), |_| Seen).wake, Some(t + ms(112)));
        // and a click before that has it run at once.
        r.run_at(W, t + ms(101), false);
        assert_eq!(r.due(t + ms(101), |_| Seen).redraw, [W]);
        assert_eq!(r.came(W, Seen, t + ms(101)), Draw::Run);
        assert_eq!(r.due(t + ms(112), |_| Seen), Due { redraw: vec![], run: vec![], wake: None }, "for both");
    }

    /// Minimized, or hidden in the tray: the app's run a few times a second, nothing's painted, and
    /// something that happened is seen to almost at once.
    #[test]
    fn a_window_nobody_sees_rests() {
        let t = Instant::now();
        let mut r = painted(t);
        // An animation that wants every frame, for ten seconds.
        let mut runs = 0;
        for i in 0..625 {
            let now = t + ms(i * 16);
            r.run_at(W, now, false);
            r.again_at(W, now);
            let d = r.due(now, |_| Unseen);
            assert!(d.redraw.is_empty(), "nothing's asked of the system, which sends a hidden window no redraw");
            assert!(d.run.iter().all(|x| *x == (W, false)));
            runs += d.run.len();
        }
        assert!((36..=41).contains(&runs), "{runs} times in ten seconds");
        // A message comes, right after one of those.
        let now = t + ms(20_000);
        r.run_at(W, now, false);
        assert_eq!(r.due(now, |_| Unseen).run, [(W, false)]);
        r.run_at(W, now + ms(10), true);
        let d = r.due(now + ms(10), |_| Unseen);
        assert_eq!((d.run.len(), d.wake), (0, Some(now + UNSEEN_SOON)));
        assert_eq!(r.due(now + UNSEEN_SOON, |_| Unseen).run, [(W, false)]);
        // Back on the screen: painted right away, and the app's run for it.
        r.run_at(W, now + ms(60), false);
        assert_eq!(r.due(now + ms(60), |_| Seen).redraw, [W]);
        assert_eq!(r.came(W, Seen, now + ms(61)), Draw::Run);
    }

    /// Minimized between asking for a redraw and its coming; and one the system sends as it comes back.
    #[test]
    fn a_redraw_that_comes_as_its_minimized() {
        let t = Instant::now();
        let mut r = painted(t);
        r.run_at(W, t, false);
        r.due(t, |_| Seen);
        assert_eq!(r.came(W, Unseen, t), Draw::RunUnseen);
        r.again_at(W, t);
        r.due(t, |_| Seen);
        assert_eq!(r.came(W, Unseen, t), Draw::Nothing);
        assert_eq!(r.came(W, Unseen, t), Draw::Run, "the system's own");
    }

    /// A window's hidden till its first frame: that one's painted all the same.
    #[test]
    fn the_first_frame_is_painted() {
        let t = Instant::now();
        let mut r = Redraws::default();
        r.run_at(W, t, false);
        let d = r.due(t, |_| Unseen);
        assert_eq!((d.redraw, d.run), (vec![W], vec![]));
        assert_eq!(r.came(W, Unseen, t), Draw::Run);
        r.run_at(W, t, false);
        assert_eq!(r.due(t, |_| Unseen).run, [(W, false)]);
    }

    /// A redraw that doesn't come (a window on another of Hyprland's workspaces): the app runs without.
    #[test]
    fn a_redraw_that_never_comes() {
        let t = Instant::now();
        let mut r = painted(t);
        r.run_at(W, t, false);
        let d = r.due(t, |_| Seen);
        assert_eq!((d.redraw, d.wake), (vec![W], Some(t + MISSED)));
        assert_eq!(r.due(t + ms(249), |_| Seen).run, []);
        assert_eq!(r.due(t + MISSED, |_| Seen).run, [(W, true)]);
        assert_eq!(r.due(t + MISSED, |_| Seen), Due { redraw: vec![], run: vec![], wake: None }, "once");
        // It comes at last: the app's run and painted.
        assert_eq!(r.came(W, Seen, t + ms(900)), Draw::Run);
        // One that was only for new pictures isn't waited for.
        r.again_at(W, t + ms(1000));
        assert_eq!(r.due(t + ms(1000), |_| Seen), Due { redraw: vec![W], run: vec![], wake: None });
    }

    #[test]
    fn a_closed_window_is_forgotten() {
        let t = Instant::now();
        let mut r = painted(t);
        r.run_at(W, t, false);
        assert_eq!(r.due(t, |_| Gone), Due { redraw: vec![], run: vec![], wake: None });
        assert!(r.windows.is_empty());
    }
}
