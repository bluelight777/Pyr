//! A release's files, each by itself, for the updates that bring only what changed (scripts/make-release.sh):
//!
//!   cargo run --release -p pyr-parts --features make --example parts -- --version 0.16.27 \
//!       --new <the new version's folder> --old <0.16.26's> [--old <0.16.25's> ...] \
//!       --url https://pyr.gg/parts/0.16.27/windows --out <upload>/parts/0.16.27/windows \
//!       [--optional pyr-server.exe,pyr-bot.exe] [--setup icons/]
//!
//! Writes list.json (its SHA-256 goes in the signed release file) and the pieces it names. Every patch is
//! made into the new file here, by Pyr's own code, before it's kept.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{Context, Result, bail, ensure};
use pyr_parts::{Asset, File, List, Patch, apply, make};
use pyr_proto::release::sha256_hex;

/// Files up to this come whole (packed); a bigger one comes as a patch, or with the setup.
const SMALL: usize = 600_000;

fn files_of(dir: &Path) -> Result<Vec<String>> {
    fn walk(d: &Path, base: &Path, out: &mut Vec<String>) -> Result<()> {
        for e in std::fs::read_dir(d).with_context(|| d.display().to_string())? {
            let p = e?.path();
            if p.is_dir() {
                walk(&p, base, out)?;
            } else {
                out.push(p.strip_prefix(base)?.to_str().context("a name that isn't text")?.replace('\\', "/"));
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out)?;
    out.sort();
    Ok(out)
}

/// Runnable, as the file is on Linux; on Windows, by its name.
fn runs(path: &Path, name: &str) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = name;
        std::fs::metadata(path).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        name.ends_with(".exe")
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let all = |flag: &str| args.iter().enumerate().filter(|(_, a)| *a == flag).filter_map(|(i, _)| args.get(i + 1).cloned()).collect::<Vec<_>>();
    let one = |flag: &str| all(flag).pop().with_context(|| flag.to_string());
    let (version, new, url, out) = (one("--version")?, PathBuf::from(one("--new")?), one("--url")?, PathBuf::from(one("--out")?));
    let olds: Vec<PathBuf> = all("--old").into_iter().map(PathBuf::from).collect();
    let optional = one("--optional").unwrap_or_default();
    let setup = one("--setup").unwrap_or_default();
    ensure!(!out.exists(), "{} is there already", out.display());
    std::fs::create_dir_all(&out)?;
    let url = url.trim_end_matches('/').to_string();
    let save = |name: &str, bytes: &[u8]| -> Result<Asset> {
        std::fs::write(out.join(name), bytes)?;
        Ok(Asset { url: format!("{url}/{name}"), sha256: sha256_hex(bytes), size: bytes.len() as u64 })
    };
    // (A piece's name: the file's, its folders by dots, and what it's from by the start of that file's SHA-256.)
    let flat = |p: &str| p.replace(['/', ' '], ".");
    let mut files = Vec::new();
    let mut jobs = Vec::new();
    for path in files_of(&new)? {
        let at = new.join(&path);
        let bytes = std::fs::read(&at)?;
        let mut f = File {
            sha256: sha256_hex(&bytes),
            size: bytes.len() as u64,
            run: runs(&at, &path),
            optional: optional.split(',').any(|o| o == path),
            setup: !setup.is_empty() && path.starts_with(&setup),
            path,
            ..Default::default()
        };
        if bytes.len() <= SMALL {
            let packed = make::pack(&bytes)?;
            ensure!(make::unpack(&packed)? == bytes, "{} doesn't unpack to itself", f.path);
            f.whole = Some(save(&format!("{}.whole", flat(&f.path)), &packed)?);
        } else {
            // (The same file in two versions: one patch of it.)
            let mut seen = vec![f.sha256.clone()];
            for old in &olds {
                let Ok(before) = std::fs::read(old.join(&f.path)) else { continue };
                let from = sha256_hex(&before);
                if !seen.contains(&from) {
                    seen.push(from.clone());
                    jobs.push((files.len(), from, old.join(&f.path)));
                }
            }
        }
        files.push(f);
    }
    // The big ones: a few patches at a time (each takes some ten times its file in memory).
    let left = Mutex::new(jobs);
    let made = Mutex::new(Vec::new());
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get() / 4).clamp(1, 6);
    std::thread::scope(|s| -> Result<()> {
        let all: Vec<_> = (0..workers)
            .map(|_| {
                s.spawn(|| -> Result<()> {
                    loop {
                        let Some((i, from, old)) = left.lock().expect("no one stopped holding it").pop() else { return Ok(()) };
                        let f = &files[i];
                        let (before, after) = (std::fs::read(&old)?, std::fs::read(new.join(&f.path))?);
                        let patch = make::patch(&before, &after)?;
                        let mut again = Vec::with_capacity(after.len());
                        apply(&before, &patch, f.size, &mut again)?;
                        ensure!(again == after, "the patch of {} doesn't make the new one", old.display());
                        let piece = save(&format!("{}.from-{}", flat(&f.path), &from[..12]), &patch)?;
                        println!("{:<34} {:>6.1} MB, from {}: {:.2} MB", f.path, f.size as f64 / 1e6, old.parent().unwrap_or(&old).display(), piece.size as f64 / 1e6);
                        made.lock().expect("no one stopped holding it").push((i, old, Patch { from, piece }));
                    }
                })
            })
            .collect();
        for t in all {
            if t.join().is_err() {
                bail!("making a patch stopped");
            }
        }
        Ok(())
    })?;
    let mut made = made.into_inner().expect("no one stopped holding it");
    // (In the order the old versions were given.)
    made.sort_by_key(|(i, old, _)| (*i, olds.iter().position(|o| old.starts_with(o))));
    for (i, _, p) in made {
        files[i].patches.push(p);
    }
    let list = List { version: version.clone(), files };
    list.check(&version).map_err(anyhow::Error::msg)?;
    let text = serde_json::to_vec(&list)?;
    std::fs::write(out.join("list.json"), &text)?;
    // What each earlier version has to bring.
    for old in &olds {
        let plan = pyr_parts::plan(&list, old);
        match plan {
            Ok(p) => println!("from {}: {:.2} MB, {} files", old.display(), p.bytes() as f64 / 1e6, p.changed().len()),
            Err(e) => println!("from {}: the setup ({e})", old.display()),
        }
    }
    println!("{}: {} files, a list of {} KB", out.display(), list.files.len(), text.len() / 1000);
    Ok(())
}
