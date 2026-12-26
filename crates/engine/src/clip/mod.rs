//! Films in a conversation, played where they were sent (0.16.25, Blue: "make it so I can see the .mp4").
//!
//! A film sent as a file (an MP4 or a MOV, up to 2 GB) was a card with Save on it. Here it's opened as
//! it's shown: its index is read (`mp4`), its first picture made (`Peek`), and it plays (`player`) with
//! its sound, from anywhere in it, while the rest of it is still coming.
//!
//! Its parts come from the server encrypted, 8 MB each, and are opened here (`dmfiles`). What's come is
//! kept as other files are (`files`): encrypted again, with a key that's only in memory, and gone when
//! Pyr closes. A film is never written out as it is, but where Save's told to.
//!
//! The pictures are decoded by the system's own decoders (`video`: on the graphics card, where it can), and
//! the sound here (`sound`). It plays on a stream of its own, as notification sounds do: a call's sound
//! has nothing to do with it.

#[cfg(target_os = "linux")]
mod lavc;
pub mod mp4;
#[cfg(windows)]
mod media;
mod parts;
mod player;
pub mod reel;
mod scene;
mod sent;
pub(crate) mod sound;
mod video;

use std::sync::Arc;

pub use parts::{Disk, Parts};
pub use player::{Player, Seen, Speaker, State};
pub use reel::Reel;
pub use scene::Scene;
pub use sent::{Sent, TRACK};

/// Where a film's bytes come from: a file on the disk, or one that's still on its way.
pub trait Bytes: Send + Sync {
    fn len(&self) -> u64;
    /// `n` bytes from `at` on (it waits for them, if they're on their way).
    fn read(&self, at: u64, n: usize) -> Result<Vec<u8>, Trouble>;
    /// The same, for as long as `go` says they're wanted.
    fn read_while(&self, at: u64, n: usize, _go: &dyn Fn() -> bool) -> Result<Vec<u8>, Trouble> {
        self.read(at, n)
    }
    /// Whether these are here, so reading them waits for nothing.
    fn here(&self, _at: u64, _n: usize) -> bool {
        true
    }
    /// These will be read before long: they may be asked for.
    fn soon(&self, _at: u64, _n: usize) {}
    /// Nobody's reading it for now: what's open of it needn't be.
    fn rest(&self) {}
}

/// Why a film doesn't play.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Nobody wants it any more.
    Stopped,
    /// It couldn't be fetched.
    Gone(String),
    /// It's damaged, or isn't a film at all.
    Broken(String),
    /// It's written in a way that can't be played here (what it's called).
    Cant(String),
}

impl Trouble {
    /// What's said of it on its card, under its name.
    pub fn words(&self) -> String {
        match self {
            Trouble::Stopped => "Stopped".into(),
            Trouble::Gone(why) => why.clone(),
            Trouble::Broken(why) => format!("It can't be played here: {why}"),
            Trouble::Cant(what) => format!("{what} video can't be played here. Save it to watch it."),
        }
    }
}

/// Whether a file's one of those, by its name.
pub fn is_film(name: &str) -> bool {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    matches!(ext.as_str(), "mp4" | "m4v" | "mov")
}

/// A film's picture before it's played: its first one, made smaller, and what's in the film.
pub struct Peek {
    pub film: Arc<mp4::Film>,
    pub first: crate::state::VideoFrame,
}

/// How a film's picture is shown: how big (as it's turned), and its turn.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shape {
    pub width: u32,
    pub height: u32,
    /// Quarter turns to the right.
    pub turn: u8,
}

impl mp4::Film {
    /// How it's shown. (None: it has no picture.)
    pub fn shape(&self) -> Option<Shape> {
        let t = self.picture.as_ref()?;
        let (w, h) = if t.shown.0 > 0 && t.shown.1 > 0 { t.shown } else { t.size };
        let (width, height) = if t.turn % 2 == 1 { (h, w) } else { (w, h) };
        Some(Shape { width, height, turn: t.turn })
    }
}

/// What a film's first picture may take to make, at most.
const FIRST: u64 = 48 << 20;

