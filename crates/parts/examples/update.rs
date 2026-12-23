//! Brings a Pyr's folder up to date from a version's parts on this disk, as Pyr itself would from the website
//! (a release's check, and to see how long it takes):
//!
//!   cargo run --release -p pyr-parts --example update -- <Pyr's folder> <parts folder> <version> [--whole <a new folder>]
//!
//! `--whole`: into a new folder with everything in it, as on Linux; else in place, as on Windows.

use std::path::PathBuf;
use std::time::Instant;

use pyr_parts::{Asset, List, clear, leftovers, place, plan};

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [home, parts, version] = args.get(..3).and_then(|a| <&[String; 3]>::try_from(a).ok()).ok_or("update <Pyr's folder> <parts folder> <version> [--whole <a new folder>]")?;
    let (home, parts) = (PathBuf::from(home), PathBuf::from(parts));
    let whole = args.iter().position(|a| a == "--whole").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let text = std::fs::read(parts.join("list.json")).map_err(|e| e.to_string())?;
    let list = List::read(&text, version)?;
    let t = Instant::now();
    let p = plan(&list, &home)?;
    println!("looked at in {} ms: {} files to change, {:.2} MB to bring", t.elapsed().as_millis(), p.changed().len(), p.bytes() as f64 / 1e6);
    let work = home.join("update");
    let new = whole.clone().unwrap_or_else(|| work.join("new"));
    std::fs::create_dir_all(&new).map_err(|e| e.to_string())?;
    let t = Instant::now();
    let fetch = |a: &Asset, came: &mut dyn FnMut(u64)| {
        let b = std::fs::read(parts.join(a.url.rsplit('/').next().unwrap_or(""))).map_err(|e| e.to_string())?;
        came(b.len() as u64);
        Ok(b)
    };
    p.build(&new, whole.is_some(), &fetch, |_| {})?;
    println!("made in {} ms", t.elapsed().as_millis());
    if whole.is_none() {
        let t = Instant::now();
        place(&new, &home, &work.join("old"), &p.changed())?;
        println!("in place in {} ms", t.elapsed().as_millis());
        clear(&leftovers(&work, std::time::Duration::ZERO));
    }
    // Everything in the list is there now, to the byte.
    let left = plan(&list, whole.as_deref().unwrap_or(&home))?;
    match left.changed().as_slice() {
        [] => println!("up to date"),
        more => return Err(format!("still not up to date: {more:?}")),
    }
    Ok(())
}
