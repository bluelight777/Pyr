//! Little films of Pyr's own that can be seen through, going round and round (0.16.32: the casino's emotes. Blue, Dec 25: "remake all the emotes so they all move
//! ... make them move smoothly").
//!
//! H.264 has no way to say how much of a thing is there. So each picture of a reel has its colours above, dimmed by that already, and that itself under them in
//! grey, as big. They're a few hundred dots across: OpenH264, which Pyr carries anyway, makes one in under a millisecond, and a graphics card's own decoder takes
//! longer to set up than the whole of one lasts.
//!
//! What's asked for is which of its pictures is up. A thread of the reel's own makes it, and sleeps till another's wanted: whoever's drawing never waits for it, and
//! has it for the next frame. Any of them may be next (0.18: whoever stands beside a slot is one film, and goes about in it): it's made from the last one before it that's
//! whole by itself.

use std::sync::Arc;
use std::time::Duration;

use parking_lot::{Condvar, Mutex};

use super::mp4::{self, Track};
use super::scene::Own;
use super::video::{Decoder, Picture};
use super::{Bytes, Trouble};

/// One that's open. Dropped, its thread's over.
pub struct Reel {
    /// How big its pictures are (without what's under them).
    size: [usize; 2],
    pictures: u64,
    long: f64,
    desk: Arc<Desk>,
}

#[derive(Default)]
struct Desk {
    on: Mutex<On>,
    bell: Condvar,
}

/// What lies between whoever draws and whoever makes.
#[derive(Default)]
struct On {
    /// The picture that's wanted, counting on from round to round.
    want: Option<u64>,
    /// One that's made and hasn't been taken, and which: four bytes a dot (red, green and blue, dimmed by how much is there, and that).
    ready: Option<(u64, Vec<u8>)>,
    /// Room for the next.
    spare: Option<Vec<u8>>,
    over: bool,
    failed: bool,
}

impl Reel {
    pub fn open(film: &'static [u8]) -> Result<Reel, Trouble> {
        let track = mp4::read(&Own(film))?.picture.ok_or_else(|| Trouble::Broken("no pictures in it".into()))?;
        let (w, h) = (track.size.0 as usize, track.size.1 as usize);
        if w == 0 || h < 2 || w % 2 != 0 || h % 4 != 0 || !track.pieces.first().is_some_and(|p| p.key) {
            return Err(Trouble::Broken("it isn't a reel".into()));
        }
        let first = track.pieces[0].when;
        let last = track.pieces.last().map_or(first, |p| p.when);
        let pictures = track.pieces.len() as u64;
        let every = if pictures > 1 { (last - first) as f64 / 1e6 / (pictures - 1) as f64 } else { 1.0 };
        let desk = Arc::new(Desk::default());
        let its = desk.clone();
        std::thread::Builder::new().name("pyr-reel".into()).spawn(move || run(film, &track, &its)).map_err(|e| Trouble::Cant(e.to_string()))?;
        Ok(Reel { size: [w, h / 2], pictures, long: every * pictures as f64, desk })
    }

    pub fn size(&self) -> [usize; 2] {
        self.size
    }

    /// How many pictures there are in it.
    pub fn pictures(&self) -> u64 {
        self.pictures
    }

    /// How long once round is, in seconds.
    pub fn long(&self) -> f64 {
        self.long
    }

    /// Which picture's up `at` seconds on, counting on from round to round.
    pub fn number(&self, at: f64) -> u64 {
        (at.max(0.0) / self.long * self.pictures as f64) as u64
    }

    /// Picture `n` is wanted: it's there to be taken in a moment.
    pub fn want(&self, n: u64) {
        let mut on = self.desk.on.lock();
        if on.want != Some(n) {
            on.want = Some(n);
            self.desk.bell.notify_one();
        }
    }

    /// If one's been made since this was last asked, `show` is given it. Which it is.
    pub fn take(&self, show: impl FnOnce(&[u8])) -> Option<u64> {
        let made = self.desk.on.lock().ready.take();
        let (n, made) = made?;
        show(&made);
        self.desk.on.lock().spare = Some(made);
        Some(n)
    }

    /// Nothing's to be had of this film (any more).
    pub fn failed(&self) -> bool {
        self.desk.on.lock().failed
    }
}

impl Drop for Reel {
    fn drop(&mut self) {
        self.desk.on.lock().over = true;
        self.desk.bell.notify_one();
    }
}

/// Makes what's wanted, till it's over.
fn run(film: &'static [u8], track: &Track, desk: &Desk) {
    let own = Own(film);
    let n = track.pieces.len() as u64;
    let mut dec = match Decoder::new(track, true) {
        Ok(d) => d,
        Err(e) => {
            tracing::info!("a reel can't be played here: {}", e.words());
            desk.on.lock().failed = true;
            return;
        }
    };
    let (mut next, mut made) = (0usize, None);
    let whole: Vec<usize> = track.pieces.iter().enumerate().filter(|(_, p)| p.key).map(|(i, _)| i).collect();
    loop {
        let (want, room) = {
            let mut on = desk.on.lock();
            while !on.over && (on.want.is_none() || on.want == made) {
                desk.bell.wait_for(&mut on, Duration::from_secs(5));
            }
            if on.over {
                return;
            }
            (on.want.unwrap_or(0), on.spare.take())
        };
        let to = (want % n) as usize;
        // (The nearest that's whole in itself, unless it's further back than where it's got to: gone round, or back, or far on, it's from there on again.)
        let near = whole[whole.partition_point(|k| *k <= to) - 1];
        if to < next || near > next {
            next = near;
        }
        let mut got: Option<Picture> = None;
        let from = track.pieces[to].when;
        for (i, p) in track.pieces.iter().enumerate().take(to + 1).skip(next) {
            let went = own.read(p.at, p.len as usize).map_err(|e| e.words()).and_then(|piece| dec.push(&piece, p.when, p.key, from));
            if let Err(e) = went {
                tracing::warn!("a reel stopped: {e}");
                desk.on.lock().failed = true;
                return;
            }
            // (OpenH264 keeps one back in case there's another that goes before it. There's none in a reel: it's to come out now.)
            if i == to {
                dec.finish(from);
            }
            while let Some(p) = dec.take() {
                if let Some(old) = got.replace(p) {
                    dec.reuse(old.i420);
                }
            }
        }
        next = to + 1;
        made = Some(want);
        if let Some(p) = got {
            let mut rgba = room.unwrap_or_default();
            see_through(&p, &mut rgba);
            dec.reuse(p.i420);
            let mut on = desk.on.lock();
            // (One nobody's taken gives its room back.)
            if let Some((_, old)) = on.ready.replace((want, rgba)) {
                on.spare = Some(old);
            }
        }
    }
}

