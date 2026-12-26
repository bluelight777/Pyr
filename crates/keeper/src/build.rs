//! Building an add-on from its source, in a sandbox: no network, nothing of the machine's but
//! the toolchain (read-only), a time limit and a memory limit. Only the plugin kit's crates
//! can be used (vendored: the kit, serde and serde_json), and no build scripts.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use anyhow::{Context, Result, bail};

/// Crates an add-on may use (what's vendored for the sandbox).
pub const ALLOWED_DEPS: &[&str] = &["pyr-plugin", "serde", "serde_json"];
/// The most a built add-on may be.
pub const MAX_WASM: usize = 3_000_000;

pub trait Builder {
    /// The add-on's WebAssembly, built from `files` (its Rust project).
    fn build_addon(&self, files: &[(String, Vec<u8>)]) -> Result<Vec<u8>>;
}

/// It couldn't be built for something about this machine, and not about the thing: no room on its disk, say, or a sandbox that doesn't start.
#[derive(Debug)]
pub struct Machines(pub String);

impl std::fmt::Display for Machines {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the Keeper's own machine: {}", self.0)
    }
}

impl std::error::Error for Machines {}

/// It wasn't built in all the time there was, or in all the room. That may be the machine, with much to do, and it may be the thing: after a few times it's for a person to see.
#[derive(Debug)]
pub struct TooMuch(pub String);

impl std::fmt::Display for TooMuch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "it couldn't be built: {}", self.0)
    }
}

impl std::error::Error for TooMuch {}

/// What the sandbox's own `sh` ends with where the thing has filled all the room it was given to be built in; and where there's nothing in it to build with.
const FULL: i32 = 97;
const NO_TOOLS: i32 = 98;

