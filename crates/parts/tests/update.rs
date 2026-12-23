//! An update by what changed, from the files here to the new ones in their places, and everything that can go
//! wrong on the way.
#![cfg(feature = "make")]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use pyr_parts::{Asset, File, List, Patch, clear, hash_file, leftovers, make, place, plan};
use pyr_proto::release::sha256_hex;

/// A folder of its own, gone afterwards.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("pyr-parts-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }

    fn put(&self, path: &str, bytes: &[u8]) {
        let p = self.0.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }

    fn has(&self, path: &str) -> Option<Vec<u8>> {
        std::fs::read(self.0.join(path)).ok()
    }

    /// Every file in it, by its place.
    fn all(&self) -> Vec<(String, Vec<u8>)> {
        fn walk(d: &Path, base: &Path, out: &mut Vec<(String, Vec<u8>)>) {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                match e.path() {
                    p if p.is_dir() => walk(&p, base, out),
                    p => out.push((p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/"), std::fs::read(&p).unwrap())),
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.0, &self.0, &mut out);
        out.sort();
        out
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn bytes(n: usize, mut seed: u64) -> Vec<u8> {
    (0..n)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 24) as u8
        })
        .collect()
}

/// A website: pieces by their address, and what was asked of it.
#[derive(Default)]
struct Site {
    files: HashMap<String, Vec<u8>>,
    asked: Mutex<Vec<String>>,
}

impl Site {
    fn put(&mut self, url: &str, bytes: Vec<u8>) -> Asset {
        let a = Asset { url: url.into(), sha256: sha256_hex(&bytes), size: bytes.len() as u64 };
        self.files.insert(url.into(), bytes);
        a
    }

    fn fetch(&self, a: &Asset, came: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> {
        self.asked.lock().unwrap().push(a.url.clone());
        let b = self.files.get(&a.url).cloned().ok_or("404")?;
        came(b.len() as u64);
        Ok(b)
    }
}

/// Pyr 1 in `home`, and what 2 is made of.
struct Case {
    home: Dir,
    site: Site,
    list: List,
    /// 2's files, by their places.
    new: HashMap<&'static str, Vec<u8>>,
}

fn case(name: &str) -> Case {
    let home = Dir::new(name);
    let mut site = Site::default();
    let mut new = HashMap::new();
    let mut files = Vec::new();
    // The program: a little changed.
    let old = bytes(300_000, 1);
    let mut b = old.clone();
    b.splice(70_000..70_000, bytes(900, 2));
    b[5] ^= 1;
    home.put("pyr.exe", &old);
    let piece = site.put("pyr.exe.from-1", make::patch(&old, &b).unwrap());
    files.push(File { path: "pyr.exe".into(), sha256: sha256_hex(&b), size: b.len() as u64, run: true, patches: vec![Patch { from: "cd".repeat(32), piece: piece.clone() }, Patch { from: sha256_hex(&old), piece }], ..Default::default() });
    new.insert("pyr.exe", b);
    // One that's the same as it was.
    let same = bytes(40_000, 3);
    home.put("vps/pyr-server", &same);
    files.push(File { path: "vps/pyr-server".into(), sha256: sha256_hex(&same), size: same.len() as u64, run: true, ..Default::default() });
    new.insert("vps/pyr-server", same);
    // A small one, that comes whole.
    let text = b"Pyr 2. Read me.".repeat(9);
    home.put("README.txt", b"Pyr 1.");
    let whole = site.put("README.txt.whole", make::pack(&text).unwrap());
    files.push(File { path: "README.txt".into(), sha256: sha256_hex(&text), size: text.len() as u64, whole: Some(whole), ..Default::default() });
    new.insert("README.txt", text);
    // One the person left out of the setup.
    files.push(File { path: "pyr-bot.exe".into(), sha256: "ef".repeat(32), size: 9, run: true, optional: true, ..Default::default() });
    // The icon: there, as it was.
    let icon = bytes(2_000, 4);
    home.put("icons/pyr-1.ico", &icon);
    files.push(File { path: "icons/pyr-1.ico".into(), sha256: sha256_hex(&icon), size: 2_000, setup: true, ..Default::default() });
    new.insert("icons/pyr-1.ico", icon);
    Case { home, site, list: List { version: "2.0.0".into(), files }, new }
}

impl Case {
    fn build(&self, into: &Dir, all: bool) -> Result<u64, String> {
        self.list.check("2.0.0")?;
        let p = plan(&self.list, &self.home.0)?;
        let mut came = 0;
        p.build(&into.0, all, &|a, n| self.site.fetch(a, n), |n| came += n)?;
        assert_eq!(came, p.bytes(), "what came was told of as it came");
        Ok(came)
    }
}

#[test]
fn only_what_changed_is_brought_and_everything_ends_up_new() {
    let c = case("whole-way");
    let (into, old) = (Dir::new("whole-way-new"), Dir::new("whole-way-old"));
    let came = c.build(&into, false).unwrap();
    // The two that changed, and a small part of what they are.
    assert_eq!(into.all().iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>(), ["README.txt", "pyr.exe"]);
    assert!(came < 5_000, "{came} bytes for 300 KB");
    let mut asked = c.site.asked.lock().unwrap().clone();
    asked.sort();
    assert_eq!(asked, ["README.txt.whole", "pyr.exe.from-1"]);
    // Nothing of the one in use has changed yet.
    assert_ne!(c.home.has("pyr.exe").as_ref(), c.new.get("pyr.exe"));
    let before = c.home.all();
    let p = plan(&c.list, &c.home.0).unwrap();
    let mut changed = p.changed();
    changed.sort();
    assert_eq!(changed, ["README.txt", "pyr.exe"]);
    let placed = place(&into.0, &c.home.0, &old.0, &["README.txt", "pyr.exe"]).unwrap();
    for (path, b) in &c.new {
        assert_eq!(c.home.has(path).as_ref(), Some(b), "{path}");
    }
    assert!(c.home.has("pyr-bot.exe").is_none(), "what was left out stays out");
    // Now there's nothing more to do.
    assert_eq!((plan(&c.list, &c.home.0).unwrap().bytes(), plan(&c.list, &c.home.0).unwrap().changed().len()), (0, 0));
    // And back.
    placed.undo().unwrap();
    assert_eq!(c.home.all(), before);
}

/// Linux: a folder of its own for each version. Everything's in it, what didn't change too.
#[test]
fn a_whole_folder_of_its_own() {
    let c = case("folder");
    let into = Dir::new("folder-new");
    c.build(&into, true).unwrap();
    for (path, b) in &c.new {
        assert_eq!(into.has(path).as_ref(), Some(b), "{path}");
    }
    assert_eq!(into.all().len(), c.new.len());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &str| std::fs::metadata(into.0.join(p)).unwrap().permissions().mode() & 0o777;
        assert_eq!((mode("pyr.exe"), mode("vps/pyr-server"), mode("README.txt")), (0o755, 0o755, 0o644));
    }
}

#[test]
fn what_cant_be_made_is_left_to_the_setup() {
    // A program that's none of the versions there's a patch of.
    let c = case("another");
    c.home.put("pyr.exe", b"somebody else's");
    assert!(plan(&c.list, &c.home.0).unwrap_err().contains("pyr.exe is none of the versions"));
    // One that's gone, and can't come whole.
    std::fs::remove_file(c.home.0.join("pyr.exe")).unwrap();
    assert!(plan(&c.list, &c.home.0).unwrap_err().contains("pyr.exe isn't here"));
    // A new icon: the shortcuts have its name, and the setup writes those.
    let c = case("icon");
    std::fs::rename(c.home.0.join("icons/pyr-1.ico"), c.home.0.join("icons/pyr-0.ico")).unwrap();
    assert!(plan(&c.list, &c.home.0).unwrap_err().contains("the setup sees to that one"));
    // A small one that's gone only comes.
    let c = case("small");
    std::fs::remove_file(c.home.0.join("README.txt")).unwrap();
    let into = Dir::new("small-new");
    c.build(&into, false).unwrap();
    assert_eq!(into.has("README.txt").as_ref(), c.new.get("README.txt"));
    // What was left out, once it's there, is brought up to date like the rest (here: it can't be).
    c.home.put("pyr-bot.exe", b"an old bot");
    assert!(plan(&c.list, &c.home.0).unwrap_err().contains("pyr-bot.exe"));
}

#[test]
fn what_comes_wrong_makes_nothing() {
    // Another file at the address, a patch cut short, one that's gone.
    for (i, wrong) in [Some(b"a page of the website".to_vec()), Some(Vec::new()), None].into_iter().enumerate() {
        let mut c = case(&format!("wrong-{i}"));
        let before = c.home.all();
        match wrong {
            Some(b) => {
                c.site.files.insert("pyr.exe.from-1".into(), b);
            }
            None => {
                c.site.files.remove("pyr.exe.from-1");
            }
        }
        let into = Dir::new(&format!("wrong-{i}-new"));
        let e = c.build(&into, false).unwrap_err();
        assert!(e.contains("isn't what the list says") || e == "404", "{e}");
        assert_eq!(c.home.all(), before);
    }
    // The patch the list means, but what it makes isn't the file the list says.
    let mut c = case("wrong-made");
    c.list.files[0].sha256 = "12".repeat(32);
    let into = Dir::new("wrong-made-new");
    assert!(c.build(&into, false).unwrap_err().contains("didn't come out as it should"));
    // Or it would make a bigger one than the list says; or a whole one is bigger.
    let mut c = case("wrong-size");
    c.list.files[0].size -= 1;
    assert!(c.build(&Dir::new("wrong-size-new"), false).is_err());
    let mut c = case("wrong-size-whole");
    c.list.files[2].size -= 1;
    assert!(c.build(&Dir::new("wrong-size-whole-new"), false).unwrap_err().contains("README.txt didn't come out"));
}

/// Something's in the way of the second file: the first is taken out again, and everything's as it was.
#[test]
fn all_of_them_or_none() {
    let c = case("none");
    let (into, old) = (Dir::new("none-new"), Dir::new("none-old"));
    c.build(&into, false).unwrap();
    let before = c.home.all();
    // (Not made: as if it had been taken away in between.)
    std::fs::remove_file(into.0.join("pyr.exe")).unwrap();
    let e = place(&into.0, &c.home.0, &old.0, &["README.txt", "pyr.exe"]).unwrap_err();
    assert!(e.contains("couldn't put the new pyr.exe in place") && !e.contains("couldn't be put back"), "{e}");
    assert_eq!(c.home.all(), before);
    // The old one can't be moved aside: a folder with something in it is where it would go.
    let c = case("none-2");
    let (into, old) = (Dir::new("none-2-new"), Dir::new("none-2-old"));
    c.build(&into, false).unwrap();
    let before = c.home.all();
    old.put("pyr.exe/in the way", b"x");
    assert!(place(&into.0, &c.home.0, &old.0, &["README.txt", "pyr.exe"]).is_err());
    assert_eq!(c.home.all(), before);
}

/// The new program taken away once it's in place, as a virus scanner might: the old one goes back all the same.
/// (It didn't, and there was no Pyr left to open.)
#[test]
fn the_old_one_goes_back_though_the_new_ones_gone() {
    let c = case("taken");
    let (into, old) = (Dir::new("taken-new"), Dir::new("taken-old"));
    c.build(&into, false).unwrap();
    let before = c.home.all();
    let placed = place(&into.0, &c.home.0, &old.0, &["README.txt", "pyr.exe"]).unwrap();
    assert_ne!(c.home.all(), before);
    std::fs::remove_file(c.home.0.join("pyr.exe")).unwrap();
    placed.undo().unwrap();
    assert_eq!(c.home.all(), before);
}

/// What's left of earlier updates goes, once it's old enough; what isn't Pyr's own stays.
#[test]
fn tidied_up_after() {
    let home = Dir::new("tidy");
    home.put("pyr.exe", b"in use");
    home.put("update/old-1/vps/x", b"old");
    home.put("update/new-2/pyr.exe", b"half made");
    let work = home.0.join("update");
    assert!(leftovers(&work, Duration::from_secs(3600)).is_empty(), "not yet");
    let mut left = leftovers(&work, Duration::ZERO);
    left.sort();
    assert_eq!(left, [work.join("new-2"), work.join("old-1")]);
    // (One update's going on meanwhile: only what was found before it is taken away.)
    home.put("update/new-3/pyr.exe", b"being made");
    assert!(clear(&left));
    assert_eq!(home.all().iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>(), ["pyr.exe", "update/new-3/pyr.exe"]);
    assert!(clear(&leftovers(&work, Duration::ZERO)));
    assert_eq!(home.all(), [("pyr.exe".to_string(), b"in use".to_vec())]);
    assert!(!work.exists());
    // (Nothing there to tidy.)
    assert!(leftovers(&work, Duration::ZERO).is_empty() && clear(&[]) && clear(&left));
}

/// On Windows, a program that's running: its file is moved aside and the new one takes its place, and it goes
/// on running; and back again.
#[cfg(windows)]
#[test]
fn a_running_program_is_replaced_and_put_back() {
    let home = Dir::new("running");
    let (new, old) = (Dir::new("running-new"), Dir::new("running-old"));
    let ping = std::fs::read(r"C:\Windows\System32\PING.EXE").unwrap();
    home.put("pyr.exe", &ping);
    new.put("pyr.exe", b"the new one");
    let mut running = std::process::Command::new(home.0.join("pyr.exe")).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(400));
    assert!(std::fs::write(home.0.join("pyr.exe"), b"x").is_err(), "Windows won't have it written over while it runs");
    let placed = place(&new.0, &home.0, &old.0, &["pyr.exe"]).unwrap();
    assert_eq!(home.has("pyr.exe").unwrap(), b"the new one");
    assert!(running.try_wait().unwrap().is_none(), "still running");
    placed.undo().unwrap();
    assert_eq!(home.has("pyr.exe").unwrap(), ping);
    // Moved aside again, and left there: what's in use stays, and goes another time.
    new.put("pyr.exe", b"the new one");
    let _ = place(&new.0, &home.0, &home.0.join("update").join("old-1"), &["pyr.exe"]).unwrap();
    let left = leftovers(&home.0.join("update"), Duration::ZERO);
    assert!(!clear(&left) && home.has("update/old-1/pyr.exe").is_some(), "in use");
    running.kill().unwrap();
    running.wait().unwrap();
    std::thread::sleep(Duration::from_millis(200));
    assert!(clear(&left) && !home.0.join("update").exists());
}

