//! (Pyr, 0.16.24) The graphics card went away under the window (its driver was restarted, Windows took it
//! back, or it had no memory left for something): when it's opened again, and when that's given up on.
//! Apart from winit and wgpu, so Pyr's app can have its tests among its own (Cargo won't run a vendored
//! crate's).

use std::time::{Duration, Instant};

/// Between one try and the next: at once the first time, then this, and twice as long each time...
const FIRST: Duration = Duration::from_millis(250);
/// ...up to this.
const LONGEST: Duration = Duration::from_secs(2);
/// Tried for this long (a driver being updated is away for ten seconds or so).
const PATIENCE: Duration = Duration::from_secs(30);
/// Gone this many times in `LATELY`, opening it again isn't helping.
const TOO_OFTEN: usize = 8;
const LATELY: Duration = Duration::from_secs(60);

/// What to do about it now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Nothing: it's there.
    There,
    /// Open it.
    Open,
    /// Not yet: in this long.
    Wait(Duration),
    /// It won't come back this way.
    GiveUp,
}

#[derive(Default)]
pub struct Away {
    /// When it went, how many tries haven't worked, and when the next one's due.
    gone: Option<(Instant, u32, Instant)>,
    /// When it went, lately.
    times: Vec<Instant>,
}

impl Away {
    pub fn is(&self) -> bool {
        self.gone.is_some()
    }

    /// It's just gone.
    pub fn went(&mut self, now: Instant) {
        self.times.retain(|t| now.duration_since(*t) < LATELY);
        self.times.push(now);
        self.gone = Some((now, 0, now));
    }

    pub fn next(&self, now: Instant) -> Next {
        let Some((since, tries, due)) = self.gone else {
            return Next::There;
        };
        if self.times.len() >= TOO_OFTEN || (tries > 0 && now.duration_since(since) >= PATIENCE) {
            Next::GiveUp
        } else if now >= due {
            Next::Open
        } else {
            Next::Wait(due - now)
        }
    }

    /// It couldn't be opened just now.
    pub fn failed(&mut self, now: Instant) {
        if let Some((_, tries, due)) = &mut self.gone {
            *due = now + (FIRST * 2u32.pow((*tries).min(8))).min(LONGEST);
            *tries += 1;
        }
    }

    /// It's open again. How long it was away.
    pub fn back(&mut self, now: Instant) -> Duration {
        self.gone
            .take()
            .map_or(Duration::ZERO, |(since, ..)| now.duration_since(since))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_opened_at_once_then_less_and_less_often_then_given_up_on() {
        let t = Instant::now();
        let mut a = Away::default();
        assert_eq!(a.next(t), Next::There);
        a.went(t);
        assert_eq!(a.next(t), Next::Open, "at once");
        // Back at the first try, as it nearly always is.
        assert_eq!(a.back(t + Duration::from_millis(80)), Duration::from_millis(80));
        assert_eq!((a.is(), a.next(t)), (false, Next::There));
        // A driver that's being updated: tried again and again, waiting a little longer each time.
        let mut now = t + Duration::from_secs(5);
        a.went(now);
        let (from, mut waits) = (now, Vec::new());
        loop {
            match a.next(now) {
                Next::Open => a.failed(now),
                Next::Wait(d) => {
                    waits.push(d.as_millis());
                    now += d;
                }
                n => {
                    assert_eq!(n, Next::GiveUp);
                    break;
                }
            }
        }
        assert_eq!(waits[..5], [250, 500, 1000, 2000, 2000]);
        let tried = now.duration_since(from);
        assert!((PATIENCE..PATIENCE + LONGEST).contains(&tried), "given up on after {tried:?}");
    }

    #[test]
    fn one_that_keeps_going_is_given_up_on_and_one_that_goes_now_and_then_isnt() {
        let t = Instant::now();
        let mut a = Away::default();
        for i in 0..TOO_OFTEN as u64 {
            let now = t + Duration::from_secs(i);
            a.went(now);
            if i + 1 < TOO_OFTEN as u64 {
                assert_eq!(a.next(now), Next::Open, "gone {} times", i + 1);
                a.back(now);
            } else {
                assert_eq!(a.next(now), Next::GiveUp);
            }
        }
        // Once every half a minute, all evening: opened again each time.
        let mut a = Away::default();
        for i in 0..400 {
            let now = t + Duration::from_secs(i * 30);
            a.went(now);
            assert_eq!(a.next(now), Next::Open);
            a.back(now);
        }
    }
}
