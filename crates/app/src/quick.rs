//! An update by what changed (0.16.26). Blue, Dec 22: "I want Pyr updates to work just like the
//! Hearthbound update, speed it up by only updating what has changed. Make updates faster, just like we did
//! in Hearthbound."
//!
//! The release file says where a version's files are, each by itself (`Manifest::parts`). Pyr looks at its own
//! against them and brings only what it needs: patches of the programs, some 10 MB where the setup is 106. The
//! new files are made in a folder beside the ones in use while you carry on, call and all ([`get`]); then
//! they change places in a moment ([`Made::put_in_place`]), and the new Pyr opens as after any update. If it
//! closes as it opens, the ones before go back ([`Undo`]). The work itself, and its tests: crates/parts.
//!
//! Anything in the way (a Pyr more than a few versions old, a file that's been changed, no room, a virus
//! scanner that won't let go) and it's the whole setup, as it always was (`Updater::download`).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use pyr_parts::List;
use pyr_proto::release::{Asset, Manifest};

/// Pyr's own program, which goes in last.
const PROGRAM: &str = if cfg!(windows) { "pyr.exe" } else { "pyr" };
/// Past this much of the whole download, the whole of it is as good.
const WORTH_IT: f64 = 0.7;
/// The list of a version's files is some 10 KB.
const MOST_LIST: u64 = 4_000_000;

/// The new files, made and checked, waiting to go in.
#[derive(Clone, Debug)]
pub struct Made {
    #[cfg_attr(windows, allow(dead_code))]
    version: String,
    /// The folder they were made in.
    new: PathBuf,
    /// Where they go: Pyr's folder (on Linux, the one its versions' folders are in).
    home: PathBuf,
    /// What changed, in the order it goes in. (On Linux the whole folder goes in at once.)
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    files: Vec<String>,
}

/// What puts the Pyr before an update back, if the new one doesn't open.
#[derive(Debug)]
pub enum Undo {
    #[cfg_attr(not(windows), allow(dead_code))]
    Files(pyr_parts::Placed),
    /// (0.16.29) The whole setup, which sets the program there was aside as it goes in: Pyr's folder.
    #[cfg_attr(not(windows), allow(dead_code))]
    Setup(PathBuf),
    /// Pyr in your home folder: the version `current` pointed at before.
    #[cfg(target_os = "linux")]
    Folder { root: PathBuf, before: String },
}

/// The program there was before a setup went in, from where the setup put it aside to where it was. (It's this very one, and it's running: it can be
/// copied, and nothing's taken away before its copy is whole.)
fn setup_back(dir: &Path) -> Result<(), String> {
    let (there, aside, copy) = (dir.join("pyr.exe"), dir.join("pyr.exe.old"), dir.join("pyr.exe.back"));
    if !aside.is_file() {
        return Err("the Pyr before it isn't there any more".into());
    }
    std::fs::copy(&aside, &copy).map_err(|e| format!("couldn't copy the Pyr before it: {e}"))?;
    if std::fs::rename(&copy, &there).is_err() {
        // (Something's holding the new one: it's moved out of the way.)
        let away = dir.join("pyr.exe.new");
        let _ = std::fs::remove_file(&away);
        std::fs::rename(&there, &away).and_then(|_| std::fs::rename(&copy, &there)).map_err(|e| format!("couldn't put the Pyr before it back: {e}"))?;
    }
    Ok(())
}

impl Undo {
    /// What takes back what a setup's just put in, if it left this Pyr beside it.
    pub fn of_the_setup() -> Option<Undo> {
        if !cfg!(windows) {
            return None;
        }
        let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
        dir.join("pyr.exe.old").is_file().then_some(Undo::Setup(dir))
    }

