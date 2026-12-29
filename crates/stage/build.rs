//! How the machines' files (their pictures, films and sounds) are taken into the program.
//!
//! As a rule all of them are in it: a test, the lab and a quick build have everything there is. For a release (`PYR_SLOT_PACKS=<folder>`) each machine's go into one file in that folder, its pack, and the program only knows what that
//! is to be: how long, its SHA-256, and where in it each file begins. It's fetched as the machine's first opened (the app's casino/packs.rs). All of them are 250 MB, and every update of Pyr would have been that much bigger for
//! everybody, whatever they play.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

use sha2::{Digest, Sha256};

/// Every picture, film and sound under there, by its path from the first of those folders.
fn find(folder: &Path, at: &str, all: &mut Vec<String>) {
    for e in fs::read_dir(folder).expect("the machines' files").flatten() {
        let name = format!("{at}{}", e.file_name().to_str().expect("a plain name"));
        if e.path().is_dir() {
            find(&e.path(), &format!("{name}/"), all);
        } else if [".webp", ".mp4", ".opus"].iter().any(|x| name.ends_with(x)) {
            all.push(name);
        }
    }
}

fn main() {
    let assets = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("assets");
    println!("cargo::rerun-if-env-changed=PYR_SLOT_PACKS");
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=assets");
    let to = env::var_os("PYR_SLOT_PACKS").filter(|p| !p.is_empty()).map(PathBuf::from);
    let mut all = Vec::new();
    find(&assets, "", &mut all);
    all.sort();
    // (What every machine has is in no machine's folder, and always in the program.)
    let whose = |path: &str| path.split_once('/').map(|p| p.0.to_string()).filter(|m| m != "sound" && to.is_some());

    let mut code = String::from("static FILES: &[(&str, &[u8])] = &[\n");
    for path in all.iter().filter(|p| whose(p).is_none()) {
        writeln!(code, "    ({path:?}, include_bytes!({:?})),", assets.join(path)).unwrap();
    }
    code += "];\n";
    if let Some(to) = &to {
        // (What's in there of another build isn't this one's.)
        fs::create_dir_all(to).expect("the packs' folder");
        for e in fs::read_dir(to).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "pack")) {
            fs::remove_file(e.path()).expect("an old pack taken away");
        }
    }
    let mut machines: Vec<String> = all.iter().filter_map(|p| whose(p)).collect();
    machines.dedup();
    // (A list of its own, not a borrowed one: each remembers whether it's here, and nothing that can change may be borrowed in a static.)
    writeln!(code, "pub static PACKS: [Pack; {}] = [", machines.len()).unwrap();
    for m in machines {
        let (mut bytes, mut files) = (Vec::new(), String::new());
        for path in all.iter().filter(|p| whose(p).as_ref() == Some(&m)) {
            let file = fs::read(assets.join(path)).expect(path);
            write!(files, "({:?}, {}, {}), ", &path[m.len() + 1..], bytes.len(), file.len()).unwrap();
            bytes.extend(file);
        }
        let sha256: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
        writeln!(code, "    Pack::new({m:?}, {sha256:?}, {}, &[{files}]),", bytes.len()).unwrap();
        fs::write(to.as_ref().unwrap().join(format!("{m}-{}.pack", &sha256[..16])), bytes).expect("a pack");
    }
    code += "];\n";
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("kept.rs"), code).unwrap();
}