/// What's done in the sandbox: it's looked whether there's what builds it (whatever's wrong with that isn't the thing's doing, and is said where only its own is); it's built, and the module copied out of `$T` (which goes with the sandbox) into `$S`. With none there it's looked whether there's room at all: what
/// builds it says that there isn't among everything else it says, and that may be anything.
const SCRIPT: &str = "cargo --version > /dev/null 2>&1 && [ -d \"$(rustc --print target-libdir --target wasm32-unknown-unknown 2> /dev/null)\" ] || exit 98
cargo build --release --offline --target wasm32-unknown-unknown --lib 2>&1 | tail -n 40
cp $T/target/wasm32-unknown-unknown/release/*.wasm $S/out.wasm && exit 0
head -c 8000000 /dev/zero > $S/room; rm -f $S/room
head -c 8000000 /dev/zero > $T/room 2> /dev/null || exit 97
exit 1";

/// Whether what the sandbox said (and not the compiler in it) is about the machine.
fn machines(said: &str) -> bool {
    let low = said.to_lowercase();
    ["no space left on device", "read-only file system", "disk quota exceeded"].iter().any(|w| low.contains(w)) || low.lines().any(|l| ["bwrap:", "prlimit:", "timeout:"].iter().any(|w| l.starts_with(w)))
}

/// What an add-on's Cargo.toml says, checked: its package name, and what it asks for.
#[derive(Debug, PartialEq)]
pub struct Manifest {
    pub package: String,
    pub permissions: Vec<String>,
    pub version: String,
}

/// Reads an add-on's Cargo.toml, refusing what the sandbox won't build: other crates, build
/// scripts, patches, other sources, or a workspace of its own.
pub fn manifest(files: &[(String, Vec<u8>)]) -> Result<Manifest, String> {
    let text = files.iter().find(|(p, _)| p == "Cargo.toml").and_then(|(_, b)| std::str::from_utf8(b).ok()).ok_or("no readable Cargo.toml")?;
    let doc: toml::Table = text.parse().map_err(|e| format!("its Cargo.toml doesn't read: {e}"))?;
    for t in ["build-dependencies", "patch", "replace", "workspace", "target"] {
        if doc.contains_key(t) {
            return Err(format!("its Cargo.toml has [{t}], which the Library's automatic builds don't allow"));
        }
    }
    if files.iter().any(|(p, _)| p == "build.rs" || p.ends_with(".c") || p.ends_with(".cpp") || p.ends_with(".h") || p.ends_with(".s") || p.ends_with(".S")) {
        return Err("it has a build script or non-Rust code".into());
    }
    let pkg = doc.get("package").and_then(|p| p.as_table()).ok_or("its Cargo.toml has no [package]")?;
    if pkg.contains_key("build") || pkg.contains_key("links") {
        return Err("its Cargo.toml sets a build script".into());
    }
    let package = pkg.get("name").and_then(|n| n.as_str()).ok_or("its package has no name")?.to_string();
    if !package.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') || package.is_empty() || package.len() > 64 {
        return Err("its package name isn't plain".into());
    }
    let version = pkg.get("version").and_then(|n| n.as_str()).unwrap_or("").to_string();
    for section in ["dependencies", "dev-dependencies"] {
        if let Some(deps) = doc.get(section).and_then(|d| d.as_table()) {
            for (name, spec) in deps {
                if section == "dependencies" && !ALLOWED_DEPS.contains(&name.as_str()) {
                    return Err(format!("it uses the crate {name:?}: automatic builds allow only {}", ALLOWED_DEPS.join(", ")));
                }
                // Only by version or the kit's path: no git, no other registry.
                if let Some(t) = spec.as_table()
                    && (t.contains_key("git") || t.contains_key("registry") || (t.contains_key("path") && name != "pyr-plugin"))
                {
                    return Err(format!("{name} comes from somewhere other than crates.io"));
                }
            }
        }
    }
    let permissions = pkg
        .get("metadata")
        .and_then(|m| m.get("pyr"))
        .and_then(|p| p.get("permissions"))
        .and_then(|p| p.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    Ok(Manifest { package, permissions, version })
}

/// The Cargo.toml as the sandbox builds it: the kit from its folder, a workspace of its own,
/// and the Library's release settings.
pub fn sandbox_manifest(files: &[(String, Vec<u8>)]) -> Result<String> {
    let text = files.iter().find(|(p, _)| p == "Cargo.toml").and_then(|(_, b)| std::str::from_utf8(b).ok()).context("Cargo.toml")?;
    let mut doc: toml::Table = text.parse()?;
    if let Some(deps) = doc.get_mut("dependencies").and_then(|d| d.as_table_mut())
        && deps.contains_key("pyr-plugin")
    {
        let mut t = toml::Table::new();
        t.insert("path".into(), toml::Value::String("/kit".into()));
        deps.insert("pyr-plugin".into(), toml::Value::Table(t));
    }
    doc.remove("dev-dependencies");
    doc.remove("profile");
    doc.insert("workspace".into(), toml::Value::Table(toml::Table::new()));
    let mut out = toml::to_string(&doc)?;
    out.push_str("\n[profile.release]\nopt-level = \"s\"\nlto = true\ncodegen-units = 1\npanic = \"abort\"\nstrip = true\n");
    Ok(out)
}

/// Whether a WebAssembly module imports nothing (Pyr runs add-ons with no imports at all).
pub fn imports_nothing(wasm: &[u8]) -> Result<(), String> {
    if wasm.len() < 8 || &wasm[..4] != b"\0asm" {
        return Err("not WebAssembly".into());
    }
    let mut i = 8;
    let leb = |b: &[u8], i: &mut usize| -> Option<u64> {
        let (mut v, mut s) = (0u64, 0);
        loop {
            let x = *b.get(*i)?;
            *i += 1;
            v |= ((x & 0x7f) as u64) << s;
            if x & 0x80 == 0 {
                return Some(v);
            }
            s += 7;
            if s > 63 {
                return None;
            }
        }
    };
    while i < wasm.len() {
        let id = wasm[i];
        i += 1;
        let len = leb(wasm, &mut i).ok_or("bad section")? as usize;
        if id == 2 {
            let mut j = i;
            let count = leb(wasm, &mut j).ok_or("bad imports")?;
            if count > 0 {
                return Err(format!("it imports {count} things (add-ons may import nothing)"));
            }
        }
        i = i.checked_add(len).ok_or("bad section")?;
        if i > wasm.len() {
            return Err("cut short".into());
        }
    }
    Ok(())
}

/// Files sent in that the sandbox's build never sees: the lock file (the vendored crates
/// decide), and settings for cargo or rustup in the plugin's own folder (`.cargo/config.toml`
/// could change how it's linked, `rust-toolchain.toml` which compiler builds it).
pub fn left_out_of_build(path: &str) -> bool {
    path == "Cargo.lock" || path.starts_with(".cargo/") || path == ".cargo" || path == "rust-toolchain" || path == "rust-toolchain.toml"
}

/// The real thing: bubblewrap round cargo.
pub struct Sandbox {
    /// Where rustup put the toolchain (RUSTUP_HOME, CARGO_HOME): read-only inside.
    pub rustup_home: PathBuf,
    pub cargo_home: PathBuf,
    /// The plugin kit's folder, and the vendored crates (read-only inside).
    pub kit: PathBuf,
    pub vendor: PathBuf,
    /// Somewhere to build (a fresh folder in it each time).
    pub work: PathBuf,
    pub bwrap: PathBuf,
    pub timeout: Duration,
    pub memory_mb: u64,
}

impl Builder for Sandbox {
    fn build_addon(&self, files: &[(String, Vec<u8>)]) -> Result<Vec<u8>> {
        let m = manifest(files).map_err(anyhow::Error::msg)?;
        let dir = self.work.join(format!("b{}", std::process::id() as u64 * 1_000_003 + std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_millis() as u64));
        let src = dir.join("src-tree");
        // (Not writable, or full: that's nothing the thing has done.)
        // (What two of its own names do to each other, a file `a` beside an `a/b`, is its doing.)
        let ours = |e: std::io::Error| -> anyhow::Error {
            use std::io::ErrorKind::{AlreadyExists, IsADirectory, NotADirectory};
            if matches!(e.kind(), AlreadyExists | IsADirectory | NotADirectory) { anyhow::anyhow!("two of its files can't both be there: {e}") } else { Machines(format!("its folder to build in can't be written to: {e}")).into() }
        };
        // (The folder it's all built in is ours, whatever's in the way of it. With `work` a file, all that was sent in was turned down as having two files in each other's way.)
        std::fs::create_dir_all(&src).map_err(|e| Machines(format!("its folder to build in can't be made: {e}")))?;
        let result = (|| -> Result<Vec<u8>> {
            for (path, bytes) in files {
                let Some(rel) = safe_rel(path) else { bail!("{path}: not a plain path") };
                if left_out_of_build(path) {
                    continue;
                }
                let to = src.join(rel);
                std::fs::create_dir_all(to.parent().context("parent")?).map_err(ours)?;
                std::fs::write(&to, bytes).map_err(ours)?;
            }
            std::fs::write(src.join("Cargo.toml"), sandbox_manifest(files)?).map_err(ours)?;
            std::fs::create_dir_all(dir.join("cargo")).map_err(ours)?;
            std::fs::write(
                dir.join("cargo/config.toml"),
                "[source.crates-io]\nreplace-with = \"vendored\"\n[source.vendored]\ndirectory = \"/vendor\"\n[net]\noffline = true\n",
            )?;
            let mut cmd = Command::new("timeout");
            cmd.arg("--kill-after=10").arg(format!("{}", self.timeout.as_secs()));
            cmd.arg("prlimit").arg(format!("--as={}", self.memory_mb * 1024 * 1024)).arg("--nproc=256").arg("--");
            cmd.arg(&self.bwrap);
            cmd.args(["--unshare-all", "--die-with-parent", "--new-session", "--clearenv"]);
            for ro in ["/usr", "/etc/alternatives", "/etc/ssl"] {
                cmd.args(["--ro-bind-try", ro, ro]);
            }
            for l in ["/lib", "/lib64", "/bin"] {
                cmd.args(["--ro-bind-try", l, l]);
            }
            cmd.arg("--ro-bind").arg(&self.rustup_home).arg("/rustup");
            cmd.arg("--ro-bind").arg(&self.cargo_home).arg("/cargo-bin");
            cmd.arg("--ro-bind").arg(&self.kit).arg("/kit");
            cmd.arg("--ro-bind").arg(&self.vendor).arg("/vendor");
            cmd.arg("--bind").arg(&src).arg("/src");
            cmd.arg("--bind").arg(dir.join("cargo")).arg("/cargo");
            cmd.args(["--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp", "--chdir", "/src"]);
            cmd.args(["--setenv", "PATH", "/cargo-bin/bin:/usr/bin:/bin", "--setenv", "HOME", "/tmp", "--setenv", "RUSTUP_HOME", "/rustup", "--setenv", "CARGO_HOME", "/cargo"]);
            cmd.args(["--setenv", "RUSTUP_TOOLCHAIN", "stable", "--setenv", "CARGO_TARGET_DIR", "/tmp/target", "--setenv", "T", "/tmp", "--setenv", "S", "/src"]);
            cmd.args(["sh", "-c", SCRIPT]);
            let out = cmd.output().map_err(|e| Machines(format!("the sandbox didn't start: {e}")))?;
            let wasm_path = src.join("out.wasm");
            // (The sandbox's own complaints, and those of what copies the module out of it, are on stderr. What the compiler says is in the other, and that may be anything: a
            // `compile_error!("no space left")` was built again every minute.)
            let said = String::from_utf8_lossy(&out.stderr);
            if machines(&said) {
                return Err(Machines(said.lines().take(4).collect::<Vec<_>>().join("\n")).into());
            }
            // (`timeout`'s own two: it was told to stop, or had to be made to. And what builds it says how it was stopped for the memory it wanted: said for the asking, that's a person's
            // look for nothing.)
            let builds = String::from_utf8_lossy(&out.stdout);
            match out.status.code() {
                Some(124 | 137) => return Err(TooMuch(format!("it took longer than {} seconds", self.timeout.as_secs())).into()),
                Some(NO_TOOLS) => return Err(Machines("there's no Rust to build with, or it's without WebAssembly (setup-keeper.sh puts it there)".into()).into()),
                Some(FULL) => return Err(TooMuch("it filled all the room there is for that".into()).into()),
                Some(0) => {}
                _ if ["signal: 9, SIGKILL", "memory allocation of "].iter().any(|w| builds.contains(w)) => return Err(TooMuch("it took more memory than there is for that".into()).into()),
                _ => {}
            }
            // (Half of one may be there all the same.)
            if !out.status.success() || !wasm_path.exists() {
                let log = format!("{}{said}", String::from_utf8_lossy(&out.stdout));
                let tail: String = log.lines().rev().take(12).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
                bail!("it didn't build ({}):\n{tail}", out.status);
            }
            let wasm = std::fs::read(&wasm_path)?;
            if wasm.len() > MAX_WASM {
                bail!("it built to {} KB (at most {} KB)", wasm.len() / 1000, MAX_WASM / 1000);
            }
            imports_nothing(&wasm).map_err(anyhow::Error::msg)?;
            let _ = m;
            Ok(wasm)
        })();
        let _ = std::fs::remove_dir_all(&dir);
        result
    }
}

/// Where a file goes, made safe: a plain relative path.
pub fn safe_rel(path: &str) -> Option<&Path> {
    (!path.is_empty() && !path.starts_with('/') && !path.split('/').any(|c| c.is_empty() || c == "." || c == ".." || c.contains('\\'))).then(|| Path::new(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_disk_isnt_the_things_fault() {
        for said in ["cp: error writing '/src/out.wasm': No space left on device\n", "cp: cannot create regular file '/src/out.wasm': Read-only file system", "bwrap: Can't find source path /srv/vendor: No such file or directory"] {
            assert!(machines(said), "{said}");
        }
        for said in ["", "cp: cannot stat '/tmp/target/wasm32-unknown-unknown/release/*.wasm': No such file or directory\n"] {
            assert!(!machines(said), "{said}");
        }
    }

    /// Two files that can't both be there are its own doing: it's turned down, and not tried again every hour for good with the owner told that the disk's full.
    #[test]
    fn files_in_each_others_way_are_its_own_doing() {
        let d = std::env::temp_dir().join(format!("pyr-keeper-ways-{}", std::process::id()));
        let none = PathBuf::from("/nowhere/at/all");
        let sandbox = |work: PathBuf| Sandbox { rustup_home: none.clone(), cargo_home: none.clone(), kit: none.clone(), vendor: none.clone(), work, bwrap: none.clone(), timeout: Duration::from_secs(5), memory_mb: 100 };
        let mut files = cargo("[package]\nname = \"a\"\nversion = \"1.0.0\"\n");
        files.extend([("a".to_string(), b"1".to_vec()), ("a/b".to_string(), b"2".to_vec())]);
        let e = sandbox(d.join("work")).build_addon(&files).unwrap_err();
        assert!(!e.is::<Machines>() && !e.is::<TooMuch>() && format!("{e:#}").contains("can't both be there"), "{e:#}");
        files.swap(2, 3);
        assert!(!sandbox(d.join("work")).build_addon(&files).unwrap_err().is::<Machines>());
        // Where nothing can be written at all, that's the machine's; and so it is with no sandbox there.
        std::fs::write(d.join("no"), "").unwrap();
        for work in ["no", "no/deeper"] {
            let e = sandbox(d.join(work)).build_addon(&files).unwrap_err();
            assert!(e.is::<Machines>(), "{work}: {e:#}");
        }
        files.truncate(2);
        assert!(sandbox(d.join("work")).build_addon(&files).unwrap_err().is::<Machines>(), "there's no sandbox there");
        let _ = std::fs::remove_dir_all(d);
    }

    /// The sandbox's own words, with nothing round them, in a place with room and in one with none: with none it says so on its own account, whatever the compiler makes of that.
    /// (A disk of a megabyte takes somebody who may make one: this is only tried by who can.)
    #[cfg(target_os = "linux")]
    #[test]
    fn with_no_room_the_sandbox_says_so() {
        use std::os::unix::fs::PermissionsExt;
        struct Small(PathBuf);
        impl Drop for Small {
            fn drop(&mut self) {
                for at in ["s", "t"] {
                    let _ = Command::new("umount").arg(self.0.join(at)).output();
                }
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let d = Small(std::env::temp_dir().join(format!("pyr-keeper-room-{}", std::process::id())));
        for sub in ["t", "s", "bin"] {
            std::fs::create_dir_all(d.0.join(sub)).unwrap();
        }
        let run = |cargo: &str| {
            let at = d.0.join("bin/cargo");
            std::fs::write(&at, format!("#!/bin/sh\n[ \"$1\" = --version ] && exit 0\n{cargo}\n")).unwrap();
            std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).unwrap();
            let path = format!("{}:{}", d.0.join("bin").display(), std::env::var("PATH").unwrap());
            let out = Command::new("sh").args(["-c", SCRIPT]).env("PATH", path).env("T", d.0.join("t")).env("S", d.0.join("s")).output().unwrap();
            (out.status.code().unwrap_or(-1), machines(&String::from_utf8_lossy(&out.stderr)))
        };
        std::fs::write(d.0.join("bin/rustc"), format!("#!/bin/sh\necho {}\n", d.0.join("bin").display())).unwrap();
        std::fs::set_permissions(d.0.join("bin/rustc"), std::fs::Permissions::from_mode(0o755)).unwrap();
        let builds = "mkdir -p $T/target/wasm32-unknown-unknown/release; head -c 3000000 /dev/zero > $T/target/wasm32-unknown-unknown/release/a.wasm";
        assert_eq!(run("echo 'error: No space left on device (os error 28)'; exit 101"), (1, false), "it's what the thing's own words say, and there's room");
        assert_eq!(run(builds), (0, false));
        let _ = std::fs::remove_dir_all(d.0.join("t/target"));
        // With nothing to build with, that's not the thing's doing. (All that was sent in was turned down for it.)
        std::fs::remove_file(d.0.join("bin/rustc")).unwrap();
        let there = Command::new("sh").args(["-c", "[ -d \"$(rustc --print target-libdir --target wasm32-unknown-unknown 2> /dev/null)\" ]"]).output().unwrap().status.success();
        assert_eq!(run(builds).0, if there { 0 } else { NO_TOOLS });
        std::fs::write(d.0.join("bin/rustc"), "#!/bin/sh\necho /nowhere/at/all\n").unwrap();
        std::fs::set_permissions(d.0.join("bin/rustc"), std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(run(builds), (NO_TOOLS, false));
        std::fs::write(d.0.join("bin/rustc"), format!("#!/bin/sh\necho {}\n", d.0.join("bin").display())).unwrap();
        let _ = std::fs::remove_dir_all(d.0.join("t/target"));
        let small = |at: &str| Command::new("mount").args(["-t", "tmpfs", "-o", "size=1m", "tmpfs"]).arg(d.0.join(at)).output().is_ok_and(|o| o.status.success());
        if !small("s") {
            println!("no small disk can be made here: not tried");
            return;
        }
        assert_eq!(run(builds), (1, true), "what it built doesn't fit");
        let _ = std::fs::remove_dir_all(d.0.join("t/target"));
        assert_eq!(run("echo 'error: failed to write to it'; exit 101"), (1, true), "nor would anything else have");
        // Where it's what it was given to be built in that's full, that's its own doing.
        assert!(Command::new("umount").arg(d.0.join("s")).output().unwrap().status.success() && small("t"));
        assert_eq!(run("head -c 3000000 /dev/zero > $T/much; exit 101"), (FULL, false));
    }

    #[test]
    fn cargo_settings_sent_in_are_not_built_with() {
        for p in [".cargo/config.toml", ".cargo/config", "rust-toolchain.toml", "rust-toolchain", "Cargo.lock"] {
            assert!(left_out_of_build(p), "{p}");
        }
        for p in ["Cargo.toml", "src/lib.rs", "pyr-plugin/src/lib.rs", "docs/.cargo-notes.md"] {
            assert!(!left_out_of_build(p), "{p}");
        }
    }

    fn cargo(text: &str) -> Vec<(String, Vec<u8>)> {
        vec![("Cargo.toml".into(), text.as_bytes().to_vec()), ("src/lib.rs".into(), b"".to_vec())]
    }

    #[test]
    fn only_the_kits_crates_and_no_build_scripts() {
        let ok = "[package]\nname = \"pyr-dice\"\nversion = \"1.1.0\"\n[dependencies]\npyr-plugin = { path = \"../kit\" }\nserde = \"1\"\n[package.metadata.pyr]\npermissions = [\"commands\", \"panel\"]\n";
        let m = manifest(&cargo(ok)).unwrap();
        assert_eq!((m.package.as_str(), m.permissions.len(), m.version.as_str()), ("pyr-dice", 2, "1.1.0"));
        for bad in [
            "[package]\nname = \"x\"\n[dependencies]\nreqwest = \"1\"\n",
            "[package]\nname = \"x\"\nbuild = \"b.rs\"\n",
            "[package]\nname = \"x\"\n[build-dependencies]\ncc = \"1\"\n",
            "[package]\nname = \"x\"\n[dependencies]\nserde = { git = \"https://e.vil/serde\" }\n",
            "[package]\nname = \"x\"\n[patch.crates-io]\nserde = { path = \"x\" }\n",
            "[package]\nname = \"x y\"\n",
        ] {
            assert!(manifest(&cargo(bad)).is_err(), "{bad}");
        }
        let mut with_build = cargo(ok);
        with_build.push(("build.rs".into(), b"fn main(){}".to_vec()));
        assert!(manifest(&with_build).is_err());
        let sm = sandbox_manifest(&cargo(ok)).unwrap();
        assert!(sm.contains("path = \"/kit\"") && sm.contains("[workspace]") && sm.contains("panic = \"abort\""), "{sm}");
    }

    #[test]
    fn modules_that_import_are_refused() {
        // (magic, version, an empty type section; then an import section with one import.)
        let none = [b"\0asm".as_slice(), &[1, 0, 0, 0], &[1, 1, 0]].concat();
        assert!(imports_nothing(&none).is_ok());
        let one = [b"\0asm".as_slice(), &[1, 0, 0, 0], &[2, 7, 1, 1, b'e', 1, b'f', 0, 0]].concat();
        assert!(imports_nothing(&one).unwrap_err().contains("imports 1"));
        assert!(imports_nothing(b"MZ......").is_err());
    }

    #[test]
    fn paths_stay_inside() {
        assert!(safe_rel("src/lib.rs").is_some());
        for bad in ["/etc/x", "../x", "a/../../x", "a//b", "", "a\\b"] {
            assert!(safe_rel(bad).is_none(), "{bad}");
        }
    }
}