/// A reel's picture as it's drawn: its colours (Rec. 709, all of the range used), with how much of each there is from under them.
fn see_through(p: &Picture, out: &mut Vec<u8>) {
    let (w, h) = (p.width as usize, p.height as usize / 2);
    out.clear();
    out.resize(w * h * 4, 0);
    let (cw, ch) = (w / 2, p.height as usize / 2);
    let (luma, colour) = p.i420.split_at(w * p.height as usize);
    let (blue, red) = colour.split_at(cw * ch);
    for y in 0..h {
        let (light, there) = (&luma[y * w..][..w], &luma[(y + h) * w..][..w]);
        let (blue, red) = (&blue[y / 2 * cw..][..cw], &red[y / 2 * cw..][..cw]);
        for ((x, dot), (l, a)) in out[y * w * 4..][..w * 4].chunks_exact_mut(4).enumerate().zip(light.iter().zip(there)) {
            // (Next to nothing's nothing: what's outside isn't quite black after it's been through H.264.)
            let a = i32::from(*a);
            if a < 4 {
                continue;
            }
            let (l, b, r) = (i32::from(*l) << 8, i32::from(blue[x / 2]) - 128, i32::from(red[x / 2]) - 128);
            // (No colour's more than there is of it.)
            let set = |v: i32| ((v + 128) >> 8).clamp(0, a) as u8;
            dot[0] = set(l + 403 * r);
            dot[1] = set(l - 48 * b - 120 * r);
            dot[2] = set(l + 475 * b);
            dot[3] = a as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    /// Two boxes on nothing that go round in a second (`rebuild/tools/release-0.16.32/emotes/reel-test.py`): one's red and all there, the other's green and half there. Twenty pictures.
    const TWO: &[u8] = include_bytes!("../../tests/media/reel.mp4");

    /// Picture `n` as it's drawn.
    fn picture(reel: &Reel, n: u64) -> Vec<u8> {
        let t0 = Instant::now();
        reel.want(n);
        loop {
            // (What was made before this was asked for is somebody else's.)
            let mut got = None;
            if reel.take(|p| got = Some(p.to_vec())) == Some(n) {
                return got.unwrap();
            }
            assert!(!reel.failed(), "it can't be played");
            assert!(t0.elapsed() < Duration::from_secs(20), "no picture {n}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn dot(p: &[u8], w: usize, x: usize, y: usize) -> [u8; 4] {
        p[(y * w + x) * 4..][..4].try_into().unwrap()
    }

    fn near(a: [u8; 4], b: [u8; 4]) {
        assert!(a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 8), "{a:?} isn't {b:?}");
    }

    /// Its colours are its own, what's not there is nothing at all, what's half there is half as bright (as it's drawn over something), and picture for picture it's the
    /// same the next time round, from wherever it was.
    #[test]
    fn a_reel_can_be_seen_through_and_goes_round() {
        let reel = Reel::open(TWO).unwrap();
        assert_eq!(reel.size(), [64, 64]);
        assert!((reel.long() - 1.0).abs() < 0.01, "{}", reel.long());
        assert_eq!([0.0, 0.049, 0.051, 0.99, 1.0, 2.51].map(|t| reel.number(t)), [0, 0, 1, 19, 20, 50]);
        let first = picture(&reel, 0);
        near(dot(&first, 64, 8, 16), [255, 0, 0, 255]);
        near(dot(&first, 64, 56, 48), [0, 128, 0, 128]);
        assert_eq!(dot(&first, 64, 32, 4), [0; 4]);
        // (The red box has gone on by then.)
        let tenth = picture(&reel, 10);
        assert_eq!(dot(&tenth, 64, 8, 16), [0; 4]);
        near(dot(&tenth, 64, 40, 16), [255, 0, 0, 255]);
        // Round again, back, and on past some that nobody saw.
        assert_eq!(picture(&reel, 20), first);
        assert_eq!(picture(&reel, 30), tenth);
        assert_eq!(picture(&reel, 3 * 20 + 10), tenth);
        assert_eq!(picture(&reel, 0), first);
        for p in [&first, &tenth] {
            assert!(p.chunks_exact(4).all(|d| d[..3].iter().all(|c| *c <= d[3])), "a colour's more than there is of it");
        }
    }

    /// What isn't one is said not to be.
    #[test]
    fn a_film_thats_no_reel() {
        assert!(Reel::open(b"nothing of the kind").is_err());
        // (And of one that's cut off there's as much as there is, and then it's said that there's no more.)
        let whole = Reel::open(TWO).unwrap();
        assert!(!whole.failed());
        assert_eq!(whole.take(|_| panic!("nothing was asked for")), None);
    }
}
