//! How often a table or a game is drawn (0.16.29).
//!
//! Every page of the casino's was laid out and painted as often as the screen can show it, whether anything on it moved or not: a hundred and nineteen
//! times a second for an empty blackjack table on a fast screen, a third of a processor. While something's going on it still is. Once nobody's touched
//! anything, nothing's come from the server and nothing's moved for a little, thirty a second is plenty for what's left: a clock, a light, people
//! breathing.

use std::time::{Duration, Instant};

/// Thirty frames a second, as a wait to ask egui for (it takes a frame's time off one, 16.7 ms).
pub const PACE: Duration = Duration::from_millis(50);
/// And sixty.
pub const SIXTY: Duration = Duration::from_millis(33);
/// As often as the screen can, as a wait. (Not nothing: that'd be something moving, see [`Stirred::look`].)
pub const QUICK: Duration = Duration::from_millis(17);
/// What's still that long is at rest.
const SETTLES: Duration = Duration::from_secs(3);

/// Has the page drawn again in `wait` (as egui counts one). At rest it's laid out on the beat the pictures on it are moved on by (`images::next_beat`, sixty a second), and at thirty
/// a second on every other one, the same for every page there is: a film on it has the window painted then anyway, and four pages side by side, each at its own time, had the window
/// laid out seventy times a second where thirty would do.
///
/// It's begun as much before the beat as it takes ([`crate::images::took`]), so it's done on it. Begun on it, every other picture of a film was a layout's time late, and those between,
/// painted with nothing laid out, weren't: on a screen that has two frames to a picture they were up for one of them and three, by turns. (An outside reader, Dec 26.)
pub fn ask(ctx: &eframe::egui::Context, wait: Duration) {
    let frame = Duration::try_from_secs_f32(ctx.input(|i| i.predicted_dt)).unwrap_or_default();
    ctx.request_repaint_after(on_the_beat(crate::images::clock() + crate::images::took(), wait, frame));
}

/// `wait`, from `clock` on, to the beat it's nearest to. (`clock`: as late as it'll be when what's asked for now would be done. `frame`: what's taken off a wait.)
fn on_the_beat(clock: f64, wait: Duration, frame: Duration) -> Duration {
    let left = wait.saturating_sub(frame);
    // (As often as the screen can.)
    if left < Duration::from_millis(14) {
        return wait;
    }
    // (It's asked for some way into a frame that began on a beat, or a little after.)
    // (One that's laid out between two of those it's to be on, because somebody touched something, is on the very next.)
    if left < Duration::from_millis(25) {
        return frame + crate::images::beat_in(clock, left - Duration::from_millis(13), 1);
    }
    frame + crate::images::beat_in(clock, left.saturating_sub(Duration::from_millis(29)), 2)
}

/// The time it is (`time`, egui's) on the beat this page is laid out on, sixty to the second: the nearest one to now.
pub fn beat(time: f64) -> f64 {
    nearest(time, crate::images::clock())
}

/// (`clock`: that's what the beats are counted by.)
fn nearest(time: f64, clock: f64) -> f64 {
    time + (clock * 60.0).round() / 60.0 - clock
}

/// When something last went on in the window.
#[derive(Default)]
pub struct Stirred {
    at: Option<Instant>,
    /// What the server had said by then (`PokerState::heard`).
    heard: u64,
    /// How many frames one after another were asked for at once.
    running: u32,
}

impl Stirred {
    /// At the start of each frame: whether anything's going on. Somebody pointed at something or pressed something; the server said something of its
    /// casino's (`heard` went up); or a thing on the page is moving: it goes on asking for the next frame at once. (Pyr has a frame drawn every other
    /// second whatever happens, each server's connection looked at, and whatever's asked for at once is drawn twice.)
    pub fn look(&mut self, ctx: &eframe::egui::Context, now: Instant, heard: u64) {
        self.running = if ctx.requested_repaint_last_pass() { self.running + 1 } else { 0 };
        let touched = ctx.input(|i| !i.raw.events.is_empty() || i.pointer.any_down());
        if touched || self.running > 2 || self.heard != heard {
            self.at = Some(now);
        }
        self.heard = heard;
    }

