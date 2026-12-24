//! A film sent in a conversation: its parts asked of the server as they're wanted, its first picture, and
//! a player for it.
//!
//! Till someone plays it, only what its first picture takes is fetched (one of its parts, or two: a
//! recording says what's in it at its end), and in a call no faster than leaves the call its room. Played,
//! it comes as fast as it can.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use parking_lot::Mutex;
use pyr_proto::sealed::DM_FILE_PART_BYTES;

use super::mp4::Film;
use super::player::{Player, Speaker};
use super::{Bytes, Parts, Peek, Trouble, peek};
use crate::audio::device::OutputDevice;
use crate::state::VideoKey;
use crate::video::codec::DecodedFrame;
use crate::{Engine, Shared};

/// Films' pictures are kept with the videos of a call, by keys of their own: this "track", and a number
/// for each film.
pub const TRACK: u8 = 200;

/// How fast one that nobody's playing comes in a call: a part in about three seconds.
const EASY: u64 = 3 << 20;

/// A card's picture is this many pixels across at most.
const CARD: u32 = 960;

/// A film's own key.
pub(super) fn next_key() -> VideoKey {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    VideoKey { session: NEXT.fetch_add(1, Ordering::Relaxed), track: TRACK }
}

/// A film sent in a conversation, open here. Dropped, what's come of it goes.
pub struct Sent {
    pub parts: Arc<Parts>,
    /// Its pictures' key: `Engine::video_frame` has the one that's up.
    pub key: VideoKey,
    /// Someone's playing it.
    playing: Arc<AtomicBool>,
    shared: Arc<Shared>,
}

impl Sent {
    /// Play was pressed: what's still to come of it comes as fast as it can.
    pub fn hurry(&self) {
        self.playing.store(true, Ordering::Relaxed);
    }
}

impl Drop for Sent {
    fn drop(&mut self) {
        self.parts.stop();
        self.shared.films.remove(self.key);
    }
}

impl Engine {
    /// Opens a film sent in a conversation on this server, by its file's id. Nothing's fetched yet.
    pub fn open_film(&self, server: &str, file_id: &str) -> Result<Arc<Sent>, String> {
        let shared = &self.shared;
        let size = {
            let st = shared.state.read_recursive();
            let s = st.server(server).ok_or("Not connected to that server.")?;
            let a = s.logs.values().flat_map(|l| l.messages.iter()).flat_map(|m| m.attachments.iter()).find(|a| a.id == file_id && a.parts > 0).ok_or("That file isn't here.")?;
            if a.expired {
                return Err("That file has expired: files are kept 7 days.".into());
            }
            a.size
        };
        let (file_key, ids) = shared.sealed.lock().doc(file_id).ok_or("That file can't be opened here.")?;
        if ids.len() as u64 != pyr_proto::sealed::part_count(size) {
            return Err("That file can't be opened here.".into());
        }
        let h = shared.servers.lock().get(server).cloned().ok_or("Not connected to that server.")?;
        let playing = Arc::new(AtomicBool::new(false));
        let (ids, n) = (Arc::new(ids), pyr_proto::sealed::part_count(size));
        let parts = Arc::new_cyclic(|me: &std::sync::Weak<Parts>| {
            let (me, shared, playing) = (me.clone(), shared.clone(), playing.clone());
            Parts::new(size, DM_FILE_PART_BYTES, shared.keeper.clone(), move |i| {
                let (me, h, ids, shared2, playing) = (me.clone(), h.clone(), ids.clone(), shared.clone(), playing.clone());
                shared.rt.spawn(async move {
                    let go = || me.upgrade().is_some_and(|p| !p.stopped());
                    let pace = || (!playing.load(Ordering::Relaxed) && shared2.call.lock().is_some()).then_some(EASY);
                    let Some(id) = ids.get(i as usize) else { return };
                    let got = crate::dmfiles::part(&h, &file_key, id, i, i + 1 == n, &go, &pace).await;
                    let Some(p) = me.upgrade() else { return };
                    match got {
                        Ok(Some(b)) => p.came(i, b),
                        Ok(None) => {}
                        Err(e) => {
                            tracing::info!("a film can't be fetched: {e}");
                            p.failed(e);
                        }
                    }
                });
            })
        });
        let key = next_key();
        Ok(Arc::new(Sent { parts, key, playing, shared: shared.clone() }))
    }