    pub fn back(self) -> Result<(), String> {
        match self {
            Undo::Files(placed) => placed.undo(),
            Undo::Setup(dir) => {
                setup_back(&dir)?;
                // (The setup had put its own version there.)
                #[cfg(windows)]
                list_this_version(&dir);
                Ok(())
            }
            #[cfg(target_os = "linux")]
            Undo::Folder { root, before } => {
                crate::home_install::go_back(&root, &before)?;
                integrate(&root);
                Ok(())
            }
        }
    }
}

/// The folder this Pyr runs from, if that's one the setup made (on Linux, one of the home folder's): there it
/// can be brought up to date file by file.
fn installed() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.to_path_buf();
    #[cfg(windows)]
    let ours = exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case(PROGRAM)) && dir.join("Uninstall Pyr.exe").is_file();
    #[cfg(target_os = "linux")]
    let ours = crate::home_install::running().is_some() && exe.file_name().is_some_and(|n| n == PROGRAM);
    #[cfg(not(any(windows, target_os = "linux")))]
    let ours = false;
    ours.then_some(dir)
}

fn random() -> String {
    pyr_proto::crypto::random_bytes::<8>().iter().map(|b| format!("{b:02x}")).collect()
}

/// Brings what changed since this version and makes the new files of it. `whole`: how big the whole download
/// is. `progress(done, total)` in bytes. An error is why it's the whole one, then (for the log).
pub fn get(m: &Manifest, whole: u64, progress: impl FnMut(u64, u64)) -> Result<Made, String> {
    let parts = m.parts.as_ref().and_then(|p| if cfg!(windows) { p.windows.as_ref() } else { p.linux.as_ref() }).ok_or("this release doesn't come file by file")?;
    let here = installed().ok_or("this Pyr isn't one the setup installed")?;
    // (On Linux each version has a folder of its own, beside the others.)
    let home = if cfg!(windows) { here.clone() } else { here.parent().ok_or("no folder for its versions")?.to_path_buf() };
    get_for(parts, &m.version, &here, &home, whole, progress)
}

fn get_for(parts: &Asset, version: &str, here: &Path, home: &Path, whole: u64, mut progress: impl FnMut(u64, u64)) -> Result<Made, String> {
    let start = Instant::now();
    if parts.size > MOST_LIST {
        return Err("its list of files is far too long".into());
    }
    let agent = crate::plugins::install::agent();
    let fetch = |a: &Asset, came: &mut dyn FnMut(u64)| crate::plugins::install::download(&agent, &a.url, a.size, &a.sha256, came);
    let list = List::read(&fetch(parts, &mut |_| {})?, version)?;
    let plan = pyr_parts::plan(&list, here)?;
    let total = plan.bytes();
    if total as f64 > whole as f64 * WORTH_IT {
        return Err(format!("{:.1} MB of it changed, of {:.1}", total as f64 / 1e6, whole as f64 / 1e6));
    }
    progress(0, total);
    let new = match cfg!(windows) {
        true => home.join(pyr_parts::WORK).join(format!("new-{}", random())),
        false => home.join(format!(".incoming-{}", random())),
    };
    std::fs::create_dir_all(&new).map_err(|e| format!("couldn't make a folder for the update: {e}"))?;
    let mut done = 0;
    let built = plan.build(&new, cfg!(not(windows)), &fetch, |n| {
        done += n;
        progress(done, total);
    });
    if let Err(e) = built {
        let _ = std::fs::remove_dir_all(&new);
        return Err(e);
    }
    let mut files: Vec<String> = plan.changed().into_iter().map(String::from).collect();
    files.sort_by_key(|f| (f == PROGRAM, f.clone()));
    tracing::info!("Pyr {version}'s files are ready: {} changed, {:.1} MB brought instead of {:.1}, in {:.1} s", files.len(), total as f64 / 1e6, whole as f64 / 1e6, start.elapsed().as_secs_f32());
    Ok(Made { version: version.to_string(), new, home: home.to_path_buf(), files })
}

impl Made {
    /// (0.16.29) The program among them, to see whether it'd open here; the one that's here already, if it hasn't changed.
    pub fn program(&self) -> PathBuf {
        let new = self.new.join(PROGRAM);
        if new.is_file() { new } else { self.home.join(PROGRAM) }
    }

