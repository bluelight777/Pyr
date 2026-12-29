//! The AIs on this PC that can come into the Studio, and one click that brings each in (Blue, Dec 26, of two rows that said "Ready"
//! and did nothing: "I want to be able to click on either claude code to connect via mcp in one click"). Everyone uses the one
//! they have; Pyr has none of its own, and nothing about anyone's account with one comes this way.
//!
//! - Claude Code is opened in a window of its own, with Pyr's connector (`pyr-mcp`) for that once and told to come: nothing's
//!   put in its settings, and it comes in by itself.
//! - The Claude app keeps a JSON file with `mcpServers` in it (`connector`), so Pyr is put in there; then it's opened with the
//!   words typed in. It's the person who sends them: no app sends what a link says.
//! - The others are set up in the same way, or by a command of their own, and it's for the person to tell them.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::json;

use crate::connector::{self, NAME, Setup};
use crate::terminal::Window;

/// What brings one in, once it's said to it.
pub const WORDS: &str = "Work with me in Pyr's Studio.";

#[derive(Clone, Debug, PartialEq)]
pub enum How {
    /// Opened in a window of its own, with Pyr's connector and the words.
    Window { program: PathBuf },
    /// Its settings: they get the connector. (Each of them, where there's more than one of it here: which of those is opened isn't known.) And the link that opens it with the words typed
    /// in, where there is one.
    File { at: Vec<PathBuf>, opens: Option<String> },
    /// Its own command for it (`codex mcp add ...`), and the settings file where that shows.
    Command { program: PathBuf, before: Vec<&'static str>, shows: PathBuf },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ai {
    pub name: &'static str,
    pub how: How,
    /// The connector's in its settings already.
    pub set_up: bool,
    /// What a click on it does, in a few words.
    pub does: &'static str,
    /// What to do once it's set up, for it to notice.
    pub then: &'static str,
}

/// What came of a click on one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Brought {
    /// Its window's open, and it's on its way in. (`first`: it's never come in like this, and asks first whether they trust the folder it's in.)
    Opened { first: bool },
    /// Its app's open, with the words typed in. (`new`: Pyr was put in its settings just now.)
    Typed { new: bool },
    /// It's set up, and the words are theirs to say.
    SetUp,
}

fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

/// A program on the path.
fn program(name: &str) -> Option<PathBuf> {
    let ends: &[&str] = if cfg!(windows) { &[".exe", ".cmd"] } else { &[""] };
    let own = home().map(|h| h.join(".local").join("bin"));
    std::env::split_paths(&std::env::var_os("PATH")?).chain(own).flat_map(|d| ends.iter().map(move |e| d.join(format!("{name}{e}")))).find(|p| p.is_file())
}

/// Whether a file that isn't JSON (or is, and big) names the connector.
fn names(at: &Path, exe: &Path) -> bool {
    let Ok(t) = std::fs::read_to_string(at) else { return false };
    let exe = exe.display().to_string();
    t.contains(&exe) || t.contains(&exe.replace('\\', "\\\\"))
}

/// The Claude app's link to a new chat with `words` typed in it.
fn claudes_link(words: &str) -> String {
    let q: String = words.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    format!("claude://claude.ai/new?q={q}")
}

/// Those that are here. (It looks at the disk: not from the window's own thread.)
pub fn here(exe: &Path, args: &[String]) -> Vec<Ai> {
    let mut v = Vec::new();
    let mut file = |name, at: Vec<PathBuf>, opens: Option<String>, does, then| {
        let set_up = at.iter().all(|at| connector::status(at, exe, args) == Setup::Here);
        v.push(Ai { name, how: How::File { at, opens }, set_up, does, then });
    };
    let claudes: Vec<PathBuf> = connector::claude_configs().into_iter().filter(|c| c.parent().is_some_and(Path::is_dir)).collect();
    if !claudes.is_empty() {
        file("Claude", claudes, Some(claudes_link(WORDS)), "Opens the app with the words typed in: press Enter there.", "Close the Claude app and open it again, once.");
    }
    if let Some(h) = home() {
        if let Some(program) = program("claude") {
            v.push(Ai { name: "Claude Code", how: How::Window { program }, set_up: false, does: "Opens in a window of its own, and comes in by itself.", then: "" });
        }
        let mut file = |name, at: PathBuf| {
            let set_up = connector::status(&at, exe, args) == Setup::Here;
            v.push(Ai { name, how: How::File { at: vec![at], opens: None }, set_up, does: "Sets it up. Then you tell it to come.", then: "Open it again, once, if it was open." });
        };
        for (name, dir, its) in [("Cursor", h.join(".cursor"), "mcp.json"), ("Gemini CLI", h.join(".gemini"), "settings.json"), ("Windsurf", h.join(".codeium").join("windsurf"), "mcp_config.json"), ("LM Studio", h.join(".lmstudio"), "mcp.json")] {
            if dir.is_dir() {
                file(name, dir.join(its));
            }
        }
        if let Some(program) = program("codex") {
            let shows = h.join(".codex").join("config.toml");
            let set_up = names(&shows, exe);
            v.push(Ai { name: "Codex", how: How::Command { program, before: vec!["mcp", "add"], shows }, set_up, does: "Sets it up. Then you tell it to come.", then: "It's there the next time you start it." });
        }
    }
    v
}