/// Looks into a film and makes its first picture, at most `side` across: what's shown before it's played.
/// (Not for the window's own thread: it waits for what it reads.)
pub fn peek(src: &dyn Bytes, side: u32) -> Result<Peek, Trouble> {
    let film = Arc::new(mp4::look(src)?);
    let track = film.picture.as_ref().ok_or_else(|| Trouble::Broken("there's no picture in it".into()))?;
    let mut decoder = video::Decoder::new(track, true)?;
    let first = track.pieces.iter().position(|p| p.key).ok_or_else(|| Trouble::Broken("none of its pictures is whole".into()))?;
    let (mut made, mut taken) = (None, 0u64);
    // A decoder keeps a few pictures back, for those that come out of order.
    for p in track.pieces[first..].iter().take(40) {
        taken += u64::from(p.len);
        if taken > FIRST {
            return Err(Trouble::Broken("its first picture is too big".into()));
        }
        let b = src.read(p.at, p.len as usize)?;
        decoder.push(&b, p.when, p.key, i64::MIN).map_err(Trouble::Broken)?;
        made = decoder.take();
        if made.is_some() {
            break;
        }
    }
    if made.is_none() {
        decoder.finish(i64::MIN);
        made = decoder.take();
    }
    let p = made.ok_or_else(|| Trouble::Broken("none of its pictures came out".into()))?;
    Ok(Peek { first: video::smaller(p, side, video::colors(track)), film })
}

/// Takes some of what's in `src` apart, as `peek` and a player do, for the tests and the trials.
#[doc(hidden)]
pub mod trial {
    pub use super::player::Listening;
    pub use super::sound::Sound;
    pub use super::video::{Decoder, Picture, colors};
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use parking_lot::Mutex;

    use super::player::Listening;
    use super::*;

