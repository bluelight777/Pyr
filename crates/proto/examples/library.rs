//! Sign the Pyr Library's lists (`library/index2.json` on pyr.gg, and `library/index.json` for
//! Pyr 0.8.0 and older).
//!
//!   cargo run -p pyr-proto --example library -- sign --key release-key.txt \
//!       --in installer/site/library/plugins.json --files dist/library/files \
//!       --out dist/library/index2.json --older-out dist/library/index.json
//!
//! `--older-out` also writes the list Pyr 0.8.0 and older read: the same, less the skins that
//! need a newer Pyr (a skin with shapes of its own, `look`), which those would refuse.
//!
//! `plugins.json` describes the plugins (see `pyr_proto::library::Entry`), naming each file by
//! where it is under `--files` (the same layout as `library/files/` on the website):
//!
//!   { "plugins": [ { "id": "dice", "name": "Dice", "kind": "addon", "version": "1.0.0",
//!       "summary": "...", "permissions": ["commands"], "wasm": "dice/1.0.0/dice.wasm",
//!       "icon": "dice/icon.png" }, ... ] }
//!
//! Programs list `windows` and `linux` files, and `run` (the file to start). Skins are listed
//! apart, each by its folder under `--files` (every file in it is the skin's, checked as Pyr
//! checks skins):
//!
//!   "skins": [ { "id": "blood-moon", "name": "Blood Moon", "version": "1.0", "summary": "...",
//!       "author": "...", "dir": "blood-moon/1.0" } ]
//!
//! What's made in Pyr's Studio (0.17.0) is listed apart too, by its folder: its `app.json` or `plugin.json` says the rest.
//!
//!   "made": [ { "id": "trivia-night", "dir": "trivia-night/1.0", "description": "..." } ]
//!
//! (`--with index4.json --trust <its key> --from https://pyr.gg/library/` puts what's in another list in as well, its files
//! from there: for a list to try a Pyr with.)
//!
//! The tool reads every file, puts its SHA-256 and size in the list, and signs the list with
//! the release key (with the library's own context), good for `--valid-days` (180 unless told).
//! With `--endorse`, it endorses each program with the key too: a list for the Keeper to take in
//! (`keeper/add/` in a release: a new program listed, like Pyr Prop Bets).
//!
//!   cargo run -p pyr-proto --example library -- endorse --key release-key-2.txt \
//!       --trust <the key before's public half> --in index3.json --out for-key-2.json
//!
//! endorses every program in a list again with the release key (since the rebuild's new key:
//! the live list, certified by the key before, for the Keeper to take in for `index4.json`).
//!
//!   cargo run -p pyr-proto --example library -- refresh --key release-key.txt --in index.json
//!
//! signs the same list again with new dates.
//!
//!   cargo run -p pyr-proto --example library -- certify --key release-key.txt --keeper <public key> \
//!       --days 400 --out keeper-cert.json
//!
//!   cargo run -p pyr-proto --example library -- pubkey --key keeper-key.txt
//!
//! prints a key file's public half.
//!
//! certifies the Library Keeper's key (it signs `index3.json` with it until then).
//!
//!   cargo run -p pyr-proto --example library -- endorse --key release-key.txt --in index3.json \
//!       --out index3-signed.json
//!
//! signs a list again with the release key itself (it may be one the Keeper signed: the live
//! one), endorsing each program in it, ready for `pyr-keeper import`.
//!
//!   cargo run -p pyr-proto --example library -- check-skin skins/aurora skins/blood-moon
//!
//! checks skin folders the way Pyr and the library do, without signing anything.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use pyr_proto::b64;
use pyr_proto::crypto::Identity;
use pyr_proto::library::{self, Entry, File, Kind, Library, Permission, MadeEntry, SkinEntry};
use serde::Deserialize;

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn load_key(path: &str) -> Result<Identity> {
    let key_text = std::fs::read_to_string(path)?;
    let seed = b64::decode_array::<32>(key_text.trim()).context("bad key file")?;
    Ok(Identity::from_seed(seed))
}

