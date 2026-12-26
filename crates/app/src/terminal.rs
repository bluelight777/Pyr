//! (0.17.1) A program that lives in a terminal, opened in a window of its own: Claude Code, for the Studio.

use std::path::Path;

/// A window that was opened, to ask whether it's over with it.
#[derive(Debug)]
pub struct Window {
    /// The program that was started, as Windows has it.
    #[cfg(windows)]
    it: isize,
    #[cfg(not(windows))]
    over: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

#[cfg(windows)]
impl Window {
    /// What was started in it has ended, and the window's closed with that.
    pub fn is_over(&self) -> bool {
        use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
        // SAFETY: the handle's ours till this is dropped, and it isn't waited for.
        unsafe { windows::Win32::System::Threading::WaitForSingleObject(HANDLE(self.it as *mut _), 0) == WAIT_OBJECT_0 }
    }
}

#[cfg(windows)]
impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: it's ours, and let go of once.
        let _ = unsafe { windows::Win32::Foundation::CloseHandle(windows::Win32::Foundation::HANDLE(self.it as *mut _)) };
    }
}

#[cfg(not(windows))]
impl Window {
    /// It's closed, as far as that's known. (Some terminals hand their windows to a program of theirs, there already or started for it, and nobody says when one of those closes.)
    pub fn is_over(&self) -> bool {
        self.over.load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// Opens `program` in a terminal, at `dir`. `small`: on the taskbar, with what they're at left before them. (Only Windows can be told that.)
#[cfg(windows)]
pub fn open(program: &Path, args: &[String], dir: &Path, small: bool) -> Result<Window, String> {
    use std::os::windows::ffi::OsStrExt;

    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{CREATE_NEW_CONSOLE, CreateProcessW, PROCESS_INFORMATION, STARTF_USESHOWWINDOW, STARTUPINFOW};
    use windows::Win32::UI::WindowsAndMessaging::{SW_SHOWMINNOACTIVE, SW_SHOWNORMAL};
    use windows::core::{PCWSTR, PWSTR};

    let line = line(program, args);
    // (The old console's own window, for a trial on a desktop nobody sees: the new terminal opens on the one they're at.)
    #[cfg(debug_assertions)]
    let line = if std::env::var_os("PYR_DEV_CONHOST").is_some() { format!("conhost.exe {line}") } else { line };
    let mut line: Vec<u16> = line.encode_utf16().chain([0]).collect();
    let dir: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
    // (Not by `std::process`: it hands on what Pyr itself was given to write to, and where that's nowhere at all, as after an update, a program that finds it has no screen says
    // nothing and is gone.)
    let how = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, dwFlags: STARTF_USESHOWWINDOW, wShowWindow: if small { SW_SHOWMINNOACTIVE } else { SW_SHOWNORMAL }.0 as u16, ..Default::default() };
    let mut it = PROCESS_INFORMATION::default();
    // SAFETY: both texts end in a nought and outlive the call, the line's its own to write in, and of the two handles it gives one is let go of, and the other's the window's to.
    unsafe {
        CreateProcessW(None, Some(PWSTR(line.as_mut_ptr())), None, None, false, CREATE_NEW_CONSOLE, None, PCWSTR(dir.as_ptr()), &how, &mut it).map_err(|e| e.message())?;
        let _ = CloseHandle(it.hThread);
    }
    Ok(Window { it: it.hProcess.0 as isize })
}

/// The line that starts it. (npm's `claude.cmd` is a script: it's the old command line's to run.)
#[cfg_attr(not(windows), allow(dead_code))]
fn line(program: &Path, args: &[String]) -> String {
    let all: Vec<String> = std::iter::once(program.display().to_string()).chain(args.iter().cloned()).map(|w| quoted(&w)).collect();
    let all = all.join(" ");
    let script = program.extension().is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"));
    if script { format!("cmd.exe /d /s /c \"{all}\"") } else { all }
}

/// A word of a line, so that the program finds it as it was: Windows gives it the line, and each takes that apart by the same rules.
#[cfg_attr(not(windows), allow(dead_code))]
fn quoted(word: &str) -> String {
    if !word.is_empty() && !word.contains([' ', '\t', '"', '&', '|', '<', '>', '^', '(', ')', '%', '\'']) {
        return word.to_string();
    }
    let mut s = String::from("\"");
    let mut slashes = 0;
    for c in word.chars() {
        match c {
            '\\' => slashes += 1,
            '"' => {
                s.extend(std::iter::repeat_n('\\', slashes * 2 + 1));
                s.push('"');
                slashes = 0;
            }
            c => {
                s.extend(std::iter::repeat_n('\\', slashes));
                s.push(c);
                slashes = 0;
            }
        }
    }
    s.extend(std::iter::repeat_n('\\', slashes * 2));
    s.push('"');
    s
}

#[cfg(not(windows))]
pub fn open(program: &Path, args: &[String], dir: &Path, _small: bool) -> Result<Window, String> {
    let theirs = std::env::var("TERMINAL").ok().filter(|t| !t.trim().is_empty());
    let all: Vec<&str> = theirs.iter().map(String::as_str).chain(KNOWN.iter().map(|k| k.0)).collect();
    open_with(&all, program, args, dir)
}

/// In the first of these terminals that's here and can.
#[cfg(not(windows))]
fn open_with(terminals: &[&str], program: &Path, args: &[String], dir: &Path) -> Result<Window, String> {
    use std::process::{Command, Stdio};
    use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
    use std::time::{Duration, Instant};
    /// One that can't open anything here has said so by then, and is gone.
    const SOON: Duration = Duration::from_secs(1);
    /// And one that hands its window over has by then, on a PC that's slow to start the first. (It took more than a second, and its window was said to have closed as it opened. An
    /// outside reader, Dec 26.)
    const HANDED_OVER: Duration = Duration::from_secs(12);
    let mut why = "Pyr found no terminal on this PC to open it in.".to_string();
    for t in terminals {
        let Some(at) = on_the_path(t) else { continue };
        let begun = Command::new(&at).args(takes(&at)).args(inside(program, args, dir)).current_dir(dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
        match begun {
            Ok(mut it) => {
                let (over, began) = (Arc::new(AtomicBool::new(false)), Instant::now());
                let ended = loop {
                    match it.try_wait() {
                        Ok(Some(how)) => break Some(how),
                        _ if began.elapsed() > SOON => break None,
                        _ => std::thread::sleep(Duration::from_millis(20)),
                    }
                };
                // (There may be another that can. The first there was had been taken for one that did, and nothing ever opened.)
                if let Some(how) = ended.filter(|h| !h.success()) {
                    why = format!("{t} didn't open it ({how})");
                    continue;
                }
                if ended.is_none() {
                    // (Whoever starts one is to hear of its end, or it's kept for ever.)
                    let tell = over.clone();
                    let _ = std::thread::Builder::new().name("pyr-terminal".into()).spawn(move || {
                        let how = it.wait();
                        if began.elapsed() > HANDED_OVER || !how.is_ok_and(|h| h.success()) {
                            tell.store(true, Ordering::Relaxed);
                        }
                    });
                }
                return Ok(Window { over });
            }
            Err(e) => why = format!("{t} didn't open: {e}"),
        }
    }
    Err(why)
}

/// The terminals there are, by how each is told what to run in it. (The first two are whichever the person has chosen.)
#[cfg_attr(windows, allow(dead_code))]
const KNOWN: [(&str, &[&str]); 13] = [
    ("xdg-terminal-exec", &[]),
    ("x-terminal-emulator", &["-e"]),
    ("ghostty", &["-e"]),
    ("kitty", &[]),
    ("alacritty", &["-e"]),
    ("foot", &[]),
    ("wezterm", &["start", "--"]),
    ("ptyxis", &["--"]),
    ("gnome-terminal", &["--"]),
    ("konsole", &["-e"]),
    ("xfce4-terminal", &["-x"]),
    ("tilix", &["-e"]),
    ("xterm", &["-e"]),
];

/// What comes before what it's to run. (Nearly all take `-e`, so that's what one Pyr doesn't know is told.)
#[cfg_attr(windows, allow(dead_code))]
fn takes(terminal: &Path) -> &'static [&'static str] {
    let name = terminal.file_name().unwrap_or_default().to_string_lossy();
    KNOWN.iter().find(|k| k.0 == name).map_or(&["-e"], |k| k.1)
}

/// What's run in it. (Some terminals have one program for all their windows, which is wherever it was first opened: it goes to its folder by itself.)
#[cfg_attr(windows, allow(dead_code))]
fn inside(program: &Path, args: &[String], dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = ["sh", "-c", "cd \"$1\" && shift && exec \"$@\"", "sh"].map(String::from).into();
    v.extend([dir.display().to_string(), program.display().to_string()]);
    v.extend(args.iter().cloned());
    v
}

#[cfg(not(windows))]
fn on_the_path(name: &str) -> Option<std::path::PathBuf> {
    let named = Path::new(name);
    if named.is_absolute() {
        return named.is_file().then(|| named.to_path_buf());
    }
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(name)).find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each word comes to the program as it was: an empty one too, and a folder that ends in a slash.
    #[test]
    fn a_line_is_taken_apart_again() {
        for (word, is) in [("--tools", "--tools"), ("", "\"\""), ("Work with me in Pyr's Studio.", "\"Work with me in Pyr's Studio.\""), (r"C:\Mara Vale\", r#""C:\Mara Vale\\""#), (r#"a "b" c"#, r#""a \"b\" c""#), (r"C:\x", r"C:\x")] {
            assert_eq!(quoted(word), is);
        }
        let args = ["Work with me in Pyr's Studio.", "--tools", "", "--mcp-config", r"C:\Users\Mara Vale\pyr.json"].map(String::from);
        assert_eq!(line(Path::new(r"C:\bin\claude.exe"), &args), r#"C:\bin\claude.exe "Work with me in Pyr's Studio." --tools "" --mcp-config "C:\Users\Mara Vale\pyr.json""#);
        #[cfg(windows)]
        assert_eq!(line(Path::new(r"C:\n m\claude.cmd"), &args[..3]), r#"cmd.exe /d /s /c ""C:\n m\claude.cmd" "Work with me in Pyr's Studio." --tools """#.to_string() + "\"");
    }

    /// And Windows' own way of taking one apart agrees.
    #[cfg(windows)]
    #[test]
    fn windows_takes_it_apart_as_it_was() {
        use windows::Win32::UI::Shell::CommandLineToArgvW;
        use windows::core::PCWSTR;
        let args: Vec<String> = ["Work with me in Pyr's Studio.", "", r"C:\Mara Vale\", r#"a "b\" c"#, "--name", "x"].map(String::from).into();
        let l: Vec<u16> = line(Path::new(r"C:\Mara Vale\claude.exe"), &args).encode_utf16().chain([0]).collect();
        let mut n = 0;
        // SAFETY: the line ends in a nought; it gives so many texts, each of which does too. (They're the test's to forget.)
        let got: Vec<String> = unsafe {
            let v = CommandLineToArgvW(PCWSTR(l.as_ptr()), &mut n);
            (0..n as usize).map(|i| (*v.add(i)).to_string().unwrap()).collect()
        };
        assert_eq!(got, std::iter::once(r"C:\Mara Vale\claude.exe".to_string()).chain(args).collect::<Vec<_>>());
    }

    /// Each terminal's told in its own way, and one that isn't known in the way of most.
    #[test]
    fn a_terminals_told_what_to_run() {
        let t = |n: &str| takes(Path::new(n)).join(" ");
        assert_eq!((t("/usr/bin/kitty"), t("/usr/bin/gnome-terminal"), t("/opt/other"), t("xdg-terminal-exec")), (String::new(), "--".into(), "-e".into(), String::new()));
        let v = inside(Path::new("/home/mara/.local/bin/claude"), &["Hello there".into(), String::new()], Path::new("/home/mara/a b"));
        assert_eq!(v[4..], ["/home/mara/a b", "/home/mara/.local/bin/claude", "Hello there", ""].map(String::from));
    }

    /// One that hands its window over and goes, a while after, is no window that closed; one that fails is.
    #[cfg(target_os = "linux")]
    #[test]
    fn one_that_hands_its_window_over() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("pyr-terminal-over-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for (ends, over) in [("exit 0", false), ("exit 3", true)] {
            let at = d.join("terminal");
            std::fs::write(&at, format!("#!/bin/sh\nsleep 1.3\n{ends}\n")).unwrap();
            std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).unwrap();
            let w = open_with(&[at.to_str().unwrap()], Path::new("/bin/true"), &[], &d).unwrap();
            assert!(!w.is_over());
            std::thread::sleep(std::time::Duration::from_millis(900));
            assert_eq!(w.is_over(), over, "{ends}");
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    /// It opens, where it's to, with every word as it was.
    #[cfg(target_os = "linux")]
    #[test]
    fn it_runs_where_its_told_to() {
        let d = std::env::temp_dir().join(format!("pyr-terminal-{}", std::process::id()));
        std::fs::create_dir_all(d.join("a room")).unwrap();
        let said = d.join("said");
        let args = ["-c", "pwd > \"$0\"; for a; do echo \"[$a]\" >> \"$0\"; done; mv \"$0\" \"$0.done\"", &said.display().to_string(), "Work with me in Pyr's Studio.", "", "x"].map(String::from);
        // (A terminal that's nothing but the program itself.)
        std::process::Command::new("sh").args(&inside(Path::new("/bin/sh"), &args, &d.join("a room"))[1..]).status().unwrap();
        let got = std::fs::read_to_string(d.join("said.done")).unwrap();
        assert_eq!(got.lines().skip(1).collect::<Vec<_>>(), ["[Work with me in Pyr's Studio.]", "[]", "[x]"]);
        assert!(got.lines().next().unwrap().ends_with("a room"));
        std::fs::remove_dir_all(d).unwrap();
    }
}