    /// Whether they're still where they were made.
    pub fn is_here(&self) -> bool {
        self.new.is_dir()
    }

    /// The new files in their places, all of them or (an error) none; what puts it back.
    pub fn put_in_place(&self) -> Result<Option<Undo>, String> {
        let start = Instant::now();
        let done = self.go_in();
        match &done {
            Ok(_) => {
                tracing::info!("the new files are in place, in {} ms", start.elapsed().as_millis());
                #[cfg(target_os = "linux")]
                integrate(&self.home);
            }
            Err(_) => {
                let _ = std::fs::remove_dir_all(&self.new);
            }
        }
        done
    }

    /// Windows: the ones there are moved aside (this very program's too, which Windows allows while it runs).
    #[cfg(not(target_os = "linux"))]
    fn go_in(&self) -> Result<Option<Undo>, String> {
        let old = self.home.join(pyr_parts::WORK).join(format!("old-{}", random()));
        let files: Vec<&str> = self.files.iter().map(String::as_str).collect();
        let placed = pyr_parts::place(&self.new, &self.home, &old, &files)?;
        let _ = std::fs::remove_dir_all(&self.new);
        Ok(Some(Undo::Files(placed)))
    }

    /// Linux: the new version's folder beside the last one's, and `current` pointing at it.
    #[cfg(target_os = "linux")]
    fn go_in(&self) -> Result<Option<Undo>, String> {
        let before = crate::home_install::go_in(&self.new, &self.version, &self.home)?;
        Ok(before.map(|before| Undo::Folder { root: self.home.clone(), before }))
    }
}

/// The apps menu's entry, the icon and the rest, put right for the version `current` points at.
#[cfg(target_os = "linux")]
fn integrate(root: &Path) {
    for note in crate::home_install::integrate(root) {
        tracing::warn!("Pyr in the home folder: {note}");
    }
}

/// Takes away what earlier updates left behind (the programs before the last one, half an update), `age` old
/// at least; the updater's thread does, a while after Pyr starts. (On Linux each update sees to that itself.)
pub fn tidy(age: Duration) {
    #[cfg(windows)]
    if let Some(dir) = installed() {
        pyr_parts::clear(&pyr_parts::leftovers(&dir.join(pyr_parts::WORK), age));
    }
    #[cfg(not(windows))]
    let _ = age;
}

/// This Pyr's window is up after an update: the program files before it go as soon as the Pyr that updated has
/// closed (the setup leaves pyr.exe.old, and an update by what changed a folder in `update`), and Windows' list
/// of installed programs says this version.
#[cfg(windows)]
pub fn after_an_update() {
    let Ok(exe) = std::env::current_exe() else { return };
    let mut left: Vec<PathBuf> = ["exe.old", "exe.new"].map(|e| exe.with_extension(e)).into_iter().filter(|p| p.exists()).collect();
    if let Some(dir) = installed() {
        left.extend(pyr_parts::leftovers(&dir.join(pyr_parts::WORK), Duration::ZERO));
        list_this_version(&dir);
    }
    if left.is_empty() {
        return;
    }
    let _ = std::thread::Builder::new().name("pyr-update-tidy".into()).spawn(move || {
        // (The old Pyr closes a moment after this one's up. The connector may go on for as long as the Claude
        // app does: then it's for another time, see `tidy`.)
        for _ in 0..30 {
            std::thread::sleep(Duration::from_secs(2));
            if pyr_parts::clear(&left) {
                break;
            }
        }
    });
}

