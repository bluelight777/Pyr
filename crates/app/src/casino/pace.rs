//! How often a table or a game is drawn (0.16.29).
//!
//! Every page of the casino's was laid out and painted as often as the screen can show it, whether anything on it moved or not: a hundred and nineteen
//! times a second for an empty blackjack table on a fast screen, a third of a processor. While something's going on it still is. Once nobody's touched
//! anything, nothing's come from the server and nothing's moved for a little, thirty a second is plenty for what's left: a clock, a light, people
//! breathing.

use std::time::{Duration, Instant};

/// Thirty frames a second, as a wait to ask egui for (it takes a frame's time off one, 16.7 ms).
pub const PACE: Duration = Duration::from_millis(50);
/// As often as the screen can, as a wait. (Not nothing: that'd be something moving, see [`Stirred::look`].)
pub const QUICK: Duration = Duration::from_millis(17);
/// What's still that long is at rest.
const SETTLES: Duration = Duration::from_secs(3);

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