    /// A film in memory (two seconds of a test pattern, whose top left corner's white, with a beep, at the
    /// start of each).
    struct Mem(&'static [u8]);
    impl Bytes for Mem {
        fn len(&self) -> u64 {
            self.0.len() as u64
        }
        fn read(&self, at: u64, n: usize) -> Result<Vec<u8>, Trouble> {
            self.0.get(at as usize..at as usize + n).map(<[u8]>::to_vec).ok_or_else(|| Trouble::Broken("past the end".into()))
        }
    }

    const SMALL: &[u8] = include_bytes!("../../tests/media/small.mp4");
    const TURNED: &[u8] = include_bytes!("../../tests/media/turned.mp4");
    const FRAGMENTS: &[u8] = include_bytes!("../../tests/media/fragments.mp4");

    /// Every kind reads as what it is, and its card's picture is its first: white in its corner, wherever
    /// that is once it's turned.
    #[test]
    fn films_open_and_show_their_first_picture() {
        for (name, b, shape, pictures) in [("small", SMALL, (320, 180, 0), 60), ("turned", TURNED, (180, 320, 1), 60), ("fragments", FRAGMENTS, (320, 180, 0), 60)] {
            let p = peek(&Mem(b), 960).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            let s = p.film.shape().unwrap();
            assert_eq!((s.width, s.height, s.turn), shape, "{name}");
            // (One in fragments is only looked into as far as its first pictures: the rest is read when it's played.)
            let some = p.film.picture.as_ref().unwrap().pieces.len();
            assert_eq!((p.film.whole, some == pictures, p.film.length > 0), if name == "fragments" { (false, false, false) } else { (true, true, true) }, "{name}: {some}");
            let whole = mp4::read(&Mem(b)).unwrap();
            assert!(whole.whole && whole.picture.as_ref().unwrap().pieces.len() == pictures, "{name}");
            assert!((1_950_000..2_200_000).contains(&whole.length), "{name}: {}", whole.length);
            assert!(whole.sound.is_some(), "{name}");
            let [y, _, _] = p.first.planes().unwrap();
            assert!(y[(20 * p.first.width + 20) as usize] > 220, "{name}: its first picture has a white corner");
            // Smaller, for a small card.
            let q = peek(&Mem(b), 100).unwrap();
            assert!(q.first.width <= 100 && q.first.height <= 100 && q.first.planes().is_some(), "{name}");
        }
    }

    /// A film nobody's played: what's fetched for its card is its start and its index, however long it is, and
    /// however many fragments it's in.
    #[test]
    fn a_film_on_the_screen_isnt_fetched_whole() {
        // (Parts of 4 KB of a file of 60 or so.)
        const PART: usize = 4096;
        for (name, b) in [("small", SMALL), ("fragments", FRAGMENTS)] {
            let asked: Arc<Mutex<Vec<u64>>> = Default::default();
            let a = asked.clone();
            let parts = Arc::new_cyclic(|me: &std::sync::Weak<Parts>| {
                let me = me.clone();
                Parts::new(b.len() as u64, PART as u64, crate::files::Keeper::new(std::env::temp_dir()), move |i| {
                    a.lock().push(i);
                    let me = me.clone();
                    std::thread::spawn(move || {
                        if let Some(p) = me.upgrade() {
                            let at = i as usize * PART;
                            p.came(i, b[at..(at + PART).min(b.len())].to_vec());
                        }
                    });
                })
            });
            let film = mp4::look(parts.as_ref()).unwrap();
            let (looked, all) = (asked.lock().len(), b.len().div_ceil(PART));
            assert!(film.picture.is_some() && looked <= 4 && looked < all / 2, "{name}: {looked} of {all} parts");
        }
    }

    /// Every picture comes out, once, in the order they're shown, whichever way it's decoded.
    #[test]
    fn every_picture_comes_out_in_order() {
        for (name, b) in [("small", SMALL), ("turned", TURNED), ("fragments", FRAGMENTS)] {
            let film = mp4::read(&Mem(b)).unwrap();
            let t = film.picture.as_ref().unwrap();
            for one in [true, false] {
                let mut d = video::Decoder::new(t, one).unwrap();
                let mut whens = Vec::new();
                for p in &t.pieces {
                    d.push(&b[p.at as usize..p.at as usize + p.len as usize], p.when, p.key, i64::MIN).unwrap();
                    whens.extend(std::iter::from_fn(|| d.take()).map(|p| p.when));
                }
                d.finish(i64::MIN);
                whens.extend(std::iter::from_fn(|| d.take()).map(|p| p.when));
                let mut want: Vec<i64> = t.pieces.iter().map(|p| p.when).collect();
                want.sort();
                assert_eq!(whens, want, "{name} by {}", d.name());
            }
        }
    }

    /// What a film did when it was played: each picture's time and when it was put up, and when each beep
    /// would've been heard.
    #[derive(Default)]
    struct Played {
        pictures: Vec<(i64, Instant)>,
        beeps: Vec<Instant>,
    }

    fn start(b: &'static [u8], from: i64) -> (Player, Arc<Mutex<Played>>) {
        let film = Arc::new(mp4::read(&Mem(b)).unwrap());
        let played: Arc<Mutex<Played>> = Default::default();
        let (up, heard) = (played.clone(), played.clone());
        let p = Player::start(
            film,
            Arc::new(Mem(b)),
            from,
            1.0,
            move |p, _| {
                up.lock().pictures.push((p.when, Instant::now()));
                Some(p.i420)
            },
            || {},
            move || {
                let (heard, mut quiet) = (heard.clone(), 99u32);
                Some(Listening::new(move |x, at| match x.iter().position(|v| v.abs() > 0.2) {
                    Some(i) => {
                        if quiet > 20 {
                            heard.lock().beeps.push(at + Duration::from_micros(i as u64 / 2 * 1000 / 48));
                        }
                        quiet = 0;
                    }
                    None => quiet += 1,
                }))
            },
        );
        (p, played)
    }

    fn wait(p: &Player, what: &str, secs: u64, want: impl Fn(&Seen) -> bool) {
        let t = Instant::now();
        while !want(&p.seen()) {
            assert!(t.elapsed() < Duration::from_secs(secs), "timed out waiting for {what}: {:?}", p.seen());
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// It plays through in the time it takes, with its beeps on its flashes.
    #[test]
    fn a_film_plays_through_in_step() {
        for (name, b) in [("small", SMALL), ("fragments", FRAGMENTS)] {
            let t = Instant::now();
            let (p, played) = start(b, 0);
            wait(&p, "its end", 15, |s| s.state == State::Over);
            let took = t.elapsed();
            assert!((Duration::from_millis(1900)..Duration::from_millis(6000)).contains(&took), "{name}: {took:?}");
            let played = played.lock();
            assert!(played.pictures.len() + p.seen().late as usize >= 58, "{name}: {} pictures", played.pictures.len());
            assert!(played.pictures.windows(2).all(|w| w[0].0 < w[1].0), "{name}: in order");
            assert_eq!(p.seen().silent, None, "{name}");
            // The second second's beep, and its flash: the first picture from a second in.
            let start = played.pictures.first().unwrap().0;
            let flash = played.pictures.iter().find(|q| q.0 >= start + 995_000).unwrap().1;
            let beep = played.beeps.iter().min_by_key(|b| b.max(&&flash).duration_since(**b.min(&&flash))).unwrap();
            let off = flash.max(*beep).duration_since(flash.min(*beep));
            assert!(off < Duration::from_millis(45), "{name}: the beep's {off:?} off its flash");
        }
    }

    /// Speakers that swallow everything at once don't hurry it, and ones that can't be opened don't stop it.
    #[test]
    fn a_film_takes_its_time_whatever_the_speakers_do() {
        for there in [true, false] {
            let shown = Arc::new(Mutex::new(0));
            let n = shown.clone();
            let film = Arc::new(mp4::read(&Mem(SMALL)).unwrap());
            let t = Instant::now();
            let speakers = move || there.then(|| Box::new(super::player::Nowhere) as Box<dyn Speaker>);
            let p = Player::start(film, Arc::new(Mem(SMALL)), 0, 1.0, move |p, _| { *n.lock() += 1; Some(p.i420) }, || {}, speakers);
            wait(&p, "its end", 15, |s| s.state == State::Over);
            assert!(t.elapsed() > Duration::from_millis(1900), "speakers {there}: over in {:?}", t.elapsed());
            assert!(*shown.lock() > 50, "speakers {there}: {} pictures", shown.lock());
            assert_eq!(p.seen().silent.is_some(), !there);
        }
    }

    /// Paused, it stays where it is; sent elsewhere, it shows what's there, paused or not; and from its
    /// end, it starts over.
    #[test]
    fn a_film_pauses_and_goes_where_its_sent() {
        let (p, played) = start(SMALL, 0);
        wait(&p, "it playing", 10, |s| s.state == State::Playing && s.at > 200_000);
        p.play(false);
        wait(&p, "it paused", 5, |s| s.state == State::Paused);
        std::thread::sleep(Duration::from_millis(100));
        let (at, n) = (p.seen().at, played.lock().pictures.len());
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!((p.seen().at, played.lock().pictures.len()), (at, n), "nothing moves");
        // Elsewhere, still paused: the picture there comes up.
        for to in [1_500_000i64, 100_000, 1_000_000] {
            p.go_to(to);
            wait(&p, "the picture there", 5, |s| s.state == State::Paused && played.lock().pictures.last().is_some_and(|q| (to..to + 70_000).contains(&q.0)) && (s.at - to).abs() < 80_000);
        }
        p.play(true);
        wait(&p, "its end", 10, |s| s.state == State::Over);
        p.play(true);
        wait(&p, "it from the start", 5, |s| s.state == State::Playing && s.at < 500_000);
        assert!(played.lock().pictures.last().unwrap().0 < 700_000);
    }

    /// Left paused, or at its end, it lets go of what decodes it and what plays its sound, and goes on from
    /// where it was all the same: every picture once, and in order.
    #[test]
    fn a_film_left_alone_rests_and_goes_on() {
        let (p, played) = start(SMALL, 0);
        wait(&p, "it playing", 10, |s| s.state == State::Playing && s.at > 700_000);
        assert!(!p.seen().at_rest);
        p.play(false);
        wait(&p, "it to rest", 10, |s| s.state == State::Paused && s.at_rest);
        let (at, n) = (p.seen().at, played.lock().pictures.len());
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!((p.seen().at, played.lock().pictures.len()), (at, n), "it stays where it was");
        p.play(true);
        wait(&p, "its end", 10, |s| s.state == State::Over);
        {
            let played = played.lock();
            assert!(played.pictures.len() + p.seen().late as usize >= 58, "{} pictures, {} late", played.pictures.len(), p.seen().late);
            assert!(played.pictures.windows(2).all(|w| w[0].0 < w[1].0 && w[1].0 - w[0].0 < 200_000), "each once, in order, none left out");
        }
        wait(&p, "it to rest at its end", 10, |s| s.at_rest);
        // From the start again, and sent elsewhere while it rests.
        p.play(true);
        wait(&p, "it from the start", 5, |s| s.state == State::Playing && s.at < 500_000 && !s.at_rest);
        p.play(false);
        wait(&p, "it to rest again", 10, |s| s.at_rest);
        p.go_to(1_500_000);
        wait(&p, "the picture there", 5, |s| s.state == State::Paused && played.lock().pictures.last().is_some_and(|q| (1_500_000..1_570_000).contains(&q.0)));
    }

    /// One that's damaged says so or plays what there is of it, and never takes anything down with it.
    #[test]
    fn a_damaged_film_is_only_that() {
        fn leak(b: Vec<u8>) -> &'static [u8] {
            Box::leak(b.into_boxed_slice())
        }
        // Its middle is nonsense.
        let mut b = SMALL.to_vec();
        for i in (15_000..30_000).step_by(7) {
            b[i] ^= 0x5a;
        }
        let (p, _) = start(leak(b), 0);
        wait(&p, "its end, or why not", 15, |s| matches!(s.state, State::Over | State::Failed(_)));
        // It isn't all there, or isn't a film at all.
        assert!(matches!(peek(&Mem(&SMALL[..20_000]), 100), Err(Trouble::Broken(_))));
        assert!(matches!(peek(&Mem(b"not a film"), 100), Err(Trouble::Broken(_))));
        assert!(peek(&Mem(b""), 100).is_err());
        assert!(is_film("2026-12-22 16-22-46.mp4") && is_film("A.MOV") && !is_film("mp4") && !is_film("song.mp3"));
    }
}
