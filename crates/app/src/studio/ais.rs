//! The AIs on this PC that can come into the Studio, and one click to let each in: Pyr's connector (`pyr-mcp`) put in its own
//! settings, where it looks for things like that (MCP servers). Everyone uses the one they have; Pyr has none of its own, and
//! nothing about anyone's account with one comes this way.
//!
//! Most keep a JSON file with `mcpServers` in it, and are set up as the Claude app is (`connector`). Two have a command of
//! their own for it, which is run.

use std::path::{Path, PathBuf};

use crate::connector::{self, NAME, Setup};

#[derive(Clone, Debug, PartialEq)]
pub enum How {
    /// Its settings: each of these that's there gets the connector.
    File(PathBuf),
    /// Its own command for it (`claude mcp add ...`), and the settings file where that shows.
    Command { program: PathBuf, before: Vec<&'static str>, shows: PathBuf },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ai {
    pub name: &'static str,
    pub how: How,
    /// The connector's in its settings already.
    pub set_up: bool,
    /// What to do once it's connected, for it to notice.
    pub then: &'static str,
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

/// Those that are here. (It looks at the disk: not from the window's own thread.)
pub fn here(exe: &Path, args: &[String]) -> Vec<Ai> {
    let mut v = Vec::new();
    let mut file = |name, at: PathBuf, then| {
        let set_up = connector::status(&at, exe, args) == Setup::Here;
        v.push(Ai { name, how: How::File(at), set_up, then });
    };
    if let Some(at) = connector::claude_configs().into_iter().find(|c| c.parent().is_some_and(Path::is_dir)) {
        file("Claude", at, "Close the Claude app and open it again, once.");
    }
    if let Some(h) = home() {
        for (name, dir, its) in [("Cursor", h.join(".cursor"), "mcp.json"), ("Gemini CLI", h.join(".gemini"), "settings.json"), ("Windsurf", h.join(".codeium").join("windsurf"), "mcp_config.json"), ("LM Studio", h.join(".lmstudio"), "mcp.json")] {
            if dir.is_dir() {
                file(name, dir.join(its), "Open it again, once, if it was open.");
            }
        }
        for (name, p, shows, before) in [
            ("Claude Code", "claude", h.join(".claude.json"), vec!["mcp", "add", "--scope", "user"]),
            ("Codex", "codex", h.join(".codex").join("config.toml"), vec!["mcp", "add"]),
        ] {
            if let Some(program) = program(p) {
                let set_up = names(&shows, exe);
                v.push(Ai { name, how: How::Command { program, before, shows }, set_up, then: "It's there the next time you start it." });
            }
        }
    }
    v
}

/// Puts the connector in its settings.
pub fn connect(ai: &Ai, exe: &Path, args: &[String]) -> Result<(), String> {
    match &ai.how {
        How::File(at) => connector::add(at, exe, args),
        How::Command { program, before, shows } => {
            let mut c = std::process::Command::new(program);
            c.args(before).arg(NAME).arg("--").arg(exe).args(args).stdin(std::process::Stdio::null());
            #[cfg(windows)]
            std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
            let out = c.output().map_err(|e| format!("{} didn't start: {e}", ai.name))?;
            if out.status.success() || names(shows, exe) {
                return Ok(());
            }
            let said = String::from_utf8_lossy(&out.stderr).trim().chars().take(300).collect::<String>();
            Err(format!("{} didn't take it{}{said}", ai.name, if said.is_empty() { "." } else { ": " }))
        }
    }
}