/// A plugin as described for signing: files named by where they are under `--files`.
#[derive(Deserialize)]
struct Described {
    id: String,
    name: String,
    kind: Kind,
    version: String,
    summary: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    license: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    review: String,
    #[serde(default)]
    icon: Option<String>,
    #[serde(default)]
    permissions: Vec<Permission>,
    #[serde(default)]
    windows: Vec<String>,
    #[serde(default)]
    linux: Vec<String>,
    #[serde(default)]
    wasm: Option<String>,
    #[serde(default)]
    run: String,
    #[serde(default)]
    updated: i64,
}

/// A skin as described for signing: its folder under `--files`.
#[derive(Deserialize)]
struct DescribedSkin {
    id: String,
    name: String,
    version: String,
    summary: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    license: String,
    #[serde(default)]
    review: String,
    dir: String,
    #[serde(default)]
    updated: i64,
}

#[derive(Deserialize)]
struct Described2 {
    plugins: Vec<Described>,
    #[serde(default)]
    skins: Vec<DescribedSkin>,
    #[serde(default)]
    made: Vec<DescribedMade>,
}

#[derive(Deserialize)]
struct DescribedMade {
    id: String,
    dir: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    review: String,
    #[serde(default)]
    updated: i64,
    #[serde(default)]
    needs: String,
}

/// Every file in a skin's folder: (path in the skin, bytes), in a stable order.
fn skin_files(files: &Path, dir: &str) -> Result<Vec<(String, Vec<u8>)>> {
    if dir.contains("..") || dir.starts_with('/') {
        bail!("{dir}: not a plain path");
    }
    let root = files.join(dir);
    let mut out = Vec::new();
    let mut stack = vec![root.clone()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).with_context(|| format!("reading {}", d.display()))? {
            let path = e?.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let rel: Vec<String> = path.strip_prefix(&root)?.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect();
                out.push((rel.join("/"), std::fs::read(&path)?));
            }
        }
    }
    out.sort();
    Ok(out)
}

fn file(files: &Path, rel: &str) -> Result<File> {
    if rel.contains("..") || rel.starts_with('/') {
        bail!("{rel}: not a plain path");
    }
    let bytes = std::fs::read(files.join(rel)).with_context(|| format!("reading {rel}"))?;
    let name = Path::new(rel).file_name().context("file name")?.to_string_lossy().to_string();
    Ok(File { path: name, url: format!("files/{rel}"), sha256: pyr_proto::release::sha256_hex(&bytes), size: bytes.len() as u64 })
}

