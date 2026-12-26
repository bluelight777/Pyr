//! The Library's pictures (the skins' and the apps'), kept on this PC and got ahead of time (0.16.29). Blue, of the Skins page, its
//! cards filling in one after another: "is there any way to effectively reduce how long it takes for each one of these skins to
//! populate this page. can you make them there before I get there, so it just looks smooth".
//!
//! They were asked for as the page opened, one after another, each over a connection of its own, and every time Pyr was started; and
//! a skin's is 2560 across, a twentieth of a second and more to unpack for a card 300 wide. Now they're got a little after Pyr starts,
//! gently, and once: they stay here till the Library has others. Beside each skin's is a copy as big as a card ever shows it, which is
//! there in a thousandth of a second or two. They're only read as they're shown: none of them is kept in memory.

use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use parking_lot::Mutex;
use pyr_engine::files::Kept;
use pyr_proto::library::File;

/// How wide a card's copy is, at the most (a card's 300 wide or less, on a screen with two pixels to the point 600).
pub const CARD: u32 = 768;
/// How many are got at once while somebody's looking at the page, and how long's left between two while nobody is.
const AT_ONCE: usize = 4;
const GENTLY: Duration = Duration::from_millis(400);

/// One of them, here.
#[derive(Clone, Debug)]
pub struct Here {
    /// What the list called it: another picture has another.
    pub sha256: String,
    /// As it came.
    pub whole: Kept,
    /// A copy at most [`CARD`] wide (none: it's no bigger than that itself).
    pub card: Option<Kept>,
}

impl Here {
    /// One that isn't the Library's: an app's own, that somebody's handed me.
    pub fn by_itself(bytes: Vec<u8>) -> Here {
        Here { sha256: String::new(), whole: Arc::new(bytes).into(), card: None }
    }

    /// The one to unpack to show it `side` pixels wide.
    pub fn for_side(&self, side: u32) -> Kept {
        self.card.clone().filter(|_| side <= CARD).unwrap_or_else(|| self.whole.clone())
    }
}

/// Where they're kept: each by its SHA-256, a card's copy with `.card` after it.
#[derive(Clone)]
pub struct Shelf(PathBuf);

impl Shelf {
    /// (No app is ever called this: an id has no underscore.)
    pub fn new(plugins_dir: &Path) -> Shelf {
        Shelf(plugins_dir.join("_pictures"))
    }

    fn whole(&self, f: &File) -> PathBuf {
        self.0.join(&f.sha256)
    }

    fn card(&self, f: &File) -> PathBuf {
        self.0.join(format!("{}.card", f.sha256))
    }

    /// It, if it's here. (Whether it's still what it was is seen as it's read: `Kept::on_disk`.)
    pub fn find(&self, f: &File) -> Option<Here> {
        let len = |p: &Path| std::fs::metadata(p).ok().map(|m| m.len());
        (len(&self.whole(f)) == Some(f.size)).then_some(())?;
        let card = self.card(f);
        Some(Here { sha256: f.sha256.clone(), whole: Kept::on_disk(self.whole(f), f.size as usize, Some(f.sha256.clone())), card: len(&card).filter(|n| *n > 0).map(|n| Kept::on_disk(card, n as usize, None)) })
    }

    /// One that's come, and is what the Library's list says it is: kept, with its card's copy beside it.
    pub fn put(&self, f: &File, bytes: Vec<u8>) -> Here {
        let small = card_of(&bytes);
        let kept = std::fs::create_dir_all(&self.0).and_then(|_| {
            if let Some(s) = &small {
                whole_or_nothing(&self.card(f), s)?;
            }
            whole_or_nothing(&self.whole(f), &bytes)
        });
        match kept.ok().and_then(|_| self.find(f)) {
            Some(here) => here,
            // (No room on the disk, say: in memory then, for this time.)
            None => Here { sha256: f.sha256.clone(), whole: bytes.into(), card: small.map(Kept::from) },
        }
    }

    /// Lets go of one that can't be read.
    pub fn drop(&self, f: &File) {
        let _ = std::fs::remove_file(self.whole(f));
        let _ = std::fs::remove_file(self.card(f));
    }