/// Windows' list of installed programs (Settings, Apps): the setup writes the version there, and an update by
/// what changed has no setup. Only for the Pyr that's listed.
#[cfg(windows)]
fn list_this_version(dir: &Path) {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegGetValueW, RegSetKeyValueW};
    use windows::core::{PCWSTR, w};
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Pyr");
    let read = |name: PCWSTR| unsafe {
        let mut buf = vec![0u16; 1024];
        let mut len = (buf.len() * 2) as u32;
        let r = RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut len));
        (r == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]))
    };
    let version = crate::update::current_version();
    let this_one = read(w!("InstallLocation")).is_some_and(|at| at.trim_end_matches('\\').eq_ignore_ascii_case(&dir.display().to_string()));
    if !this_one || read(w!("DisplayVersion")).as_deref() == Some(version) {
        return;
    }
    let data: Vec<u16> = version.encode_utf16().chain(std::iter::once(0)).collect();
    let r = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key, w!("DisplayVersion"), REG_SZ.0, Some(data.as_ptr() as *const _), (data.len() * 2) as u32) };
    if r == ERROR_SUCCESS {
        tracing::info!("Windows' list of installed programs says Pyr {version} now");
    } else {
        tracing::info!("couldn't bring Windows' list of installed programs up to date: {r:?}");
    }
}

#[cfg(test)]
mod setup_tests {
    use super::*;