/// As long as what a program is may be said (its `summary`): three lines of its card, and it's never cut off (Blue, Dec 26, of six that were).
const CARD: usize = 110;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    match args.first().map(String::as_str) {
        Some("sign") => {
            let key = load_key(&get("--key").context("--key")?)?;
            let files = std::path::PathBuf::from(get("--files").context("--files")?);
            let described: Described2 = serde_json::from_str(&std::fs::read_to_string(get("--in").context("--in")?)?)?;
            let days: i64 = get("--valid-days").map(|d| d.parse()).transpose()?.unwrap_or(library::VALID_DAYS);
            let mut plugins = Vec::new();
            for d in described.plugins {
                anyhow::ensure!(d.summary.chars().count() <= CARD, "{}: what it is (summary) is {} letters, and its card has room for {CARD}", d.id, d.summary.chars().count());
                // A program's files keep their places in its folder: what follows
                // <id>/<version>/<system>/ (Pyropoly's assets/fonts/OFL.txt), else their names.
                let list = |l: &[String], system: &str| {
                    let prefix = format!("{}/{}/{system}/", d.id, d.version);
                    l.iter()
                        .map(|r| {
                            let mut f = file(&files, r)?;
                            if let Some(inner) = r.strip_prefix(&prefix) {
                                f.path = inner.to_string();
                            }
                            Ok(f)
                        })
                        .collect::<Result<Vec<_>>>()
                };
                let e = Entry {
                    windows: list(&d.windows, "windows")?,
                    linux: list(&d.linux, "linux")?,
                    wasm: d.wasm.as_deref().map(|r| file(&files, r)).transpose()?,
                    icon: d.icon.as_deref().map(|r| file(&files, r)).transpose()?,
                    id: d.id,
                    name: d.name,
                    kind: d.kind,
                    version: d.version,
                    summary: d.summary,
                    description: d.description,
                    author: d.author,
                    license: d.license,
                    source: d.source,
                    review: d.review,
                    permissions: d.permissions,
                    run: d.run,
                    updated: if d.updated > 0 { d.updated } else { now() },
                    endorsement: String::new(),
                };
                e.check().map_err(anyhow::Error::msg)?;
                // (`--endorse`: each program endorsed by the key too, for a list the Keeper takes
                // in: its own lists only carry programs the release key endorsed.)
                let mut e = e;
                if args.iter().any(|a| a == "--endorse") && e.kind == Kind::Program {
                    e.endorsement = library::endorse(&key, &e);
                    anyhow::ensure!(library::endorsed(&e, &key.user_id()), "{}: its endorsement doesn't check", e.id);
                }
                println!("{} {} ({}): {} bytes{}", e.id, e.version, e.kind.label(), e.windows.iter().chain(&e.linux).chain(&e.wasm).map(|f| f.size).sum::<u64>(), if e.endorsement.is_empty() { "" } else { ", endorsed" });
                plugins.push(e);
            }
            let mut skins = Vec::new();
            for d in described.skins {
                let found = skin_files(&files, &d.dir)?;
                let report = pyr_proto::skin::check(&found);
                if !report.ok() {
                    bail!("{}: {}", d.id, report.problems.join("; "));
                }
                for n in &report.notes {
                    println!("{}: note: {n}", d.id);
                }
                // A skin is listed under its maker's name: the author in its own skin.json (what
                // came with it when it was sent in; the Claude connector fills in the sender's
                // Pyr name), never another. The list may leave it out; if it says, it must agree.
                let m = &report.manifest;
                let maker = m.author.trim().to_string();
                if !d.author.trim().is_empty() && d.author.trim() != maker {
                    bail!("{}: listed as by {:?}, but its skin.json says {:?} (a skin is listed under its maker's name)", d.id, d.author.trim(), maker);
                }
                if d.version.trim() != m.version.trim() || d.name.trim() != m.name.trim() {
                    bail!("{}: listed as {} {}, but its skin.json says {} {}", d.id, d.name, d.version, m.name, m.version);
                }
                let list: Vec<File> = found
                    .iter()
                    .map(|(rel, bytes)| File {
                        path: rel.clone(),
                        url: format!("files/{}/{rel}", d.dir.trim_end_matches('/')),
                        sha256: pyr_proto::release::sha256_hex(bytes),
                        size: bytes.len() as u64,
                    })
                    .collect();
                let preview = list.iter().find(|f| pyr_proto::skin::is_preview(&f.path)).cloned();
                let e = SkinEntry {
                    id: d.id,
                    name: d.name,
                    version: d.version,
                    summary: d.summary,
                    description: d.description,
                    author: maker,
                    license: d.license,
                    files: list,
                    preview,
                    review: d.review,
                    updated: if d.updated > 0 { d.updated } else { now() },
                    // A skin with shapes or a cursor of its own is only listed for the Pyrs that
                    // know them; older ones would refuse its skin.json.
                    needs: m.needs().to_string(),
                };
                e.check().map_err(anyhow::Error::msg)?;
                println!("{} {} (Skin): {} bytes", e.id, e.version, e.size());
                skins.push(e);
            }
            let mut made = Vec::new();
            for d in described.made {
                let found = skin_files(&files, &d.dir)?;
                let report = pyr_proto::made::check(&found);
                if !report.ok() {
                    bail!("{}: {}", d.id, report.problems.join("; "));
                }
                for n in &report.notes {
                    println!("{}: note: {n}", d.id);
                }
                let list = found.iter().map(|(rel, b)| File { path: rel.clone(), url: format!("files/{}/{rel}", d.dir.trim_end_matches('/')), sha256: pyr_proto::release::sha256_hex(b), size: b.len() as u64 }).collect();
                let e = MadeEntry { id: d.id, what: report.what, manifest: report.manifest, description: d.description, files: list, review: d.review, updated: if d.updated > 0 { d.updated } else { now() }, needs: d.needs };
                e.check().map_err(anyhow::Error::msg)?;
                println!("{} {} ({:?}, made in the Studio): {} bytes", e.id, e.version(), e.what, e.size());
                made.push(e);
            }
            if let Some(other) = get("--with") {
                let more = library::open_whole(&std::fs::read_to_string(&other)?, &get("--trust").context("--trust")?).map_err(anyhow::Error::msg)?;
                let from = get("--from").context("--from")?;
                let there = |f: &mut File| f.url = format!("{from}{}", f.url);
                for mut e in more.plugins {
                    e.windows.iter_mut().chain(&mut e.linux).chain(&mut e.wasm).chain(&mut e.icon).for_each(there);
                    plugins.push(e);
                }
                for mut s in more.skins {
                    s.files.iter_mut().chain(&mut s.preview).for_each(there);
                    skins.push(s);
                }
            }
            let lib = Library { issued: now(), expires: now() + days * 86_400, plugins, skins, made };
            let out = get("--out").unwrap_or_else(|| "index2.json".into());
            std::fs::write(&out, serde_json::to_string_pretty(&library::sign(&key, &lib))?)?;
            // Check it opens with the key it was signed with, as the app will.
            library::open(&std::fs::read_to_string(&out)?, &key.user_id()).map_err(anyhow::Error::msg)?;
            println!("wrote {out}: {} plugins, {} skins and {} made in the Studio, signed by {}, good for {days} days", lib.plugins.len(), lib.skins.len(), lib.made.len(), key.user_id());
            if let Some(older) = get("--older-out") {
                let mut old = lib.clone();
                old.skins.retain(|s| s.needs.is_empty());
                old.made.clear();
                std::fs::write(&older, serde_json::to_string_pretty(&library::sign(&key, &old))?)?;
                println!("wrote {older} (for Pyr 0.8.0 and older): {} plugins and {} skins", old.plugins.len(), old.skins.len());
            }
        }
        Some("pubkey") => {
            // A key file's public half (its user id): what a certificate or `release_key` names.
            println!("{}", load_key(&get("--key").context("--key")?)?.user_id());
        }
        Some("certify") => {
            let key = load_key(&get("--key").context("--key")?)?;
            let keeper = get("--keeper").context("--keeper")?;
            let days: i64 = get("--days").map(|d| d.parse()).transpose()?.unwrap_or(400);
            let cert = library::certify(&key, &keeper, now() + days * 86_400);
            let out = get("--out").unwrap_or_else(|| "keeper-cert.json".into());
            std::fs::write(&out, serde_json::to_string_pretty(&cert)?)?;
            println!("wrote {out}: {keeper} may sign Library lists for {days} days");
        }
        Some("endorse") => {
            let key = load_key(&get("--key").context("--key")?)?;
            let input = get("--in").context("--in")?;
            let text = std::fs::read_to_string(&input)?;
            // Signed by the release key, or by a Keeper it certified (the live list); or, with
            // `--trust KEY` (a public half), by that key or a Keeper it certified: the live
            // `index3.json` the release key before this one certified, its programs endorsed
            // again with the new key for the Keeper's `index4.json` (the rebuild's key change).
            let trusted = get("--trust").unwrap_or_else(|| key.user_id());
            let mut lib = library::open_whole(&text, &trusted).map_err(anyhow::Error::msg)?;
            for p in &mut lib.plugins {
                if p.kind == library::Kind::Program {
                    p.endorsement = library::endorse(&key, p);
                    println!("endorsed {} {}", p.id, p.version);
                }
            }
            let days: i64 = get("--valid-days").map(|d| d.parse()).transpose()?.unwrap_or(library::VALID_DAYS);
            lib.issued = now();
            lib.expires = now() + days * 86_400;
            let out = get("--out").context("--out")?;
            std::fs::write(&out, serde_json::to_string_pretty(&library::sign(&key, &lib))?)?;
            println!("wrote {out}: {} plugins, {} skins, signed with the release key", lib.plugins.len(), lib.skins.len());
        }
        // (0.17.1) New words for programs that are listed already, their files as they are: `--in` is the list that's up, `--words` {"id": "what it is, in a line or two"}. For the
        // Keeper to take in.
        Some("words") => {
            let key = load_key(&get("--key").context("--key")?)?;
            let mut lib = library::open_whole(&std::fs::read_to_string(get("--in").context("--in")?)?, &key.user_id()).map_err(anyhow::Error::msg)?;
            let words: std::collections::BTreeMap<String, String> = serde_json::from_str(&std::fs::read_to_string(get("--words").context("--words")?)?)?;
            lib.plugins.retain(|p| words.contains_key(&p.id));
            (lib.skins, lib.made) = (Vec::new(), Vec::new());
            for p in &mut lib.plugins {
                let w = &words[&p.id];
                anyhow::ensure!(!w.trim().is_empty() && w.chars().count() <= CARD, "{}: {} letters, and a card has room for {CARD}", p.id, w.chars().count());
                p.summary = w.clone();
                println!("{} {}: {w}", p.id, p.version);
            }
            anyhow::ensure!(lib.plugins.len() == words.len(), "one of them isn't listed");
            (lib.issued, lib.expires) = (now(), now() + library::VALID_DAYS * 86_400);
            std::fs::write(get("--out").context("--out")?, serde_json::to_string_pretty(&library::sign(&key, &lib))?)?;
        }
        Some("refresh") => {
            let key = load_key(&get("--key").context("--key")?)?;
            let input = get("--in").context("--in")?;
            let days: i64 = get("--valid-days").map(|d| d.parse()).transpose()?.unwrap_or(library::VALID_DAYS);
            let mut lib = library::open_whole(&std::fs::read_to_string(&input)?, &key.user_id()).map_err(anyhow::Error::msg)?;
            lib.issued = now();
            lib.expires = now() + days * 86_400;
            let out = get("--out").unwrap_or(input);
            std::fs::write(&out, serde_json::to_string_pretty(&library::sign(&key, &lib))?)?;
            println!("wrote {out}: signed again, good for {days} days");
        }
        Some("check-made") => {
            let mut bad = 0;
            for folder in &args[1..] {
                let report = pyr_proto::made::check(&skin_files(Path::new(folder), "")?);
                report.notes.iter().for_each(|n| println!("{folder}: note: {n}"));
                report.problems.iter().for_each(|p| println!("{folder}: {p}"));
                bad += usize::from(!report.ok());
                if report.ok() {
                    println!("{folder}: ok, {} {}", report.manifest.name, report.manifest.version);
                }
            }
            if bad > 0 {
                bail!("{bad} of {} don't pass Pyr's checks", args.len() - 1);
            }
        }
        Some("check-skin") => {
            let mut bad = 0;
            for folder in &args[1..] {
                let found = skin_files(Path::new(folder), "")?;
                let report = pyr_proto::skin::check(&found);
                for n in &report.notes {
                    println!("{folder}: note: {n}");
                }
                if report.ok() {
                    println!("{folder}: ok, {} ({} files, {} KB)", report.manifest.name, found.len(), found.iter().map(|(_, b)| b.len()).sum::<usize>() / 1000);
                } else {
                    bad += 1;
                    for p in &report.problems {
                        println!("{folder}: {p}");
                    }
                }
            }
            if bad > 0 {
                bail!("{bad} of {} skins don't pass Pyr's checks", args.len() - 1);
            }
        }
        _ => bail!("usage: library sign --key FILE --in plugins.json --files DIR [--out index2.json] [--older-out index.json] [--valid-days N] | library refresh --key FILE --in index.json | library check-skin FOLDER... | library check-made FOLDER..."),
    }
    Ok(())
}