    /// Takes away those the Library's list no longer has.
    pub fn tidy(&self, listed: &HashSet<String>) {
        for e in std::fs::read_dir(&self.0).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !listed.contains(name.split('.').next().unwrap_or_default()) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// Written under another name first, so there's never half of one.
fn whole_or_nothing(to: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let new = to.with_extension("new");
    std::fs::write(&new, bytes)?;
    std::fs::rename(&new, to).inspect_err(|_| {
        let _ = std::fs::remove_file(&new);
    })
}

/// A copy no wider than a card shows it.
fn card_of(bytes: &[u8]) -> Option<Vec<u8>> {
    // (One at a time: a big one takes 15 MB for the moment it's open.)
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock();
    let img = crate::images::load_limited(bytes).ok()?;
    if img.width() <= CARD {
        return None;
    }
    let h = (img.height() as u64 * CARD as u64 / img.width() as u64).max(1) as u32;
    let small = img.resize_exact(CARD, h, image::imageops::FilterType::CatmullRom);
    drop(img);
    let mut out = Vec::new();
    if small.color().has_alpha() && small.to_rgba8().pixels().any(|p| p[3] < 255) {
        small.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).ok()?;
    } else {
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 93).encode_image(&small.to_rgb8()).ok()?;
    }
    Some(out)
}

/// One that's wanted: what it's called, and what the list says of it.
pub type Wanted = (String, File);
/// What's come of one: `None`, it couldn't be had.
pub type Came = (String, Option<Here>);

/// Getting them: those here already at once, the rest one after another, quicker once somebody's looking.
#[derive(Clone, Default)]
pub struct Getting {
    queue: Arc<Mutex<VecDeque<Wanted>>>,
    hurry: Arc<AtomicBool>,
    /// Every picture the newest list has: the list Pyr starts with is the last time's, and the new one comes while its pictures are still coming.
    listed: Arc<Mutex<HashSet<String>>>,
}

impl Getting {
    /// Gets `wanted`; each goes to `came` as it's here. `listed`: every picture the list has (the rest are taken away in the end).
    pub fn start(&self, shelf: Shelf, index_url: String, wanted: Vec<Wanted>, listed: HashSet<String>, came: impl Fn(Vec<Came>) + Send + Sync + 'static) {
        let me = self.clone();
        *me.listed.lock() = listed;
        let came = Arc::new(came);
        let _ = std::thread::Builder::new().name("pyr-library-pictures".into()).spawn(move || {
            let (here, not): (Vec<Came>, Vec<Wanted>) = {
                let (mut here, mut not) = (Vec::new(), Vec::new());
                for (id, f) in wanted {
                    match shelf.find(&f) {
                        Some(h) => here.push((id, Some(h))),
                        None => not.push((id, f)),
                    }
                }
                (here, not)
            };
            if !here.is_empty() {
                came(here);
            }
            if !not.is_empty() {
                me.queue.lock().extend(not);
                let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(30))).build().into();
                std::thread::scope(|s| {
                    let work = |first: bool| {
                        loop {
                            // (The others only help while it's in a hurry.)
                            if !first && !me.hurry.load(Ordering::Relaxed) {
                                std::thread::sleep(Duration::from_millis(50));
                                if me.queue.lock().is_empty() {
                                    break;
                                }
                                continue;
                            }
                            let Some((id, f)) = me.queue.lock().pop_front() else { break };
                            let got = get(&agent, &index_url, &f).map(|b| shelf.put(&f, b));
                            came(vec![(id, got)]);
                            let mut left = GENTLY;
                            while first && !left.is_zero() && !me.hurry.load(Ordering::Relaxed) {
                                std::thread::sleep(Duration::from_millis(20));
                                left = left.saturating_sub(Duration::from_millis(20));
                            }
                        }
                    };
                    for i in 0..AT_ONCE {
                        s.spawn(move || work(i == 0));
                    }
                });
            }
            let listed = me.listed.lock().clone();
            shelf.tidy(&listed);
        });
    }

    /// Somebody's looking: no more pauses, and several at once.
    pub fn hurry(&self, on: bool) {
        self.hurry.store(on, Ordering::Relaxed);
    }
}

