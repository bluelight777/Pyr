//! Pyr's own little films, that go round and round behind things with no sound (0.16.29: Pyr Casino's lobby). What plays
//! them is what plays a film in a conversation; here there's nothing to fetch, and no speakers.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use parking_lot::Mutex;

use super::mp4::{self, Film, Piece};
use super::player::{Player, State};
use super::{Bytes, Trouble};
use crate::state::VideoKey;
use crate::video::codec::DecodedFrame;
use crate::{Engine, Shared};

/// A film that's part of Pyr.
pub(super) struct Own(pub(super) &'static [u8]);

impl Bytes for Own {
    fn len(&self) -> u64 {
        self.0.len() as u64
    }
    fn read(&self, at: u64, n: usize) -> Result<Vec<u8>, Trouble> {
        self.0.get(at as usize..at as usize + n).map(<[u8]>::to_vec).ok_or_else(|| Trouble::Broken("past the end".into()))
    }
}

/// How many times over one's written out, so it goes round without stopping to begin again: five seconds of it are a
/// quarter of an hour.
const ROUNDS: usize = 180;
/// Not looked at for this long, it waits; and for this long, what decodes it is let go of.
const WAITS: Duration = Duration::from_millis(1_500);
const GONE: Duration = Duration::from_secs(6);

fn now() -> u64 {
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);
    START.elapsed().as_millis() as u64
}

/// One that's going round. Dropped, it stops.
pub struct Scene {
    /// Its pictures' key: `Engine::video_frame` has the one that's up.
    pub key: VideoKey,
    player: Arc<Mutex<Option<Player>>>,
    looked: Arc<AtomicU64>,
    once: bool,
    shared: Arc<Shared>,
}

impl Scene {
    /// It's on the screen: say so each time it's drawn. (Not told for a while, the window's away, or it's scrolled off: it
    /// waits, then lets go of all it holds, whether anybody asks after it or not.) Whether it's still there to be shown.
    pub fn look(&self) -> bool {
        self.looked.store(now(), Ordering::Relaxed);
        let player = self.player.lock();
        let Some(p) = player.as_ref() else { return false };
        match p.seen().state {
            State::Failed(_) => false,
            // (One that's played once stays at its last picture.)
            State::Over if self.once => true,
            State::Over => {
                p.play(true);
                true
            }
            _ => true,
        }
    }

    /// How far into it it is, in seconds, from when its first picture's up (none before, and where it can't be played).
    pub fn at(&self) -> Option<f64> {
        let seen = self.player.lock().as_ref()?.seen();
        (!matches!(seen.state, State::Starting | State::Failed(_))).then_some(seen.at as f64 / 1e6)
    }

    /// On to `at` seconds into it.
    pub fn go(&self, at: f64) {
        if let Some(p) = self.player.lock().as_ref() {
            p.go_to((at * 1e6) as i64);
        }
    }

    /// It can't be played here, or has been let go of.
    pub fn failed(&self) -> bool {
        self.player.lock().as_ref().is_none_or(|p| matches!(p.seen().state, State::Failed(_)))
    }

    /// It's been let go of (nobody looked at it for a while).
    pub fn gone(&self) -> bool {
        self.player.lock().is_none()
    }
}

impl Drop for Scene {
    fn drop(&mut self) {
        self.player.lock().take();
        self.shared.films.remove(self.key);
    }
}

impl Engine {
    /// Sets one of Pyr's own films going round.
    pub fn play_scene(&self, film: &'static [u8]) -> Result<Scene, Trouble> {
        self.play_rounds(film, ROUNDS)
    }

    /// Plays one of them once, from its beginning: its last picture stays up ([`Scene::at`]).
    pub fn play_scene_once(&self, film: &'static [u8]) -> Result<Scene, Trouble> {
        self.play_rounds(film, 1)
    }

    fn play_rounds(&self, film: &'static [u8], times: usize) -> Result<Scene, Trouble> {
        let own = Arc::new(Own(film));
        let film = Arc::new(round_and_round(mp4::read(own.as_ref())?, times));
        let key = super::sent::next_key();
        let store = self.shared.films.clone();
        let (player, looked) = (Arc::new(Mutex::new(None::<Player>)), Arc::new(AtomicU64::new(now())));
        let (slot, seen) = (Arc::downgrade(&player), looked.clone());
        let show = move |p: super::video::Picture, colors| {
            // (Held here while nobody's looking: nothing's decoded past the few that are ahead.)
            loop {
                let away = Duration::from_millis(now().saturating_sub(seen.load(Ordering::Relaxed)));
                let slot = slot.upgrade()?;
                if away < WAITS {
                    break;
                }
                if away > GONE {
                    slot.lock().take();
                    return None;
                }
                drop(slot);
                std::thread::sleep(Duration::from_millis(60));
            }
            store.put_quietly(key, DecodedFrame { width: p.width, height: p.height, i420: p.i420 }, colors)
        };
        // (It doesn't ask for the window to be painted for each of its pictures: whoever shows it draws at a pace of its own, and takes whichever's up. Two
        // of them, each at its own times, had it painted forty-eight times a second for them alone.)
        *player.lock() = Some(Player::start(film, own, 0, 0.0, show, || (), || None));
        Ok(Scene { key, player, looked, once: times == 1, shared: self.shared.clone() })
    }
}

/// `film` so many times over: the same pieces of the file, each time round later.
fn round_and_round(mut film: Film, times: usize) -> Film {
    let long = film.length;
    if let Some(t) = &mut film.picture {
        let once: Vec<Piece> = t.pieces.clone();
        for n in 1..times as i64 {
            t.pieces.extend(once.iter().map(|p| Piece { when: p.when + n * long, ..*p }));
        }
    }
    film.sound = None;
    film.length = long * times as i64;
    film
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: &[u8] = include_bytes!("../../tests/media/small.mp4");

    /// Round and round, it's the same film each time: every time round begins with a picture that's whole, right where the
    /// one before it ends.
    #[test]
    fn a_film_goes_round() {
        let once = mp4::read(&Own(SMALL)).unwrap();
        let n = once.picture.as_ref().unwrap().pieces.len();
        let film = round_and_round(once.clone(), 4);
        assert_eq!(film.length, 4 * once.length);
        assert!(film.sound.is_none());
        let t = film.picture.unwrap();
        assert_eq!(t.pieces.len(), 4 * n);
        for r in 0..4 {
            let (a, b) = (&once.picture.as_ref().unwrap().pieces, &t.pieces[r * n..(r + 1) * n]);
            assert!(b[0].key);
            assert!(a.iter().zip(b).all(|(a, b)| (a.at, a.len, a.key) == (b.at, b.len, b.key) && b.when == a.when + r as i64 * once.length));
        }
    }
}