    /// (0.16.29) A setup that Windows let in has put in a Pyr that Windows won't open: the one before it goes back where it was, still running from
    /// where the setup put it aside, and it's all there at every moment. With none put aside, what's there stays.
    #[test]
    fn what_a_setup_put_in_goes_back_out() {
        let dir = std::env::temp_dir().join(format!("pyr-setup-back-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (there, aside) = (dir.join("pyr.exe"), dir.join("pyr.exe.old"));
        std::fs::write(&there, b"the new one").unwrap();
        assert!(Undo::Setup(dir.clone()).back().is_err());
        assert_eq!(std::fs::read(&there).unwrap(), b"the new one");
        // (On Windows, a program that runs all through it, as Pyr does.)
        #[cfg(windows)]
        let (before, mut running) = {
            let ping = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32/PING.EXE");
            std::fs::copy(ping, &there).unwrap();
            let running = std::process::Command::new(&there).args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
            std::thread::sleep(Duration::from_millis(300));
            let before = std::fs::read(&there).unwrap();
            assert!(std::fs::remove_file(&there).is_err(), "it's running");
            std::fs::rename(&there, &aside).unwrap();
            std::fs::write(&there, b"the new one").unwrap();
            (before, running)
        };
        #[cfg(not(windows))]
        let before = {
            std::fs::write(&aside, b"the one before").unwrap();
            b"the one before".to_vec()
        };
        Undo::Setup(dir.clone()).back().unwrap();
        assert_eq!(std::fs::read(&there).unwrap(), before);
        assert!(!dir.join("pyr.exe.back").exists());
        #[cfg(windows)]
        {
            assert!(running.try_wait().unwrap().is_none(), "it went on running");
            let mut again = std::process::Command::new(&there).args(["-n", "1", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().expect("it opens");
            let _ = (again.wait(), running.kill(), running.wait());
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::io::{BufRead, Write};
    use std::sync::Arc;

    use pyr_parts::{File, Patch, make};
    use pyr_proto::release::sha256_hex;

    /// A website on this PC: what's at each path.
    fn site(files: HashMap<String, Vec<u8>>) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        let files = Arc::new(files);
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let files = files.clone();
                std::thread::spawn(move || {
                    let mut r = std::io::BufReader::new(s.try_clone().unwrap());
                    let mut s = s;
                    loop {
                        let mut line = String::new();
                        if r.read_line(&mut line).unwrap_or(0) == 0 {
                            return;
                        }
                        let path = line.split(' ').nth(1).unwrap_or("").to_string();
                        while r.read_line(&mut line).unwrap_or(0) > 2 {}
                        let (code, body) = files.get(&path).map_or(("404 Not Found", &b""[..]), |b| ("200 OK", &b[..]));
                        let _ = s.write_all(format!("HTTP/1.1 {code}\r\nContent-Length: {}\r\n\r\n", body.len()).as_bytes()).and_then(|()| s.write_all(body));
                    }
                });
            }
        });
        url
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

    /// Pyr 1.0.0 in a folder as this system has it, and a website with what 1.0.1 changed: the folder, the
    /// list's place, and the new program.
    struct Case {
        dir: PathBuf,
        here: PathBuf,
        home: PathBuf,
        parts: Asset,
        program: Vec<u8>,
        same: Vec<u8>,
    }

    fn case(name: &str, break_it: impl Fn(&mut HashMap<String, Vec<u8>>)) -> Case {
        let dir = std::env::temp_dir().join(format!("pyr-quick-{name}-{}-{}", std::process::id(), random()));
        // (On Linux each version has its folder, and `current` points at it.)
        let home = dir.join("app");
        let here = if cfg!(windows) { home.clone() } else { home.join("1.0.0") };
        std::fs::create_dir_all(here.join("vps")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("1.0.0", home.join("current")).unwrap();
        let old = bytes(200_000, 1);
        let mut program = old.clone();
        program.splice(90_000..90_100, bytes(400, 2));
        let same = bytes(30_000, 3);
        let marker = |v: &str| format!("{{\"version\": \"{v}\"}}\n").into_bytes();
        std::fs::write(here.join(PROGRAM), &old).unwrap();
        std::fs::write(here.join("vps").join("server"), &same).unwrap();
        std::fs::write(here.join("pyr-home.json"), marker("1.0.0")).unwrap();
        #[cfg(unix)]
        for f in [PROGRAM, "vps/server"] {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(here.join(f), std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let mut files = HashMap::new();
        let mut piece = |name: &str, b: Vec<u8>| {
            let a = Asset { url: name.into(), sha256: sha256_hex(&b), size: b.len() as u64 };
            files.insert(name.to_string(), b);
            a
        };
        let patch = piece("/parts/1.0.1/pyr.from-1", make::patch(&old, &program).unwrap());
        let whole = piece("/parts/1.0.1/home.whole", make::pack(&marker("1.0.1")).unwrap());
        let mut list = List {
            version: "1.0.1".into(),
            files: vec![
                File { path: PROGRAM.into(), sha256: sha256_hex(&program), size: program.len() as u64, run: true, patches: vec![Patch { from: sha256_hex(&old), piece: patch }], ..Default::default() },
                File { path: "vps/server".into(), sha256: sha256_hex(&same), size: same.len() as u64, run: true, ..Default::default() },
                File { path: "pyr-home.json".into(), sha256: sha256_hex(&marker("1.0.1")), size: marker("1.0.1").len() as u64, whole: Some(whole), ..Default::default() },
            ],
        };
        break_it(&mut files);
        // (The pieces' addresses, once the website's own is known: the list is on a second one.)
        let url = site(files);
        for f in &mut list.files {
            f.whole.iter_mut().for_each(|w| w.url = format!("{url}{}", w.url));
            f.patches.iter_mut().for_each(|p| p.piece.url = format!("{url}{}", p.piece.url));
        }
        let text = serde_json::to_vec(&list).unwrap();
        let mut parts = Asset { url: String::new(), sha256: sha256_hex(&text), size: text.len() as u64 };
        parts.url = format!("{}/list.json", site(HashMap::from([("/list.json".to_string(), text)])));
        Case { dir, here, home, parts, program, same }
    }

    impl Case {
        /// The Pyr there is to open.
        fn now(&self) -> Vec<u8> {
            let dir = if cfg!(windows) { self.home.clone() } else { self.home.join("current") };
            assert_eq!(std::fs::read(dir.join("vps").join("server")).unwrap(), self.same);
            std::fs::read(dir.join(PROGRAM)).unwrap()
        }

        /// What's been left behind in the folders updates are made in.
        fn left(&self) -> Vec<String> {
            let at = if cfg!(windows) { self.home.join(pyr_parts::WORK) } else { self.home.clone() };
            std::fs::read_dir(at).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with("new-") || n.starts_with('.')).collect()).unwrap_or_default()
        }
    }

    impl Drop for Case {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn an_update_by_what_changed_goes_in_and_back() {
        let c = case("in", |_| {});
        let mut told = Vec::new();
        let made = get_for(&c.parts, "1.0.1", &c.here, &c.home, 100_000, |done, total| told.push((done, total))).unwrap();
        let total = told[0].1;
        assert!(total < 5_000, "{total} bytes brought for a program of 200,000");
        assert_eq!((told[0], *told.last().unwrap()), ((0, total), (total, total)));
        assert!(told.is_sorted());
        assert_eq!(made.files.last().map(String::as_str), Some(PROGRAM), "Pyr's program goes in last");
        let old = c.now();
        assert_ne!(old, c.program, "nothing's changed till it goes in");
        let undo = made.go_in().unwrap().expect("there was one before");
        assert_eq!(c.now(), c.program);
        assert!(c.left().is_empty(), "{:?}", c.left());
        // The new one doesn't open: back. (Without the apps menu, which is the PC's own.)
        match undo {
            Undo::Files(p) => p.undo().unwrap(),
            Undo::Setup(_) => unreachable!("no setup went in"),
            #[cfg(target_os = "linux")]
            Undo::Folder { root, before } => crate::home_install::go_back(&root, &before).unwrap(),
        }
        assert_eq!(c.now(), old);
    }

    /// Whatever's wrong, nothing here has changed, nothing's left behind, and the whole download is next.
    #[test]
    fn anything_wrong_and_its_the_whole_update() {
        let get = |c: &Case, whole| get_for(&c.parts, "1.0.1", &c.here, &c.home, whole, |_, _| {});
        // A piece that's gone from the website, or isn't the one it should be.
        for (name, change) in [("gone", None), ("other", Some(b"<html>".to_vec()))] {
            let c = case(name, |f| match &change {
                None => drop(f.remove("/parts/1.0.1/pyr.from-1")),
                Some(b) => drop(f.insert("/parts/1.0.1/pyr.from-1".into(), b.clone())),
            });
            let old = c.now();
            assert!(get(&c, 100_000).is_err(), "{name}");
            assert_eq!(c.now(), old);
            assert!(c.left().is_empty(), "{name}: {:?}", c.left());
        }
        let c = case("rest", |_| {});
        // Hardly less than the whole of it.
        assert!(get(&c, 500).unwrap_err().contains("MB of it changed"));
        // A list that isn't the one the release signed, another version's, or gone.
        let wrong = |change: &dyn Fn(&mut Asset)| {
            let mut a = c.parts.clone();
            change(&mut a);
            get_for(&a, "1.0.1", &c.here, &c.home, 100_000, |_, _| {})
        };
        assert!(wrong(&|a| a.sha256 = "00".repeat(32)).is_err());
        assert!(wrong(&|a| a.url.push('x')).is_err());
        assert!(wrong(&|a| a.size = MOST_LIST + 1).unwrap_err().contains("too long"));
        assert!(get_for(&c.parts, "1.0.2", &c.here, &c.home, 100_000, |_, _| {}).unwrap_err().contains("1.0.1, not 1.0.2"));
        // A program here that's no version's.
        std::fs::write(c.here.join(PROGRAM), b"changed by hand").unwrap();
        assert!(get(&c, 100_000).unwrap_err().contains("none of the versions"));
        assert!(c.left().is_empty());
        // And a Pyr that isn't an installed one (this test's own program) never asks for any of it.
        let m = Manifest { version: "1.0.1".into(), parts: Some(pyr_proto::release::Parts { windows: Some(c.parts.clone()), linux: Some(c.parts.clone()) }), ..Default::default() };
        assert!(super::get(&m, 100_000, |_, _| {}).unwrap_err().contains("isn't one the setup installed"));
        assert!(super::get(&Manifest { parts: None, ..m }, 100_000, |_, _| {}).unwrap_err().contains("doesn't come file by file"));
    }
}