fn get(agent: &ureq::Agent, index_url: &str, f: &File) -> Option<Vec<u8>> {
    if f.size as usize > pyr_proto::skin::MAX_FILE {
        return None;
    }
    let mut resp = agent.get(&super::library::file_url(index_url, &f.url)).call().ok()?;
    let bytes = resp.body_mut().with_config().limit(f.size + 1).read_to_vec().ok()?;
    (pyr_proto::release::sha256_hex(&bytes) == f.sha256).then_some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn picture(w: u32, h: u32, seed: u32) -> Vec<u8> {
        let img = image::RgbImage::from_fn(w, h, |x, y| image::Rgb([(x * 255 / w) as u8, (y * 255 / h) as u8, ((x / 40 + y / 40) % 2 * 90 + 60 + seed * 5) as u8]));
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 88).encode_image(&img).unwrap();
        out
    }

    fn file(b: &[u8], name: &str) -> File {
        File { path: name.into(), url: format!("files/{name}"), sha256: pyr_proto::release::sha256_hex(b), size: b.len() as u64 }
    }

    /// A library a tenth of a second away, each picture over as many connections as it's asked for on: what was asked, when.
    fn library(files: Vec<(String, Vec<u8>)>) -> (String, Arc<Mutex<Vec<(String, Instant)>>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}/library/index.json", listener.local_addr().unwrap().port());
        let asked: Arc<Mutex<Vec<(String, Instant)>>> = Default::default();
        let seen = asked.clone();
        let files = Arc::new(files);
        std::thread::spawn(move || {
            for s in listener.incoming() {
                let (Ok(mut s), files, seen) = (s, files.clone(), seen.clone()) else { continue };
                std::thread::spawn(move || {
                    loop {
                        let mut req = [0u8; 2048];
                        let n = std::io::Read::read(&mut s, &mut req).unwrap_or(0);
                        if n == 0 {
                            break;
                        }
                        let name = String::from_utf8_lossy(&req[..n]).split(' ').nth(1).unwrap_or("/").rsplit('/').next().unwrap().to_string();
                        seen.lock().push((name.clone(), Instant::now()));
                        std::thread::sleep(Duration::from_millis(100));
                        let body = files.iter().find(|f| f.0 == name).map(|f| f.1.clone()).unwrap_or_default();
                        let _ = std::io::Write::write_all(&mut s, format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len()).as_bytes());
                        let _ = std::io::Write::write_all(&mut s, &body);
                    }
                });
            }
        });
        (url, asked)
    }

    fn all_of(rx: &std::sync::mpsc::Receiver<Vec<Came>>, n: usize) -> Vec<Came> {
        let mut got = Vec::new();
        while got.len() < n {
            got.extend(rx.recv_timeout(Duration::from_secs(20)).expect("they never came"));
        }
        got
    }

    /// Got once: gently while nobody's looking, several at a time once somebody is; the next time they're all here at once with nothing
    /// asked of the Library; and one the list no longer has goes.
    #[test]
    fn theyre_got_once_and_are_there_after() {
        let dir = crate::plugins::library::temp_dir("pictures");
        let shelf = Shelf::new(&dir);
        let files: Vec<(String, Vec<u8>)> = (0..12).map(|i| (format!("s{i}.jpg"), picture(1600, 900, i))).collect();
        let wanted: Vec<Wanted> = files.iter().map(|(n, b)| (format!("skin:{n}"), file(b, n))).collect();
        let listed: HashSet<String> = wanted.iter().map(|w| w.1.sha256.clone()).collect();
        let (url, asked) = library(files);
        let (tx, rx) = std::sync::mpsc::channel();
        let g = Getting::default();
        let t2 = tx.clone();
        g.start(shelf.clone(), url.clone(), wanted.clone(), listed.clone(), move |c| {
            let _ = t2.send(c);
        });
        let mut got = all_of(&rx, 2);
        // One after another till the page is opened: then the rest come together.
        assert!(asked.lock().windows(2).all(|w| w[1].1 - w[0].1 > GENTLY), "not so fast, there may be a call on");
        let from = Instant::now();
        g.hurry(true);
        got.extend(all_of(&rx, 12 - got.len()));
        assert!(from.elapsed() < Duration::from_millis(2500), "the other ten took {:?}", from.elapsed());
        assert_eq!(asked.lock().len(), 12);
        for (id, h) in &got {
            let h = h.as_ref().unwrap_or_else(|| panic!("{id} didn't come"));
            let f = &wanted.iter().find(|w| w.0 == *id).unwrap().1;
            assert_eq!(pyr_proto::release::sha256_hex(&h.whole.bytes().unwrap()), f.sha256);
            let card = image::load_from_memory(&h.card.as_ref().unwrap().bytes().unwrap()).unwrap();
            assert_eq!((card.width(), card.height()), (CARD, 432));
            // A card's drawn from its copy, the picture full size from itself.
            let wide = |side: u32| image::load_from_memory(&h.for_side(side).bytes().unwrap()).unwrap().width();
            assert_eq!((wide(512), wide(CARD), wide(2048)), (CARD, CARD, 1600));
        }
        // The next time Pyr's started: not one asked for again.
        let (tx, rx) = std::sync::mpsc::channel();
        let from = Instant::now();
        let fewer: Vec<Wanted> = wanted[..11].to_vec();
        Getting::default().start(shelf.clone(), url.clone(), fewer.clone(), fewer.iter().map(|w| w.1.sha256.clone()).collect(), move |c| {
            let _ = tx.send(c);
        });
        assert_eq!(all_of(&rx, 11).len(), 11);
        assert!(from.elapsed() < Duration::from_millis(500), "{:?}", from.elapsed());
        assert_eq!(asked.lock().len(), 12);
        // (The twelfth isn't in the list any more.)
        while rx.recv_timeout(Duration::from_millis(500)).is_ok() {}
        assert!(shelf.find(&wanted[11].1).is_none() && shelf.find(&wanted[0].1).is_some());
        // The list Pyr had, and a newer one with one more in it while that one's pictures are still coming: the new one's picture stays.
        shelf.drop(&wanted[0].1);
        let (tx, rx) = std::sync::mpsc::channel();
        let (g, t2) = (Getting::default(), tx.clone());
        g.start(shelf.clone(), url.clone(), wanted[..2].to_vec(), fewer.iter().map(|w| w.1.sha256.clone()).collect(), move |c| {
            let _ = tx.send(c);
        });
        g.start(shelf.clone(), url, vec![wanted[11].clone()], wanted.iter().map(|w| w.1.sha256.clone()).collect(), move |c| {
            let _ = t2.send(c);
        });
        assert_eq!(all_of(&rx, 3).len(), 3);
        while rx.recv_timeout(Duration::from_millis(700)).is_ok() {}
        assert!(shelf.find(&wanted[11].1).is_some() && shelf.find(&wanted[0].1).is_some());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// One that was damaged on the disk isn't shown as if it were right, and it's got again once it's let go of.
    #[test]
    fn a_damaged_one_isnt_believed() {
        let dir = crate::plugins::library::temp_dir("pictures-damaged");
        let shelf = Shelf::new(&dir);
        let b = picture(900, 500, 1);
        let f = file(&b, "x.jpg");
        let h = shelf.put(&f, b.clone());
        assert!(h.whole.bytes().is_some());
        let mut bad = b.clone();
        bad[400] ^= 0x55;
        std::fs::write(shelf.whole(&f), &bad).unwrap();
        assert!(shelf.find(&f).unwrap().whole.bytes().is_none());
        shelf.drop(&f);
        assert!(shelf.find(&f).is_none());
        // And one cut short isn't there at all.
        shelf.put(&f, b.clone());
        std::fs::write(shelf.whole(&f), &b[..100]).unwrap();
        assert!(shelf.find(&f).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A small picture (an app's icon) has no copy, and one that's see-through keeps being so.
    #[test]
    fn copies_are_only_of_what_needs_one() {
        let png = |w: u32, a: u8| {
            let mut out = Vec::new();
            image::RgbaImage::from_pixel(w, w / 2, image::Rgba([200, 90, 40, a])).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
            out
        };
        assert!(card_of(&png(256, 255)).is_none());
        assert!(card_of(b"not a picture").is_none());
        let clear = image::load_from_memory(&card_of(&png(1600, 90)).unwrap()).unwrap().to_rgba8();
        assert_eq!((clear.width(), clear.get_pixel(9, 9)[3]), (CARD, 90));
        assert_eq!(image::guess_format(&card_of(&png(1600, 255)).unwrap()).unwrap(), image::ImageFormat::Jpeg);
    }
}