/// Where an AI that's opened from here is at home: a folder with nothing in it but what it's started with. (Never the project's own: one somebody else began may have
/// instructions for an AI in it, or programs that start with it.)
fn room(config: &Path) -> PathBuf {
    pyr_engine::studio::dir(config).join("_ai")
}

/// The mark that one's come in by a click before.
fn mark(config: &Path, name: &str) -> PathBuf {
    room(config).join(format!("{}.came", name.to_lowercase().replace(' ', "-")))
}

/// It's come in: the next time its window opens small, for there's nothing it'll ask.
pub fn came(config: &Path, name: &str) {
    if let Err(e) = std::fs::write(mark(config, name), "") {
        tracing::debug!("that {name} has come in isn't noted: {e}");
    }
}

/// How long one of its own commands may take.
const TAKES: Duration = Duration::from_secs(30);

/// One of its commands and whatever that starts, to be ended together: npm's `claude.cmd` is the old command line's, which starts the program it is. (The command line alone was ended, and
/// the program went on. An outside reader, Dec 26.)
#[cfg(windows)]
struct Together(windows::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Together {
    fn with(it: &std::process::Child) -> Option<Together> {
        use std::os::windows::io::AsRawHandle;

        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::JobObjects::{AssignProcessToJobObject, CreateJobObjectW};
        // SAFETY: the job's ours till this is dropped, and the child's its own as long as it's held.
        unsafe {
            let job = Together(CreateJobObjectW(None, windows::core::PCWSTR::null()).ok()?);
            AssignProcessToJobObject(job.0, HANDLE(it.as_raw_handle())).ok()?;
            Some(job)
        }
    }

    fn ends(&self) {
        // SAFETY: it's ours.
        let _ = unsafe { windows::Win32::System::JobObjects::TerminateJobObject(self.0, 1) };
    }
}

#[cfg(windows)]
impl Drop for Together {
    fn drop(&mut self) {
        // SAFETY: it's ours, and let go of once. (What's in it goes on.)
        let _ = unsafe { windows::Win32::Foundation::CloseHandle(self.0) };
    }
}

/// Runs one of its own commands, with no window for it. (One that never ends is ended: the row it was clicked in went round and round for good.)
fn quietly(program: &Path, args: &[String], most: Duration) -> std::io::Result<std::process::Output> {
    // (Read as it comes, or one with much to say waits for that. Something it's left running may have hold of the other end yet: that isn't waited for long.)
    fn reads(from: Option<impl Read + Send + 'static>) -> mpsc::Receiver<Vec<u8>> {
        let (tell, all) = mpsc::channel();
        std::thread::spawn(move || {
            let mut b = Vec::new();
            let _ = from.map(|mut f| f.read_to_end(&mut b));
            let _ = tell.send(b);
        });
        all
    }
    let mut c = std::process::Command::new(program);
    c.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    let (mut it, began) = (c.spawn()?, Instant::now());
    #[cfg(windows)]
    let together = Together::with(&it);
    let (out, err) = (reads(it.stdout.take()), reads(it.stderr.take()));
    let status = loop {
        if let Some(s) = it.try_wait()? {
            break s;
        }
        if began.elapsed() > most {
            #[cfg(windows)]
            together.iter().for_each(Together::ends);
            // SAFETY: the group's the one it was started as the first of, and it's not been let go of.
            #[cfg(unix)]
            unsafe {
                libc::kill(-(it.id() as i32), libc::SIGKILL);
            }
            let _ = it.kill();
            let _ = it.wait();
            return Err(std::io::Error::other(format!("it hadn't answered after {} seconds", most.as_secs())));
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let said = |from: mpsc::Receiver<Vec<u8>>| from.recv_timeout(Duration::from_secs(2)).unwrap_or_default();
    Ok(std::process::Output { status, stdout: said(out), stderr: said(err) })
}

/// Whether it takes that, by what it says of itself.
fn knows(says: &str, flag: &str) -> bool {
    says.split_whitespace().any(|w| w.trim_end_matches(',') == flag)
}

/// What Claude Code has to take to be opened from here: that it's to use Pyr's connector and no other, and none of its own tools.
const KEPT_TO_IT: [&str; 2] = ["--strict-mcp-config", "--tools"];

/// What Claude Code's started with: the words first (its lists would take them for one of their own), then Pyr's connector, which it needn't ask about, and no other;
/// and none of its own tools. With those it'd come to a question sooner or later, in a window nobody's looking at, and the project that's open is all it's to touch.
/// (`says`: what it says of itself. An older one stops at what it's never heard of.)
fn told(says: &str, settings: &Path) -> Vec<String> {
    let mut v: Vec<String> = vec![WORDS.into(), "--mcp-config".into(), settings.display().to_string(), "--allowedTools".into(), format!("mcp__{NAME}")];
    // (`--no-chrome`: whoever has its extension in their browser was asked about that first, and it never came.)
    for (flag, what) in [("--strict-mcp-config", None), ("--tools", Some("")), ("--no-chrome", None), ("--name", Some("Pyr's Studio"))] {
        if knows(says, flag) {
            v.push(flag.into());
            v.extend(what.map(String::from));
        }
    }
    v
}

/// What it starts for us: the connector with the Studio's tools alone, all of them there from the beginning.
fn settings(exe: &Path, args: &[String]) -> serde_json::Value {
    let args: Vec<&str> = args.iter().map(String::as_str).chain(["--studio"]).collect();
    json!({ "mcpServers": { NAME: { "type": "stdio", "command": exe.display().to_string(), "args": args, "alwaysLoad": true } } })
}

/// Opens a link that isn't the browser's.
#[cfg(windows)]
fn follow(link: &str) -> Result<(), String> {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{HSTRING, w};
    // SAFETY: the texts outlive the call.
    let r = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(link), None, None, SW_SHOWNORMAL) };
    // (By its own rule: above 32, it went.)
    if r.0 as usize > 32 { Ok(()) } else { Err(String::new()) }
}

#[cfg(not(windows))]
fn follow(link: &str) -> Result<(), String> {
    let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    let ok = std::process::Command::new(opener).arg(link).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    if ok { Ok(()) } else { Err(String::new()) }
}

/// One click on it: whatever it takes for it to come in. (It starts programs, and waits for some: not from the window's own thread, nor the one that writes.)
/// (And the window it's in, if Pyr opened one.)
pub fn bring(ai: &Ai, exe: &Path, args: &[String], config: &Path) -> Result<(Brought, Option<Window>), String> {
    match &ai.how {
        How::Window { program } => {
            let dir = room(config);
            let at = dir.join("pyr.json");
            std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&at, settings(exe, args).to_string())).map_err(|e| format!("{} couldn't be got ready: {e}", ai.name))?;
            let says = quietly(program, &["--help".into()], TAKES).map_err(|e| format!("{} didn't start: {e}", ai.name))?;
            let says = String::from_utf8_lossy(&says.stdout);
            // (It's said beside it that it can touch what's open here and nothing else. One that couldn't be told so was opened all the same, with every tool of its own. An outside
            // reader, Dec 26.)
            if !says.contains("--") {
                return Err(format!("{} is there, but it isn't running as it should. Open it once by itself to see what it says, then click on it here again.", ai.name));
            }
            if !KEPT_TO_IT.iter().all(|f| knows(&says, f)) {
                return Err(format!("This {} is an older one, which can't be kept to what's open here. Update it (“claude update”, in a terminal), then click on it here again.", ai.name));
            }
            let first = !mark(config, ai.name).is_file();
            let w = crate::terminal::open(program, &told(&says, &at), &dir, !first).map_err(|e| format!("{} didn't open: {e}", ai.name))?;
            Ok((Brought::Opened { first }, Some(w)))
        }
        How::File { at, opens } => {
            let is_there = |at: &PathBuf| connector::status(at, exe, args) == Setup::Here;
            let lack: Vec<&PathBuf> = at.iter().filter(|at| !is_there(at)).collect();
            let wrong: Vec<String> = lack.iter().filter_map(|at| connector::add(at, exe, args).err()).collect();
            // (One of two that can't be written may be one that's long out of use.)
            if let Some(e) = wrong.into_iter().next().filter(|_| !at.iter().any(is_there)) {
                return Err(e);
            }
            let Some(link) = opens else { return Ok((Brought::SetUp, None)) };
            follow(link).map_err(|_| format!("{} is set up, but it didn't open. Open it yourself, and say to it: {WORDS}", ai.name))?;
            Ok((Brought::Typed { new: !lack.is_empty() }, None))
        }
        How::Command { program, before, shows } => {
            let all: Vec<String> = before.iter().map(|b| b.to_string()).chain([NAME.into(), "--".into(), exe.display().to_string()]).chain(args.iter().cloned()).collect();
            let out = quietly(program, &all, TAKES).map_err(|e| format!("{} didn't start: {e}", ai.name))?;
            if out.status.success() || names(shows, exe) {
                return Ok((Brought::SetUp, None));
            }
            let said = String::from_utf8_lossy(&out.stderr).trim().chars().take(300).collect::<String>();
            Err(format!("{} didn't take it{}{said}", ai.name, if said.is_empty() { "." } else { ": " }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Claude Code's told the words, and given the Studio's tools and nothing else; an older one isn't told what it's never heard of.
    #[test]
    fn what_claude_codes_told() {
        let now = "  --allowedTools, --allowed-tools <tools...>\n  --mcp-config <configs...>\n  -n, --name <name>\n  --no-chrome   Turn off\n  --strict-mcp-config   Only use\n  --tools <tools...>  Built-in";
        let at = Path::new("/home/mara/pyr/studio/_ai/pyr.json");
        assert_eq!(told(now, at), [WORDS, "--mcp-config", "/home/mara/pyr/studio/_ai/pyr.json", "--allowedTools", "mcp__pyr", "--strict-mcp-config", "--tools", "", "--no-chrome", "--name", "Pyr's Studio"]);
        assert_eq!(told("  --allowedTools, --allowed-tools <tools...>\n  --mcp-config <configs...>", at)[1..], ["--mcp-config", "/home/mara/pyr/studio/_ai/pyr.json", "--allowedTools", "mcp__pyr"]);
        let s = settings(Path::new("/opt/pyr/pyr-mcp"), &["--config-dir".into(), "/tmp/x".into()]);
        assert_eq!(s["mcpServers"]["pyr"], json!({ "type": "stdio", "command": "/opt/pyr/pyr-mcp", "args": ["--config-dir", "/tmp/x", "--studio"], "alwaysLoad": true }));
        assert_eq!(claudes_link(WORDS), "claude://claude.ai/new?q=Work%20with%20me%20in%20Pyr%27s%20Studio.");
    }

    /// An app that's only set up has the connector in its settings after a click, and all else that was in them; a second click finds it there.
    #[test]
    fn one_thats_only_set_up() {
        let d = std::env::temp_dir().join(format!("pyr-ais-{}-{}", std::process::id(), pyr_proto::now_ms()));
        std::fs::create_dir_all(&d).unwrap();
        let (at, exe) = (d.join("mcp.json"), d.join("pyr-mcp"));
        std::fs::write(&at, r#"{ "mcpServers": { "other": { "command": "x" } } }"#).unwrap();
        let brings = |at: Vec<PathBuf>| bring(&Ai { name: "Cursor", how: How::File { at, opens: None }, set_up: false, does: "", then: "" }, &exe, &[], &d).map(|b| b.0);
        let has = |at: &Path, name: &str| serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(at).unwrap()).unwrap()["mcpServers"][name]["command"].as_str().map(str::to_string);
        for _ in 0..2 {
            assert_eq!(brings(vec![at.clone()]), Ok(Brought::SetUp));
            assert_eq!((has(&at, "other").as_deref(), has(&at, "pyr").as_deref()), (Some("x"), exe.to_str()));
        }
        // Two of it on this PC (the Claude app from its own site, and the Store's): both get it, whichever's opened. And one that can't be read is in nobody's way.
        let (second, broken) = (d.join("second.json"), d.join("broken.json"));
        std::fs::write(&broken, "{ this is").unwrap();
        assert_eq!(brings(vec![at.clone(), second.clone(), broken.clone()]), Ok(Brought::SetUp));
        assert_eq!(has(&second, "pyr").as_deref(), exe.to_str());
        assert!(brings(vec![broken.clone()]).is_err() && std::fs::read_to_string(broken).unwrap() == "{ this is");
        std::fs::remove_dir_all(d).unwrap();
    }

    /// A command that never answers is ended with all it started.
    #[test]
    fn one_that_never_answers_is_ended_whole() {
        let d = std::env::temp_dir().join(format!("pyr-ais-whole-{}-{}", std::process::id(), pyr_proto::now_ms()));
        std::fs::create_dir_all(&d).unwrap();
        let left = d.join("left");
        #[cfg(windows)]
        let at = {
            let at = d.join("its.cmd");
            std::fs::write(&at, format!("@echo off\r\ncmd /d /c \"ping -n 3 127.0.0.1 >nul & echo x>\"{}\"\"\r\n", left.display())).unwrap();
            at
        };
        #[cfg(unix)]
        let at = {
            use std::os::unix::fs::PermissionsExt;
            let at = d.join("its");
            std::fs::write(&at, format!("#!/bin/sh\nsh -c 'sleep 1.5; echo x > \"{}\"'\necho done\n", left.display())).unwrap();
            std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).unwrap();
            at
        };
        assert!(quietly(&at, &[], Duration::from_secs(20)).is_ok() && left.is_file(), "left to itself, it's done");
        std::fs::remove_file(&left).unwrap();
        assert!(quietly(&at, &[], Duration::from_millis(400)).is_err_and(|e| e.to_string().contains("hadn't answered")));
        std::thread::sleep(Duration::from_millis(2_600));
        assert!(!left.exists(), "what it had started went on");
        std::fs::remove_dir_all(d).unwrap();
    }

    /// A click on Claude Code, all the way: its window's opened in a folder of its own, with the words, and the connector it's given is this Pyr's. It asks whether it's to
    /// be trusted there the first time alone. (A stand-in for the terminal, and one for Claude Code.)
    #[cfg(target_os = "linux")]
    #[test]
    fn claude_code_in_one_click() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("pyr-ais-window-{}-{}", std::process::id(), pyr_proto::now_ms()));
        std::fs::create_dir_all(&d).unwrap();
        let script = |name: &str, text: &str| {
            let at = d.join(name);
            std::fs::write(&at, text).unwrap();
            std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).unwrap();
            at
        };
        let said = d.join("said");
        let claude = script("claude", &format!("#!/bin/sh\n[ \"$1\" = --help ] && {{ echo '  --tools <tools...> --strict-mcp-config'; exit; }}\npwd > {0}.new\nfor a; do echo \"[$a]\" >> {0}.new; done\nmv {0}.new {0}\n", said.display()));
        let ai = Ai { name: "Claude Code", how: How::Window { program: claude }, set_up: false, does: "", then: "" };
        // (`TERMINAL` is this whole program's: no other test of its looks at it.)
        unsafe { std::env::set_var("TERMINAL", script("terminal", "#!/bin/sh\nshift\nexec \"$@\"\n")) };
        for first in [true, false] {
            assert_eq!(bring(&ai, Path::new("/opt/pyr/pyr-mcp"), &[], &d).map(|b| (b.0, b.1.is_some())), Ok((Brought::Opened { first }, true)));
            let t = std::time::Instant::now();
            while !said.is_file() {
                assert!(t.elapsed().as_secs() < 10, "it never opened");
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            let got = std::fs::read_to_string(&said).unwrap();
            let its = room(&d).join("pyr.json").display().to_string();
            assert_eq!(got.lines().collect::<Vec<_>>(), [room(&d).to_str().unwrap(), &format!("[{WORDS}]"), "[--mcp-config]", &format!("[{its}]"), "[--allowedTools]", "[mcp__pyr]", "[--strict-mcp-config]", "[--tools]", "[]"]);
            assert!(std::fs::read_to_string(its).unwrap().contains("\"command\":\"/opt/pyr/pyr-mcp\""));
            std::fs::remove_file(&said).unwrap();
            came(&d, "Claude Code");
        }
        // One that can't be kept to what's open here isn't opened at all, nor is one that says nothing, or never answers.
        for (help, says) in [("echo '  --tools <tools...>'", "Update it"), ("echo '  --strict-mcp-config'", "Update it"), ("", "Open it once by itself"), ("exec sleep 60", "hadn't answered")] {
            let old = script("old", &format!("#!/bin/sh\n[ \"$1\" = --help ] && {{ {help}\n exit; }}\ntouch {}\n", said.display()));
            let ai = Ai { name: "Claude Code", how: How::Window { program: old.clone() }, set_up: false, does: "", then: "" };
            let r = if help.contains("sleep") { quietly(&old, &["--help".into()], Duration::from_millis(300)).map(|_| ()).map_err(|e| e.to_string()) } else { bring(&ai, Path::new("/opt/pyr/pyr-mcp"), &[], &d).map(|_| ()) };
            assert!(r.as_ref().is_err_and(|e| e.contains(says)), "{help}: {r:?}");
            std::thread::sleep(Duration::from_millis(100));
            assert!(!said.exists(), "{help}");
        }
        std::fs::remove_dir_all(d).unwrap();
    }
}