    /// Finds out what's in a film and puts its first picture up, on a thread of its own (one film at a
    /// time); `done` hears what came of it.
    pub fn peek_film(&self, film: &Arc<Sent>, done: impl FnOnce(Result<Arc<Film>, Trouble>) + Send + 'static) {
        static ONE: Mutex<()> = Mutex::new(());
        let film = Arc::downgrade(film);
        let spawned = std::thread::Builder::new().name("pyr-film-peek".into()).spawn(move || {
            let _one = ONE.lock();
            // (Gone again before its turn came.)
            let Some((parts, key, shared)) = film.upgrade().map(|f| (f.parts.clone(), f.key, f.shared.clone())) else { return };
            let got = peek(parts.as_ref(), CARD).map(|Peek { film: f, first }| {
                if film.upgrade().is_some() {
                    shared.films.place(key, first);
                }
                f
            });
            parts.rest();
            if let Err(e) = &got {
                tracing::info!("a film's first picture: {e:?}");
            }
            done(got);
            (shared.repaint)();
        });
        if let Err(e) = spawned {
            tracing::warn!("a film can't be opened: {e}");
        }
    }

    /// Reads all of what's in a film that was only looked into (`Film::whole` isn't): one in fragments, once it's
    /// to be played. `done` hears what came of it: `Trouble::Stopped` if it isn't to be played any more
    /// (`film_stopped`).
    pub fn read_film(&self, film: &Arc<Sent>, done: impl FnOnce(Result<Arc<Film>, Trouble>) + Send + 'static) {
        film.hurry();
        film.parts.again();
        let (film, repaint) = (Arc::downgrade(film), self.shared.repaint.clone());
        let spawned = std::thread::Builder::new().name("pyr-film-index".into()).spawn(move || {
            /// Its parts, as long as somebody's to watch it.
            struct Wanted(Arc<Parts>, Arc<AtomicBool>);
            impl Bytes for Wanted {
                fn len(&self) -> u64 {
                    Bytes::len(self.0.as_ref())
                }
                fn read(&self, at: u64, n: usize) -> Result<Vec<u8>, Trouble> {
                    self.0.read_while(at, n, &|| self.1.load(Ordering::Relaxed))
                }
            }
            let Some(src) = film.upgrade().map(|f| Wanted(f.parts.clone(), f.playing.clone())) else { return };
            done(super::mp4::read(&src).map(Arc::new));
            repaint();
        });
        if let Err(e) = spawned {
            tracing::warn!("a film can't be read: {e}");
        }
    }

    /// Plays a film from `from` (in millionths of a second), `volume` loud (0 to 1), on the speakers picked
    /// in Settings.
    pub fn play_film(&self, sent: &Arc<Sent>, film: Arc<Film>, from: i64, volume: f32) -> Player {
        sent.hurry();
        sent.parts.again();
        let (store, key) = (self.shared.films.clone(), sent.key);
        let (shared, repaint) = (self.shared.clone(), self.shared.repaint.clone());
        Player::start(
            film,
            sent.parts.clone() as Arc<dyn Bytes>,
            from,
            volume,
            move |p, colors| store.put_colored(key, DecodedFrame { width: p.width, height: p.height, i420: p.i420 }, colors),
            move || repaint(),
            move || {
                // (Where Pyr's own sounds are off, a test's say, a film's are too.)
                shared.sfx.as_ref()?;
                let device = shared.state.read_recursive().settings.output_device.clone();
                OutputDevice::open(device.as_deref()).inspect_err(|e| tracing::warn!("a film has no speakers: {e:#}")).ok().map(|d| Box::new(d) as Box<dyn Speaker>)
            },
        )
    }

    /// Nobody's playing it any more (its player's gone): it comes at its ease again.
    pub fn film_stopped(&self, sent: &Sent) {
        sent.playing.store(false, Ordering::Relaxed);
        sent.parts.rest();
    }
}