/// Something holding on to the file for a moment (a virus scanner) is waited for; for good, and it's an error
/// that changes nothing.
#[cfg(windows)]
#[test]
fn a_file_held_for_a_moment_is_waited_for() {
    use std::os::windows::fs::OpenOptionsExt;
    let home = Dir::new("held");
    let (new, old) = (Dir::new("held-new"), Dir::new("held-old"));
    home.put("pyr.exe", b"old");
    new.put("pyr.exe", b"new");
    let hold = || std::fs::OpenOptions::new().read(true).share_mode(1).open(new.0.join("pyr.exe")).unwrap();
    let h = hold();
    let there = home.0.join("pyr.exe");
    let t = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(700));
        // (All that while the old one's in its place: there's never a while with none.)
        let was = std::fs::read(&there);
        drop(h);
        was.unwrap()
    });
    place(&new.0, &home.0, &old.0, &["pyr.exe"]).unwrap().undo().unwrap();
    assert_eq!(t.join().unwrap(), b"old");
    assert_eq!(home.has("pyr.exe").unwrap(), b"old");
    let old = Dir::new("held-old-2");
    new.put("pyr.exe", b"new");
    let h = hold();
    assert!(place(&new.0, &home.0, &old.0, &["pyr.exe"]).unwrap_err().contains("couldn't put the new pyr.exe in place"));
    drop(h);
    assert_eq!(home.has("pyr.exe").unwrap(), b"old");
}

#[test]
fn a_hash_is_the_files() {
    let d = Dir::new("hash");
    let b = bytes(700_001, 9);
    d.put("x", &b);
    assert_eq!(hash_file(&d.0.join("x")).unwrap(), Some(sha256_hex(&b)));
    assert_eq!(hash_file(&d.0.join("y")).unwrap(), None);
}