    /// How soon a page is to be drawn again: `moving` while something's going on or was just now, `still` at rest.
    pub fn next(&self, now: Instant, moving: Duration, still: Duration) -> Duration {
        if self.at.is_none_or(|t| now.duration_since(t) < SETTLES) { moving } else { still }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{self, Event, pos2};

    /// (Dec 29) Laid out a little early or a little late, a page at rest is a sixtieth of a second further each time: whoever moves on it doesn't falter.
    #[test]
    fn each_beat_is_as_long_as_the_last() {
        let late = [0.0, 0.003, -0.002, 0.0061, 0.001, -0.004, 0.0, 0.0075, -0.0075, 0.002];
        // (egui's time and the beats' began at different moments.)
        let at: Vec<f64> = (0..200).map(|i| (12.0 + i as f64 / 60.0 + late[i % late.len()], i)).map(|(clock, _)| nearest(clock - 3.217, clock)).collect();
        for w in at.windows(2) {
            assert!((w[1] - w[0] - 1.0 / 60.0).abs() < 1e-9, "{w:?}");
        }
    }

    /// A page at rest is laid out on every other beat (a slot, with its own lights, on each), however far into a frame it asks for it; one that moves, as often as the screen can.
    #[test]
    fn a_page_at_rest_is_laid_out_on_the_beat() {
        let frame = Duration::from_secs_f32(egui::RawInput::default().predicted_dt);
        // (From one that's between the two, it's back with the others.)
        for (wait, from, beats) in [(PACE, 7_000.0, 2.0), (PACE, 7_001.0, 1.0), (Duration::from_millis(33), 7_000.0, 1.0), (Duration::from_millis(33), 7_001.0, 1.0)] {
            for into in [0.1, 1.0, 4.0, 9.0, 12.0] {
                let clock = from / 60.0 + into / 1000.0;
                let at = clock + (on_the_beat(clock, wait, frame) - frame).as_secs_f64();
                assert!((at * 60.0 - (from + beats)).abs() < 0.01, "{wait:?}, asked for {into} ms into frame {from}: {} beats on", at * 60.0 - from);
            }
        }
        assert_eq!(on_the_beat(12.345, QUICK, frame), QUICK);
        // It's done on the beat, however long it takes: it's begun that much before.
        for took in [0.0, 0.003, 0.0085, 0.0135] {
            for (wait, beats) in [(PACE, 2.0), (SIXTY, 1.0)] {
                // (One's done on beat 7,000 and is laid out again: it asks two thousandths into that.)
                let begun = 7_000.0 / 60.0 - took + 0.0005;
                let asks = begun + 0.002;
                let done = asks + (on_the_beat(asks + took, wait, frame) - frame).as_secs_f64() + took;
                assert!((done * 60.0 - (7_000.0 + beats)).abs() < 0.01, "{wait:?}, taking {took} s: done {} beats on", done * 60.0 - 7_000.0);
            }
        }
    }

    /// A page at rest is drawn thirty times a second, one where something's going on as often as it can be. What only waits its turn isn't anything
    /// going on (the page's own wait least of all), nor is a frame somebody asked for once.
    #[test]
    fn a_page_at_rest_is_drawn_less_often() {
        struct Page {
            ctx: egui::Context,
            s: Stirred,
            t0: Instant,
            at: f64,
            heard: u64,
        }
        impl Page {
            /// A frame `after` the last, with `events`; `moving`: something on the page asks for the next at once. How soon the page asks for it.
            fn frame(&mut self, after: f64, events: Vec<Event>, moving: bool) -> Duration {
                self.at += after;
                let (now, mut wait) = (self.t0 + Duration::from_secs_f64(self.at), Duration::ZERO);
                let (s, heard) = (&mut self.s, self.heard);
                let _ = self.ctx.run(egui::RawInput { time: Some(self.at), events, ..Default::default() }, |ctx| {
                    s.look(ctx, now, heard);
                    wait = s.next(now, QUICK, PACE);
                    ctx.request_repaint_after(wait);
                    if moving {
                        ctx.request_repaint();
                    }
                });
                wait
            }

            /// Nothing more happens: it's drawn as often as it can be for a little, and then it's at rest.
            fn rests(&mut self, after: &str) {
                assert_eq!(self.frame(2.0, vec![], false), QUICK, "a little after {after}");
                for _ in 0..3 {
                    assert_eq!(self.frame(1.2, vec![], false), PACE, "long after {after}");
                }
            }
        }
        let mut p = Page { ctx: egui::Context::default(), s: Stirred::default(), t0: Instant::now(), at: 0.0, heard: 0 };
        // (egui asks for a frame or two of its own as it starts.)
        (0..3).for_each(|_| assert_eq!(p.frame(0.01, vec![], false), QUICK));
        assert_eq!(p.frame(0.05, vec![Event::PointerMoved(pos2(10.0, 10.0))], false), QUICK);
        p.rests("the mouse moved");
        p.heard += 1;
        assert_eq!(p.frame(0.05, vec![], false), QUICK);
        p.rests("the server said something");
        // Something that moves for a while; and one frame somebody wanted, for nothing here.
        let drawn: Vec<Duration> = (0..6).map(|_| p.frame(0.01, vec![], true)).collect();
        assert_eq!(drawn[3..], [QUICK; 3], "{drawn:?}");
        (0..2).for_each(|_| assert_eq!(p.frame(0.01, vec![], false), QUICK));
        p.rests("something moved");
        for _ in 0..3 {
            p.ctx.request_repaint();
            (0..3).for_each(|_| assert_eq!(p.frame(0.02, vec![], false), PACE, "a frame asked for once"));
            assert_eq!(p.frame(2.0, vec![], false), PACE);
        }
        // What the waits come to, a frame's time off each.
        let off = Duration::from_secs_f32(egui::RawInput::default().predicted_dt);
        assert!(PACE - off <= Duration::from_millis(34));
        assert!(QUICK > off, "asked for at once, it'd be something moving itself");
    }
}
