//! The Keeper against a real server database (pyr-server's), with Claude and the sandbox
//! stood in for: what it lists, rejects and leaves for a person, and that the list it signs
//! opens the way Pyr opens it.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use anyhow::Result;
use pyr_keeper::build::Builder;
use pyr_keeper::review::{NoVerdict, Request, Reviewer, Verdict};
use pyr_keeper::{Config, Keeper};
use pyr_proto::control::{PluginSubmission, SourceFile, SubmissionStatus};
use pyr_proto::crypto::Identity;
use pyr_proto::library::{self, Entry, File, Kind, Library, Permission, SkinEntry};
use pyr_server::db::Db;

struct FakeClaude {
    answer: RefCell<Vec<&'static str>>,
    seen: RefCell<Vec<String>>,
}

impl Reviewer for FakeClaude {
    fn review(&self, req: &Request) -> Result<Verdict> {
        self.seen.borrow_mut().push(format!("{} {}→{} images:{}\n{}", req.name, req.old_version, req.new_version, req.images.len(), req.diff));
        let d = self.answer.borrow_mut().remove(0);
        Ok(Verdict { decision: d.into(), reasons: vec![format!("because {d}")], note_to_author: format!("Verdict: {d}."), whats_new: "Better colors".into() })
    }
}

struct FakeBuild;
impl Builder for FakeBuild {
    fn build_addon(&self, files: &[(String, Vec<u8>)]) -> Result<Vec<u8>> {
        let lib = files.iter().find(|(p, _)| p == "src/lib.rs").map(|(_, b)| b.clone()).unwrap_or_default();
        anyhow::ensure!(!String::from_utf8_lossy(&lib).contains("compile_error"), "error: compile_error!");
        Ok([b"\0asm".as_slice(), &[1, 0, 0, 0], &lib].concat())
    }
}

fn src(files: &[(&str, &[u8])]) -> Vec<SourceFile> {
    files.iter().map(|(p, b)| SourceFile { path: p.to_string(), data: pyr_proto::b64::encode(b) }).collect()
}

fn submit(db: &Db, author: &str, name: &str, kind: &str, version: &str, update_of: i64, files: Vec<SourceFile>) -> i64 {
    let sub = PluginSubmission { name: name.into(), kind: kind.into(), version: version.into(), author: "Mara".into(), author_id: author.into(), update_of, files: files.clone(), ..Default::default() };
    db.add_submission(&sub, &serde_json::to_string(&files).unwrap(), 10, "").unwrap()
}

fn skin_json(version: &str, accent: &str) -> Vec<u8> {
    let mut v: serde_json::Value = serde_json::from_str(&pyr_proto::skin::starter("Sunset", "Mara")).unwrap();
    v["version"] = version.into();
    v["colors"]["ember"] = accent.into();
    serde_json::to_vec_pretty(&v).unwrap()
}

fn file(url: &str, bytes: &[u8]) -> File {
    File { path: url.rsplit('/').next().unwrap().into(), url: url.into(), sha256: pyr_proto::release::sha256_hex(bytes), size: bytes.len() as u64 }
}

const CARGO_V1: &str = "[package]\nname = \"pyr-dice\"\nversion = \"1.0.0\"\n[dependencies]\npyr-plugin = { path = \"../kit\" }\n[package.metadata.pyr]\npermissions = [\"commands\", \"panel\"]\n";

fn setup(dir: &Path, release: &Identity) -> (Db, Config) {
    let db = Db::open(&dir.join("server.db")).unwrap();
    let web = dir.join("web");
    std::fs::create_dir_all(&web).unwrap();
    // What's listed now (as the release key signed it): a skin, an add-on, and a program the
    // release key endorsed.
    let skin_v1 = skin_json("1.0", "#ff7a3d");
    let mut prog = Entry {
        id: "chimbrowser".into(),
        name: "Chimbrowser".into(),
        kind: Kind::Program,
        version: "0.1.3".into(),
        summary: "A browser".into(),
        description: String::new(),
        author: "Chimbita".into(),
        license: String::new(),
        source: String::new(),
        icon: None,
        permissions: vec![],
        windows: vec![file("files/chimbrowser/0.1.3/windows/chimbrowser.exe", b"MZ")],
        linux: vec![],
        wasm: None,
        run: "chimbrowser.exe".into(),
        review: String::new(),
        updated: 1,
        endorsement: String::new(),
    };
    prog.endorsement = library::endorse(release, &prog);
    let dice = Entry {
        id: "dice".into(),
        name: "Dice".into(),
        kind: Kind::Addon,
        windows: vec![],
        run: String::new(),
        wasm: Some(file("files/dice/1.0.0/pyr_dice.wasm", b"\0asm")),
        permissions: vec![Permission::Commands, Permission::Panel],
        version: "1.0.0".into(),
        endorsement: String::new(),
        ..prog.clone()
    };
    let sunset = SkinEntry {
        id: "sunset".into(),
        name: "Sunset".into(),
        version: "1.0".into(),
        summary: "Warm".into(),
        description: String::new(),
        author: "Mara".into(),
        license: String::new(),
        files: vec![file("files/sunset/1.0/skin.json", &skin_v1)],
        preview: None,
        review: String::new(),
        updated: 1,
        needs: String::new(),
    };
    let lib = Library { issued: 100, expires: i64::MAX / 2, plugins: vec![prog, dice], skins: vec![sunset], ..Default::default() };
    std::fs::write(web.join("index3.json"), serde_json::to_string(&library::sign(release, &lib)).unwrap()).unwrap();
    let keeper = Identity::generate();
    std::fs::write(dir.join("keeper-key.txt"), pyr_proto::b64::encode(&keeper.seed())).unwrap();
    let cert = library::certify(release, &keeper.user_id(), i64::MAX / 4);
    std::fs::write(dir.join("cert.json"), serde_json::to_string(&cert).unwrap()).unwrap();
    let cfg = Config {
        guild_db: dir.join("server.db"),
        web_library: web,
        state_dir: dir.join("state"),
        key_file: dir.join("keeper-key.txt"),
        cert_file: dir.join("cert.json"),
        release_key: release.user_id(),
        api_key_file: PathBuf::new(),
        model: "test".into(),
        rustup_home: PathBuf::new(),
        cargo_home: PathBuf::new(),
        kit: PathBuf::new(),
        vendor: PathBuf::new(),
        work: PathBuf::new(),
        bwrap: PathBuf::new(),
        poll_secs: 60,
        valid_days: 30,
        release_key2: String::new(),
        cert2_file: None,
    };
    (db, cfg)
}

fn status(db: &Db, id: i64) -> (SubmissionStatus, String) {
    let (e, _) = db.submission(id).unwrap();
    (e.status, e.note)
}

#[test]
fn new_versions_of_listed_things_are_listed_rejected_or_left_for_a_person() {
    let dir = std::env::temp_dir().join(format!("pyr-keeper-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let release = Identity::generate();
    let (db, cfg) = setup(&dir, &release);
    let mara = Identity::generate().user_id();
    // What's listed came from these submissions (listed by a person).
    let skin1 = submit(&db, &mara, "Sunset", "skin", "1.0", 0, src(&[("skin.json", &skin_json("1.0", "#ff7a3d"))]));
    db.set_submission_status(skin1, SubmissionStatus::Listed, "").unwrap();
    let dice1 = submit(&db, &mara, "Dice", "addon", "1.0.0", 0, src(&[("Cargo.toml", CARGO_V1.as_bytes()), ("src/lib.rs", b"// v1\n")]));
    db.set_submission_status(dice1, SubmissionStatus::Listed, "").unwrap();
    let chim1 = submit(&db, &mara, "Chimbrowser", "program", "0.1.3", 0, src(&[("Cargo.toml", b"[package]\nname=\"c\"\n")]));
    db.set_submission_status(chim1, SubmissionStatus::Listed, "").unwrap();

    // New versions: a skin (approved), an add-on (approved), an add-on asking for more
    // (held), a program (held), a new plugin (held), one that doesn't build (rejected), one
    // Claude rejects.
    let skin2 = submit(&db, &mara, "Sunset", "skin", "1.1", skin1, src(&[("skin.json", &skin_json("1.1", "#ff9a3d"))]));
    let dice2 = submit(&db, &mara, "Dice", "addon", "1.1.0", dice1, src(&[("Cargo.toml", CARGO_V1.replace("1.0.0", "1.1.0").as_bytes()), ("src/lib.rs", b"// v1\n// rolls faster\n")]));
    let greedy = submit(&db, &mara, "Dice", "addon", "1.2.0", dice2, src(&[("Cargo.toml", CARGO_V1.replace("1.0.0", "1.2.0").replace("\"panel\"]", "\"panel\", \"storage\"]").as_bytes()), ("src/lib.rs", b"// v3\n")]));
    let chim2 = submit(&db, &mara, "Chimbrowser", "program", "0.1.4", chim1, src(&[("Cargo.toml", b"[package]\nname=\"c\"\nversion=\"0.1.4\"\n")]));
    let fresh = submit(&db, &mara, "Coins", "addon", "1.0.0", 0, src(&[("Cargo.toml", CARGO_V1.as_bytes())]));
    let broken = submit(&db, &mara, "Dice", "addon", "1.3.0", dice1, src(&[("Cargo.toml", CARGO_V1.replace("1.0.0", "1.3.0").as_bytes()), ("src/lib.rs", b"compile_error!(\"x\");\n")]));
    let shady = submit(&db, &mara, "Sunset", "skin", "1.2", skin1, src(&[("skin.json", &skin_json("1.2", "#123456"))]));
    let _ = fresh;

    let claude = FakeClaude { answer: RefCell::new(vec!["approve", "approve", "reject"]), seen: RefCell::new(vec![]) };
    let mut k = Keeper::new(cfg.clone(), &claude, &FakeBuild).unwrap();
    k.pass().unwrap();

    assert_eq!(status(&db, skin2).0, SubmissionStatus::Listed, "{:?}", status(&db, skin2));
    assert!(status(&db, skin2).1.contains("Listed by the Pyr Library Keeper"));
    assert_eq!(status(&db, dice2).0, SubmissionStatus::Listed);
    let (s, note) = status(&db, greedy);
    assert_eq!(s, SubmissionStatus::New);
    assert!(note.contains("new permission"), "{note}");
    let (s, note) = status(&db, chim2);
    assert_eq!(s, SubmissionStatus::New);
    assert!(note.contains("programs"), "{note}");
    assert_eq!(status(&db, broken).0, SubmissionStatus::Rejected);
    assert!(status(&db, broken).1.contains("didn't build"));
    assert_eq!(status(&db, shady).0, SubmissionStatus::Rejected);
    assert_eq!(status(&db, shady).1, "Verdict: reject.");
    // Claude saw what changed (the diff), not just the new files.
    let seen = claude.seen.borrow();
    assert!(seen[0].contains("Sunset 1.0→1.1") && seen[0].contains("-  \"version\": \"1.0\"") , "{}", seen[0]);
    assert!(seen[1].contains("+// rolls faster"), "{}", seen[1]);

    // The list on the website: signed by the Keeper, opened as Pyr opens it.
    let text = std::fs::read_to_string(cfg.web_library.join("index3.json")).unwrap();
    let lib = library::open(&text, &release.user_id()).unwrap();
    assert_eq!(lib.find_skin("sunset").unwrap().version, "1.1");
    let dice = lib.find("dice").unwrap();
    assert_eq!(dice.version, "1.1.0");
    assert!(dice.review.contains("Better colors"));
    assert_eq!(lib.find("chimbrowser").unwrap().version, "0.1.3", "the program stays as it was, endorsed");
    // Its files are where the list says, with the hashes it gives.
    for f in lib.find_skin("sunset").unwrap().files.iter().chain(dice.wasm.iter()) {
        let bytes = std::fs::read(cfg.web_library.join(&f.url)).unwrap();
        assert_eq!(pyr_proto::release::sha256_hex(&bytes), f.sha256);
    }
    // Held ones aren't looked at again (until released); nothing else is waiting.
    let claude2 = FakeClaude { answer: RefCell::new(vec![]), seen: RefCell::new(vec![]) };
    let mut k2 = Keeper::new(cfg.clone(), &claude2, &FakeBuild).unwrap();
    assert_eq!(k2.pass().unwrap(), 0);

    // Taken off the list (by its name, from outside, as `pyr-keeper unlist` does while the
    // Keeper runs): gone from the website's list, and the running Keeper doesn't put it back.
    let mut outside = Keeper::new(cfg.clone(), &claude2, &FakeBuild).unwrap();
    assert!(outside.unlist("Nothing Like It").is_err());
    assert_eq!(outside.unlist("dice").unwrap(), "Dice");
    let text = std::fs::read_to_string(cfg.web_library.join("index3.json")).unwrap();
    let lib = library::open(&text, &release.user_id()).unwrap();
    assert!(lib.find("dice").is_none());
    assert!(lib.find("chimbrowser").is_some() && lib.find_skin("sunset").is_some(), "the rest stay");
    // A new version of it, sent in after: left for a person, not listed again.
    let dice3 = submit(&db, &mara, "Dice", "addon", "1.4.0", dice2, src(&[("Cargo.toml", CARGO_V1.replace("1.0.0", "1.4.0").as_bytes()), ("src/lib.rs", b"// v1\n// rolls faster\n// and louder\n")]));
    assert_eq!(k2.pass().unwrap(), 1);
    let (s, note) = status(&db, dice3);
    assert_eq!(s, SubmissionStatus::New, "{note}");
    let text = std::fs::read_to_string(cfg.web_library.join("index3.json")).unwrap();
    assert!(library::open(&text, &release.user_id()).unwrap().find("dice").is_none());
    // A skin by its id, too.
    assert_eq!(outside.unlist("skin:sunset").unwrap(), "Sunset");
    let _ = std::fs::remove_dir_all(&dir);
}

struct BrokeClaude;
impl Reviewer for BrokeClaude {
    fn review(&self, _: &Request) -> Result<Verdict> {
        anyhow::bail!("the Claude API said 400 Bad Request: Your credit balance is too low to access the Anthropic API.")
    }
}

/// Out of Claude API credits: nothing is decided (nothing goes up unchecked), and the owner
/// hears of it once, in the server's bug reports; working again, a later run-out is said again.
#[test]
fn running_out_of_credits_is_said_once_in_the_bug_reports() {
    let dir = std::env::temp_dir().join(format!("pyr-keeper-credits-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let release = Identity::generate();
    let (db, cfg) = setup(&dir, &release);
    let mara = Identity::generate().user_id();
    let skin1 = submit(&db, &mara, "Sunset", "skin", "1.0", 0, src(&[("skin.json", &skin_json("1.0", "#ff7a3d"))]));
    db.set_submission_status(skin1, SubmissionStatus::Listed, "").unwrap();
    let skin2 = submit(&db, &mara, "Sunset", "skin", "1.1", skin1, src(&[("skin.json", &skin_json("1.1", "#ff9a3d"))]));
    assert_eq!(db.new_bug_count(), 0);
    let mut k = Keeper::new(cfg.clone(), &BrokeClaude, &FakeBuild).unwrap();
    k.pass().unwrap();
    k.pass().unwrap();
    assert_eq!(status(&db, skin2).0, SubmissionStatus::New, "waits");
    assert_eq!(db.new_bug_count(), 1, "said once, not every minute");
    // Credits again: it's reviewed, and the next run-out is said again.
    let claude = FakeClaude { answer: RefCell::new(vec!["approve"]), seen: RefCell::new(vec![]) };
    let mut k = Keeper::new(cfg.clone(), &claude, &FakeBuild).unwrap();
    k.pass().unwrap();
    assert_eq!(status(&db, skin2).0, SubmissionStatus::Listed);
    let skin3 = submit(&db, &mara, "Sunset", "skin", "1.2", skin1, src(&[("skin.json", &skin_json("1.2", "#ffaa3d"))]));
    let mut k = Keeper::new(cfg, &BrokeClaude, &FakeBuild).unwrap();
    k.pass().unwrap();
    assert_eq!(status(&db, skin3).0, SubmissionStatus::New);
    assert_eq!(db.new_bug_count(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A skin's new version that brings a mouse pointer (0.16.27) goes up by itself as any other does, for the Pyrs
/// that know pointers; and its next one without, for all of them again. (The Keeper of 0.16.4, which every release
/// till then put up again, turned one down: "cursors" was nothing it knew.) The version older Pyrs can wear stays there for
/// them meanwhile: with none, they took the skin off whoever wore it.
#[test]
fn a_skins_mouse_pointer_goes_up_for_the_pyrs_that_know_it() {
    let dir = std::env::temp_dir().join(format!("pyr-keeper-pointer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let release = Identity::generate();
    let (db, cfg) = setup(&dir, &release);
    let web = cfg.web_library.clone();
    std::fs::create_dir_all(web.join("files/sunset/1.0")).unwrap();
    std::fs::write(web.join("files/sunset/1.0/skin.json"), skin_json("1.0", "#ff7a3d")).unwrap();
    let mara = Identity::generate().user_id();
    let skin1 = submit(&db, &mara, "Sunset", "skin", "1.0", 0, src(&[("skin.json", &skin_json("1.0", "#ff7a3d"))]));
    db.set_submission_status(skin1, SubmissionStatus::Listed, "").unwrap();
    let mut with: serde_json::Value = serde_json::from_slice(&skin_json("1.1", "#ff7a3d")).unwrap();
    with["cursors"] = serde_json::json!({ "size": 32, "normal": { "file": "cursors/normal.png", "at": [4, 2] } });
    let picture = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skins/pixel-cursors/cursors/normal.png")).unwrap();
    let pointed = submit(&db, &mara, "Sunset", "skin", "1.1", skin1, src(&[("skin.json", &serde_json::to_vec(&with).unwrap()), ("cursors/normal.png", &picture)]));
    let claude = FakeClaude { answer: RefCell::new(vec!["approve", "approve"]), seen: RefCell::new(vec![]) };
    let mut k = Keeper::new(cfg, &claude, &FakeBuild).unwrap();
    let listed = |lib: &str| {
        let list = std::fs::read_to_string(web.join(lib)).unwrap();
        library::open(&list, &release.user_id()).unwrap().find_skin("sunset").unwrap().clone()
    };
    k.pass().unwrap();
    assert_eq!(status(&db, pointed).0, SubmissionStatus::Listed, "{:?}", status(&db, pointed));
    assert!(claude.seen.borrow()[0].contains("images:1"), "its picture's looked at");
    let up = listed("index3.json");
    assert_eq!((up.version.as_str(), up.needs.as_str(), up.files.len()), ("1.1", "0.16.27", 2));
    // What a Pyr of `version` has of it (as every one since 0.8.1 reads the list: the first of a name that fits it).
    let seen = |version: &str| -> Vec<String> {
        let signed: library::Signed = serde_json::from_str(&std::fs::read_to_string(web.join("index3.json")).unwrap()).unwrap();
        let mut lib: library::Library = serde_json::from_str(&signed.index).unwrap();
        lib.skins.retain(|s| s.check().is_ok() && s.fits(version));
        let mut ids = std::collections::HashSet::new();
        lib.skins.retain(|s| ids.insert(s.id.clone()));
        for f in lib.skins.iter().flat_map(|s| &s.files) {
            assert!(web.join(&f.url).exists(), "{} is still there to install", f.url);
        }
        lib.skins.iter().map(|s| format!("{} {}", s.id, s.version)).collect()
    };
    assert_eq!((seen("0.16.28"), seen("0.16.27")), (vec!["sunset 1.1".to_string()], vec!["sunset 1.1".to_string()]));
    assert_eq!((seen("0.16.26"), seen("0.13.28")), (vec!["sunset 1.0".to_string()], vec!["sunset 1.0".to_string()]), "older ones keep the one they can wear");
    // Whoever passes the list on has both: a Keeper that's lost what it knew, starting from what's up, and one it's taken
    // into whole (as `library endorse` signs it).
    let whole = library::open_whole(&std::fs::read_to_string(web.join("index3.json")).unwrap(), &release.user_id()).unwrap();
    let both = |lib: &library::Library| lib.skins.iter().map(|s| format!("{} {}", s.id, s.version)).collect::<Vec<_>>();
    assert_eq!(both(&whole), ["sunset 1.1", "sunset 1.0"]);
    std::fs::remove_file(k.cfg.state_dir.join("state.json")).unwrap();
    let again = Keeper::new(k.cfg.clone(), &claude, &FakeBuild).unwrap();
    assert_eq!(both(&again.state.library), ["sunset 1.1", "sunset 1.0"]);
    let mut taken = pyr_keeper::State::default();
    pyr_keeper::keeper::merge(&mut taken, whole);
    assert_eq!(both(&taken.library), ["sunset 1.1", "sunset 1.0"]);
    let plain = submit(&db, &mara, "Sunset", "skin", "1.2", skin1, src(&[("skin.json", &skin_json("1.2", "#ff9a3d"))]));
    k.pass().unwrap();
    assert_eq!(status(&db, plain).0, SubmissionStatus::Listed, "{:?}", status(&db, plain));
    let up = listed("index3.json");
    assert_eq!((up.version.as_str(), up.needs.as_str(), up.files.len()), ("1.2", "", 1));
    assert_eq!((seen("0.16.28"), seen("0.16.26")), (vec!["sunset 1.2".to_string()], vec!["sunset 1.2".to_string()]), "one for all of them again");
    // Taken off the list, there's nothing of it for anyone.
    k.pass().unwrap();
    k.unlist("sunset").unwrap();
    assert!(seen("0.16.28").is_empty() && seen("0.16.26").is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Lists Firelit Games signs are taken in with what's up, as 0.13.28's Keeper does (run side
/// by side): what they add and newer versions (0.13.7: plugins added since the Keeper was set
/// up, Dominó Cubano and Torch & Conquer, were missing), never what was taken off, nor a
/// program Pyr does itself (0.13.25: Dominó Cubano's stayed after Pyr dealt it).
#[test]
fn lists_taken_in_keep_what_is_up_and_leave_out_what_was_taken_off() {
    let dir = std::env::temp_dir().join(format!("pyr-keeper-merge-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let release = Identity::generate();
    let (_db, cfg) = setup(&dir, &release);
    let claude = FakeClaude { answer: RefCell::new(vec![]), seen: RefCell::new(vec![]) };
    let program = |id: &str, version: &str| {
        let mut e: Entry = serde_json::from_value(serde_json::json!({
            "id": id, "name": id, "kind": "program", "version": version, "summary": "a game", "run": format!("{id}.exe"),
            "windows": [{"path": format!("{id}.exe"), "url": format!("files/{id}/{version}/{id}.exe"), "sha256": pyr_proto::release::sha256_hex(b"MZ"), "size": 2}],
        }))
        .unwrap();
        e.endorsement = library::endorse(&release, &e);
        e
    };
    let signed = |plugins: Vec<Entry>| serde_json::to_string(&library::sign(&release, &Library { issued: 200, expires: i64::MAX / 2, plugins, ..Default::default() })).unwrap();
    let listed = || -> Vec<String> {
        let text = std::fs::read_to_string(cfg.web_library.join("index3.json")).unwrap();
        library::open(&text, &release.user_id()).unwrap().plugins.iter().map(|p| format!("{}@{}", p.id, p.version)).collect()
    };
    let mut k = Keeper::new(cfg.clone(), &claude, &FakeBuild).unwrap();
    k.import(&signed(vec![program("torch-conquer", "0.4.1"), program("domino-cubano", "0.1.1"), program("pyropoly", "0.1.0")])).unwrap();
    assert_eq!(listed(), ["chimbrowser@0.1.3", "dice@1.0.0", "torch-conquer@0.4.1", "pyropoly@0.1.0"], "added to what's up; never Dominó");
    assert_eq!(k.unlist("pyropoly").unwrap(), "pyropoly");
    k.import(&signed(vec![program("torch-conquer", "0.4.2"), program("pyropoly", "0.1.1"), program("domino-cubano", "0.1.2")])).unwrap();
    assert_eq!(listed(), ["chimbrowser@0.1.3", "dice@1.0.0", "torch-conquer@0.4.2"], "a newer version in its place; what was taken off stays off");
    k.import(&signed(vec![program("torch-conquer", "0.4.1")])).unwrap();
    assert_eq!(listed(), ["chimbrowser@0.1.3", "dice@1.0.0", "torch-conquer@0.4.2"], "never an older one");
    // (0.17.1) The same version with the same files, described anew: its words are taken, and it isn't new for that. With another file in it, nothing of it is.
    let was = k.state.library.find("torch-conquer").cloned().unwrap();
    k.import(&signed(vec![Entry { summary: "Set the world on fire.".into(), description: "All of it.".into(), updated: 999, ..program("torch-conquer", "0.4.2") }])).unwrap();
    assert_eq!(k.state.library.find("torch-conquer"), Some(&Entry { summary: "Set the world on fire.".into(), description: "All of it.".into(), ..was }));
    assert_eq!(listed(), ["chimbrowser@0.1.3", "dice@1.0.0", "torch-conquer@0.4.2"], "it's still endorsed");
    let mut other = Entry { summary: "Another.".into(), ..program("torch-conquer", "0.4.2") };
    other.windows[0].sha256 = pyr_proto::release::sha256_hex(b"another program");
    other.endorsement = library::endorse(&release, &other);
    k.import(&signed(vec![other])).unwrap();
    assert_eq!(k.state.library.find("torch-conquer").unwrap().summary, "Set the world on fire.");
    // Kept as 0.13.28 keeps it; a list kept with Dominó in it (from before) loses it when it's
    // next put up.
    let state: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(cfg.state_dir.join("state.json")).unwrap()).unwrap();
    assert_eq!(state["unlisted"], serde_json::json!(["pyropoly"]));
    let mut st: pyr_keeper::State = serde_json::from_value(state).unwrap();
    st.library.plugins.push(program("domino-cubano", "0.1.1"));
    std::fs::write(cfg.state_dir.join("state.json"), serde_json::to_string(&st).unwrap()).unwrap();
    let mut k = Keeper::new(cfg.clone(), &claude, &FakeBuild).unwrap();
    k.publish().unwrap();
    assert!(k.state.library.find("domino-cubano").is_none() && !listed().iter().any(|p| p.starts_with("domino")));
    let _ = std::fs::remove_dir_all(&dir);
}

/// With the new release key set up (the rebuild's: the one before was lost), the Keeper puts up
/// two lists: `index3.json` as 0.13.28 and older Pyrs believe it (programs as the key before
/// endorsed them), and `index4.json` for rebuilt Pyrs (programs as the new key endorses them);
/// add-ons and skins in both, and what's taken off goes from both.
#[test]
fn with_the_new_release_key_both_lists_go_up() {
    let dir = std::env::temp_dir().join(format!("pyr-keeper-key2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let release = Identity::generate();
    let (_db, mut cfg) = setup(&dir, &release);
    let release2 = Identity::generate();
    let keeper = Keeper::load_key(&cfg.key_file).unwrap().user_id();
    std::fs::write(dir.join("cert2.json"), serde_json::to_string(&library::certify(&release2, &keeper, i64::MAX / 4)).unwrap()).unwrap();
    cfg.release_key2 = release2.user_id();
    cfg.cert2_file = Some(dir.join("cert2.json"));
    let claude = FakeClaude { answer: RefCell::new(vec![]), seen: RefCell::new(vec![]) };
    let program = |id: &str, version: &str, key: &Identity| {
        let mut e: Entry = serde_json::from_value(serde_json::json!({
            "id": id, "name": id, "kind": "program", "version": version, "summary": "a game", "run": format!("{id}.exe"),
            "windows": [{"path": format!("{id}.exe"), "url": format!("files/{id}/{version}/{id}.exe"), "sha256": pyr_proto::release::sha256_hex(b"MZ"), "size": 2}],
        }))
        .unwrap();
        e.endorsement = library::endorse(key, &e);
        e
    };
    let list = |file: &str, key: &str| -> Vec<String> {
        let text = std::fs::read_to_string(cfg.web_library.join(file)).unwrap();
        let lib = library::open(&text, key).unwrap();
        lib.plugins.iter().map(|p| format!("{}@{}", p.id, p.version)).chain(lib.skins.iter().map(|s| format!("skin:{}", s.id))).collect()
    };
    let mut k = Keeper::new(cfg.clone(), &claude, &FakeBuild).unwrap();
    // The new key's list for the release: Chimbrowser endorsed again, and a new game.
    let lib = Library { issued: 300, expires: i64::MAX / 2, plugins: vec![program("chimbrowser", "0.1.3", &release2), program("torch-conquer", "0.4.1", &release2)], ..Default::default() };
    k.import(&serde_json::to_string(&library::sign(&release2, &lib)).unwrap()).unwrap();
    assert_eq!(list("index3.json", &release.user_id()), ["chimbrowser@0.1.3", "dice@1.0.0", "skin:sunset"], "as 0.13.28 believes it");
    assert_eq!(list("index4.json", &release2.user_id()), ["dice@1.0.0", "chimbrowser@0.1.3", "torch-conquer@0.4.1", "skin:sunset"]);
    let four: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(cfg.web_library.join("index4.json")).unwrap()).unwrap();
    let four = library::open(&four.to_string(), &release2.user_id()).unwrap();
    assert!(library::endorsed(four.find("chimbrowser").unwrap(), &release2.user_id()), "endorsed with the new key");
    // Taken off: from both.
    assert_eq!(k.unlist("dice").unwrap(), "Dice");
    assert_eq!(list("index3.json", &release.user_id()), ["chimbrowser@0.1.3", "skin:sunset"]);
    assert_eq!(list("index4.json", &release2.user_id()), ["chimbrowser@0.1.3", "torch-conquer@0.4.1", "skin:sunset"]);
    // 0.13.28's Keeper's state reads as it was (the new list beside it).
    let state: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(cfg.state_dir.join("state.json")).unwrap()).unwrap();
    assert!(state["library"]["plugins"].is_array() && state["library2"]["plugins"].is_array() && state["unlisted"] == serde_json::json!(["dice"]));
    // The key before's certificate run out (it can't be renewed): its list stays as it last
    // went up, and the new key's goes on.
    let three = std::fs::read_to_string(cfg.web_library.join("index3.json")).unwrap();
    k.cert.not_after = 1;
    k.unlist("torch-conquer").unwrap();
    assert_eq!(std::fs::read_to_string(cfg.web_library.join("index3.json")).unwrap(), three);
    assert_eq!(list("index4.json", &release2.user_id()), ["chimbrowser@0.1.3", "skin:sunset"]);
    let _ = std::fs::remove_dir_all(&dir);
}

fn polls(version: &str, uses: &str, more: &str) -> Vec<SourceFile> {
    let m = format!(r#"{{"name":"Polls","version":"{version}","summary":"Ask, and everyone votes.","author":"Mara","uses":[{uses}]}}"#);
    src(&[("plugin.json", m.as_bytes()), ("main.js", format!("pyr.command('poll', 'Asks', () => 'hi')\n{more}").as_bytes())])
}

/// What's made in Pyr's Studio (0.17.0): a first version waits for a person, and goes up as soon as they've said yes to it in
/// Pyr (there's nothing to build); new versions are looked at as an add-on's are, and one that wants to use more waits again.
#[test]
fn whats_made_in_the_studio_goes_up_once_its_approved() {
    let dir = std::env::temp_dir().join(format!("pyr-keeper-made-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let release = Identity::generate();
    let (db, cfg) = setup(&dir, &release);
    let web = cfg.web_library.clone();
    let (mara, eve) = (Identity::generate().user_id(), Identity::generate().user_id());
    let first = submit(&db, &mara, "Polls", "plugin", "1.0", 0, polls("1.0", r#""commands""#, ""));
    let claude = FakeClaude { answer: RefCell::new(vec!["approve", "reject"]), seen: RefCell::new(vec![]) };
    let mut k = Keeper::new(cfg.clone(), &claude, &FakeBuild).unwrap();
    assert_eq!(k.pass().unwrap(), 0, "nobody's looked at it yet");
    assert_eq!(status(&db, first).0, SubmissionStatus::New);
    db.set_submission_status(first, SubmissionStatus::Approved, "Nice.").unwrap();
    assert_eq!(k.pass().unwrap(), 1);
    assert_eq!(status(&db, first).0, SubmissionStatus::Listed, "{:?}", status(&db, first));
    let list = || library::open(&std::fs::read_to_string(web.join("index3.json")).unwrap(), &release.user_id()).unwrap();
    let up = list().find_made("polls").cloned().unwrap();
    assert_eq!((up.name(), up.version(), up.manifest.author.as_str(), up.files.len()), ("Polls", "1.0", "Mara", 2));
    for f in &up.files {
        assert_eq!(pyr_proto::release::sha256_hex(&std::fs::read(web.join(&f.url)).unwrap()), f.sha256);
    }
    assert!(list().find("chimbrowser").is_some() && list().find_skin("sunset").is_some(), "the rest are there");
    // Its next version is looked at by Claude, and goes up by itself; one that isn't right doesn't.
    let next = submit(&db, &mara, "Polls", "plugin", "1.1", first, polls("1.1", r#""commands""#, "// quicker\n"));
    let bad = submit(&db, &mara, "Polls", "plugin", "1.2", next, polls("1.2", r#""commands""#, "// trouble\n"));
    let more = submit(&db, &mara, "Polls", "plugin", "1.3", next, polls("1.3", r#""commands","messages""#, ""));
    k.pass().unwrap();
    assert_eq!(status(&db, next).0, SubmissionStatus::Listed, "{:?}", status(&db, next));
    assert_eq!(list().find_made("polls").unwrap().version(), "1.1");
    assert!(claude.seen.borrow()[0].contains("+// quicker"), "{}", claude.seen.borrow()[0]);
    assert_eq!(status(&db, bad).0, SubmissionStatus::Rejected);
    let (s, note) = status(&db, more);
    assert!(s == SubmissionStatus::New && note.contains("wants to use more") && note.contains("Read the messages"), "{note}");
    // It went up, and the Keeper stopped before it had said so: it's said the next time, and nobody's asked about it again. (Its maker read "sent back" of what was live.)
    db.set_submission_status(next, SubmissionStatus::New, "").unwrap();
    k.pass().unwrap();
    assert_eq!((status(&db, next), claude.seen.borrow().len()), ((SubmissionStatus::Listed, "It's in the Pyr Library.".to_string()), 2));
    // A person says yes to that one: it goes up, whatever it uses.
    db.set_submission_status(more, SubmissionStatus::Approved, "").unwrap();
    k.pass().unwrap();
    assert_eq!((status(&db, more).0, list().find_made("polls").unwrap().version()), (SubmissionStatus::Listed, "1.3"), "{:?}", status(&db, more));
    // Somebody else's under the same name isn't put up, approved or not; under one of its own, it is.
    let same = submit(&db, &eve, "Polls", "plugin", "9.0", 0, polls("9.0", r#""commands""#, ""));
    let app = src(&[("app.json", br#"{"name":"Chimbrowser!","version":"1.0","uses":[]}"#), ("index.html", b"<p>hi")]);
    let other = submit(&db, &eve, "Chimbrowser!", "app", "1.0", 0, app);
    for id in [same, other] {
        db.set_submission_status(id, SubmissionStatus::Approved, "").unwrap();
    }
    k.pass().unwrap();
    let (s, note) = status(&db, same);
    assert!(s == SubmissionStatus::Approved && note.contains("one called Polls already"), "{note}");
    assert_eq!(status(&db, other).0, SubmissionStatus::Listed);
    let ids: Vec<String> = list().made.iter().map(|m| m.id.clone()).collect();
    assert_eq!(ids, ["polls", "chimbrowser-2"], "an id of its own, whatever its name's like");
    // Taken off, it's gone, and stays gone.
    assert_eq!(k.unlist("polls").unwrap(), "Polls");
    k.pass().unwrap();
    assert!(list().find_made("polls").is_none() && list().find_made("chimbrowser-2").is_some());
    // The other one of its name had been said no to for that: it isn't tried over and over, and said yes to again, it goes up.
    assert_eq!((k.pass().unwrap(), status(&db, same).0), (0, SubmissionStatus::Approved));
    db.set_submission_status(same, SubmissionStatus::Approved, "The name's free now.").unwrap();
    k.pass().unwrap();
    assert_eq!((status(&db, same).0, list().find_made("polls-2").map(|m| m.version().to_string())), (SubmissionStatus::Listed, Some("9.0".into())), "{:?}", status(&db, same));
    let _ = std::fs::remove_dir_all(&dir);
}

/// One that Claude gives no verdict on is asked about a few times, and then it's a person's: not every minute for as long as there's anything left to pay with. The line down, or the
/// API busy, is nothing it can help, and it waits for that as long as it takes.
#[test]
fn one_without_a_verdict_is_left_for_a_person() {
    struct Mute(RefCell<u32>, bool);
    impl Reviewer for Mute {
        fn review(&self, _: &Request) -> Result<Verdict> {
            *self.0.borrow_mut() += 1;
            if self.1 { Err(NoVerdict("Claude ran out of room before its verdict".into()).into()) } else { anyhow::bail!("the Claude API said 529: Overloaded") }
        }
    }
    let dir = std::env::temp_dir().join(format!("pyr-keeper-mute-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let release = Identity::generate();
    let (db, cfg) = setup(&dir, &release);
    let mara = Identity::generate().user_id();
    let first = submit(&db, &mara, "Polls", "plugin", "1.0", 0, polls("1.0", r#""commands""#, ""));
    db.set_submission_status(first, SubmissionStatus::Approved, "").unwrap();
    let busy = Mute(RefCell::new(0), false);
    let mut k = Keeper::new(cfg.clone(), &busy, &FakeBuild).unwrap();
    k.pass().unwrap();
    let next = submit(&db, &mara, "Polls", "plugin", "1.1", first, polls("1.1", r#""commands""#, "// more"));
    for _ in 0..6 {
        k.pass().unwrap();
    }
    assert_eq!((status(&db, next), *busy.0.borrow()), ((SubmissionStatus::New, String::new()), 6), "it waits for that to be over");
    let mute = Mute(RefCell::new(0), true);
    let mut k = Keeper::new(cfg.clone(), &mute, &FakeBuild).unwrap();
    for _ in 0..6 {
        k.pass().unwrap();
    }
    let (s, note) = status(&db, next);
    assert!(s == SubmissionStatus::New && note.contains("Waiting for Firelit Games") && note.contains("ran out of room"), "{note}");
    assert_eq!(*mute.0.borrow(), 3);
    // They say yes to it, and it goes up.
    db.set_submission_status(next, SubmissionStatus::Approved, "").unwrap();
    k.pass().unwrap();
    assert_eq!((status(&db, next).0, *mute.0.borrow()), (SubmissionStatus::Listed, 3), "{:?}", status(&db, next));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A skin's picture is Claude's to look at whatever it's called in there, as Pyr shows it whatever it's called; and one that brings another font is a person's to try on first.
#[test]
fn a_skins_picture_is_seen_whatever_its_called() {
    let dir = std::env::temp_dir().join(format!("pyr-keeper-seen-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let release = Identity::generate();
    let (db, cfg) = setup(&dir, &release);
    let mara = Identity::generate().user_id();
    let first = submit(&db, &mara, "Sunset", "skin", "1.0", 0, src(&[("skin.json", &skin_json("1.0", "#ff7a3d"))]));
    db.set_submission_status(first, SubmissionStatus::Listed, "").unwrap();
    let with = |version: &str, font: bool| {
        let mut v: serde_json::Value = serde_json::from_slice(&skin_json(version, "#ff7a3d")).unwrap();
        v["background"] = serde_json::json!({ "file": "bg.dat", "show": 0.3, "under": "chat" });
        if font {
            v["fonts"] = serde_json::json!({ "body": "Anton.ttf" });
        }
        serde_json::to_vec_pretty(&v).unwrap()
    };
    let of = |path: &str| std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path)).unwrap();
    let (picture, font) = (of("skins/pixel-cursors/cursors/normal.png"), of("crates/app/assets/fonts/display/Anton-Regular.ttf"));
    let claude = FakeClaude { answer: RefCell::new(vec!["approve", "approve"]), seen: RefCell::new(vec![]) };
    let mut k = Keeper::new(cfg.clone(), &claude, &FakeBuild).unwrap();
    let one = submit(&db, &mara, "Sunset", "skin", "1.1", first, src(&[("skin.json", &with("1.1", false)), ("bg.dat", &picture)]));
    k.pass().unwrap();
    assert_eq!((status(&db, one).0, claude.seen.borrow().len()), (SubmissionStatus::Listed, 1), "{:?}", status(&db, one));
    assert!(claude.seen.borrow()[0].starts_with("Sunset 1.0→1.1 images:1\n"), "{:?}", claude.seen.borrow());
    let two = submit(&db, &mara, "Sunset", "skin", "1.2", one, src(&[("skin.json", &with("1.2", true)), ("bg.dat", &picture), ("Anton.ttf", &font)]));
    k.pass().unwrap();
    let (s, note) = status(&db, two);
    assert!(s == SubmissionStatus::New && note.contains("another font (Anton.ttf)") && claude.seen.borrow().len() == 1, "{s:?} {note}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// It takes Claude minutes to read a big one, and what a person says of it meanwhile is what counts: it isn't put up over their no, nor turned down over their yes.
#[test]
fn what_a_person_says_meanwhile_is_what_counts() {
    struct Slow(PathBuf, RefCell<Vec<(SubmissionStatus, &'static str)>>, RefCell<i64>);
    impl Reviewer for Slow {
        fn review(&self, _: &Request) -> Result<Verdict> {
            let (theirs, claudes) = self.1.borrow_mut().remove(0);
            Db::open(&self.0).unwrap().set_submission_status(*self.2.borrow(), theirs, "By hand.").unwrap();
            Ok(Verdict { decision: claudes.into(), reasons: vec![], note_to_author: format!("Verdict: {claudes}."), whats_new: "More".into() })
        }
    }
    let dir = std::env::temp_dir().join(format!("pyr-keeper-slow-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let release = Identity::generate();
    let (db, cfg) = setup(&dir, &release);
    let web = cfg.web_library.clone();
    let up = || library::open(&std::fs::read_to_string(web.join("index3.json")).unwrap(), &release.user_id()).unwrap().find_made("polls").unwrap().version().to_string();
    let mara = Identity::generate().user_id();
    let first = submit(&db, &mara, "Polls", "plugin", "1.0", 0, polls("1.0", r#""commands""#, ""));
    db.set_submission_status(first, SubmissionStatus::Approved, "").unwrap();
    let slow = Slow(cfg.guild_db.clone(), RefCell::new(vec![(SubmissionStatus::Rejected, "approve"), (SubmissionStatus::Approved, "reject")]), RefCell::new(0));
    let mut k = Keeper::new(cfg.clone(), &slow, &FakeBuild).unwrap();
    k.pass().unwrap();
    let no = submit(&db, &mara, "Polls", "plugin", "1.1", first, polls("1.1", r#""commands""#, "// more"));
    *slow.2.borrow_mut() = no;
    k.pass().unwrap();
    assert_eq!((status(&db, no), up()), ((SubmissionStatus::Rejected, "By hand.".to_string()), "1.0".to_string()));
    let yes = submit(&db, &mara, "Polls", "plugin", "1.2", first, polls("1.2", r#""commands""#, "// and more"));
    *slow.2.borrow_mut() = yes;
    k.pass().unwrap();
    assert_eq!((status(&db, yes), up()), ((SubmissionStatus::Approved, "By hand.".to_string()), "1.0".to_string()));
    k.pass().unwrap();
    assert_eq!((status(&db, yes).0, up()), (SubmissionStatus::Listed, "1.2".to_string()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// What stops one from going up that has nothing to do with it (a full disk, a folder that can't be written to) is gone by
/// another time: it's tried again at every pass, its sender told nothing of it, and it's up once it can be.
#[test]
fn one_that_couldnt_be_put_up_yet_is_tried_again() {
    let dir = std::env::temp_dir().join(format!("pyr-keeper-again-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let release = Identity::generate();
    let (db, cfg) = setup(&dir, &release);
    let web = cfg.web_library.clone();
    let mara = Identity::generate().user_id();
    let claude = FakeClaude { answer: RefCell::new(vec![]), seen: RefCell::new(vec![]) };
    let mut k = Keeper::new(cfg.clone(), &claude, &FakeBuild).unwrap();
    let dice = |v: &str| src(&[("plugin.json", format!(r#"{{"name":"Coin","version":"{v}","summary":"Heads or tails.","uses":["commands"]}}"#).as_bytes()), ("main.js", b"pyr.command('coin', 'Flips one', () => 'Heads')")]);
    let polls = submit(&db, &mara, "Polls", "plugin", "1.0", 0, polls("1.0", r#""commands""#, ""));
    let coin = submit(&db, &mara, "Coin", "plugin", "1.0", 0, dice("1.0"));
    for id in [polls, coin] {
        db.set_submission_status(id, SubmissionStatus::Approved, "Nice.").unwrap();
    }
    // Where its files go there's something in the way.
    std::fs::create_dir_all(web.join("files")).unwrap();
    std::fs::write(web.join("files/polls"), b"in the way").unwrap();
    let list = || library::open(&std::fs::read_to_string(web.join("index3.json")).unwrap(), &release.user_id()).unwrap();
    for _ in 0..2 {
        k.pass().unwrap();
        assert_eq!(status(&db, polls), (SubmissionStatus::Approved, "Nice.".to_string()), "nothing's said of what isn't its fault");
        assert_eq!(status(&db, coin).0, SubmissionStatus::Listed, "the others aren't held up");
        assert_eq!(list().made.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["coin"]);
    }
    std::fs::remove_file(web.join("files/polls")).unwrap();
    assert_eq!(k.pass().unwrap(), 1);
    assert_eq!((status(&db, polls).0, list().find_made("polls").is_some()), (SubmissionStatus::Listed, true));
    // It's up, and the Keeper stopped before it had said so: it says so the next time.
    db.set_submission_status(polls, SubmissionStatus::Approved, "Nice.").unwrap();
    k.pass().unwrap();
    assert_eq!(status(&db, polls), (SubmissionStatus::Listed, "It's in the Pyr Library.".to_string()));
    assert_eq!(list().made.len(), 2);
    // An update it says yes to itself, and can't put up: it isn't in the list with whatever goes up after it in the same pass, and goes up once it can.
    // (Claude's asked about it once, however often it's tried: it was read again every minute, and paid for each time.)
    claude.answer.borrow_mut().extend(["approve"; 2]);
    let next = submit(&db, &mara, "Polls", "plugin", "1.1", polls, self::polls("1.1", r#""commands""#, "// more"));
    let after = submit(&db, &mara, "Coin", "plugin", "1.1", coin, dice("1.1"));
    std::fs::write(web.join("files/polls/1.1"), b"in the way").unwrap();
    k.pass().unwrap();
    let up = |id: &str| list().find_made(id).unwrap().version().to_string();
    assert_eq!((up("polls"), up("coin"), status(&db, next).0, status(&db, after).0), ("1.0".into(), "1.1".into(), SubmissionStatus::New, SubmissionStatus::Listed));
    // It isn't gone in ten minutes: the owner hears of it, once.
    let told = || db.new_bug_count();
    assert_eq!(told(), 0);
    for _ in 0..12 {
        k.pass().unwrap();
    }
    assert_eq!((status(&db, next).0, claude.seen.borrow().len(), told()), (SubmissionStatus::New, 2, 1));
    std::fs::remove_file(web.join("files/polls/1.1")).unwrap();
    k.pass().unwrap();
    assert_eq!((up("polls"), status(&db, next).0), ("1.1".into(), SubmissionStatus::Listed), "{:?}", status(&db, next));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The list is no longer than a Pyr reads (4 MB): what would make it so waits for a person, and nothing's asked about it. How long it is goes by the text that goes up, which
/// is half as much again as what's in it: measured by that, everybody's Library would have been empty a good while before the Keeper thought the list was full.
#[test]
fn the_list_stays_as_short_as_pyr_reads_it() {
    let dir = std::env::temp_dir().join(format!("pyr-keeper-long-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let release = Identity::generate();
    let (db, cfg) = setup(&dir, &release);
    let web = cfg.web_library.clone();
    let mara = Identity::generate().user_id();
    let claude = FakeClaude { answer: RefCell::new(vec![]), seen: RefCell::new(vec![]) };
    let mut k = Keeper::new(cfg.clone(), &claude, &FakeBuild).unwrap();
    let first = submit(&db, &mara, "Polls", "plugin", "1.0", 0, polls("1.0", r#""commands""#, ""));
    db.set_submission_status(first, SubmissionStatus::Approved, "").unwrap();
    k.pass().unwrap();
    assert_eq!(status(&db, first).0, SubmissionStatus::Listed);
    // As many more as make it too long, each of a few files: by what's in them they're well under it.
    let one = k.state.library.find_made("polls").unwrap().clone();
    let long = || std::fs::metadata(web.join("index3.json")).unwrap().len();
    let mut n = 0;
    while long() <= 4_000_000 {
        for _ in 0..if long() < 3_800_000 { 100 } else { 10 } {
            let files = (0..8).map(|i| file(&format!("files/other-{n}/1.0/part-{i}.js"), format!("{n} {i}").as_bytes())).collect();
            k.state.library.made.push(library::MadeEntry { id: format!("other-{n}"), files, ..one.clone() });
            n += 1;
        }
        k.publish().unwrap();
    }
    let (up, inside) = (long(), serde_json::to_string(&k.state.library).unwrap().len());
    assert!(up < 4 << 20 && inside < 3_000_000, "{up} {inside}");
    let next = submit(&db, &mara, "Polls", "plugin", "1.1", first, polls("1.1", r#""commands""#, "// more"));
    let another = submit(&db, &mara, "Coin", "plugin", "1.0", 0, src(&[("plugin.json", br#"{"name":"Coin","version":"1.0","uses":["commands"]}"#), ("main.js", b"pyr.command('coin', 'Flips one', () => 'Heads')")]));
    db.set_submission_status(another, SubmissionStatus::Approved, "").unwrap();
    k.pass().unwrap();
    for id in [next, another] {
        assert!(status(&db, id).1.contains("as long as it can be"), "{:?}", status(&db, id));
    }
    assert!(claude.seen.borrow().is_empty(), "nothing's asked, or paid for");
    // And whatever else made it longer than that, it doesn't go up.
    for _ in 0..2000 {
        k.state.library.made.push(one.clone());
    }
    assert!(k.publish().unwrap_err().to_string().contains("longer than Pyr reads") && long() == up);
    let _ = std::fs::remove_dir_all(&dir);
}

/// One that's left for a person is left for them, and paid for once, also while that can't be written down (a folder that's not to be written in, a disk with no room). And the
/// owner hears of it.
#[test]
fn whats_held_is_paid_for_once() {
    let dir = std::env::temp_dir().join(format!("pyr-keeper-held-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let release = Identity::generate();
    let (db, cfg) = setup(&dir, &release);
    let mara = Identity::generate().user_id();
    let first = submit(&db, &mara, "Polls", "plugin", "1.0", 0, polls("1.0", r#""commands""#, ""));
    db.set_submission_status(first, SubmissionStatus::Approved, "").unwrap();
    let claude = FakeClaude { answer: RefCell::new(vec!["hold", "approve"]), seen: RefCell::new(vec![]) };
    let mut k = Keeper::new(cfg.clone(), &claude, &FakeBuild).unwrap();
    k.pass().unwrap();
    let next = submit(&db, &mara, "Polls", "plugin", "1.1", first, polls("1.1", r#""commands""#, "// more"));
    let coin = |v: &str| src(&[("plugin.json", format!(r#"{{"name":"Coin","version":"{v}","uses":["commands"]}}"#).as_bytes()), ("main.js", b"pyr.command('coin', 'Flips one', () => 'Heads')")]);
    // Where its state is written there's something in the way.
    std::fs::create_dir(cfg.state_dir.join("state.tmp")).unwrap();
    for _ in 0..12 {
        k.pass().unwrap();
    }
    assert_eq!((claude.seen.borrow().len(), db.new_bug_count()), (1, 1));
    assert!(status(&db, next).1.contains("Waiting for Firelit Games"));
    std::fs::remove_dir(cfg.state_dir.join("state.tmp")).unwrap();
    for _ in 0..3 {
        k.pass().unwrap();
    }
    assert_eq!((claude.seen.borrow().len(), k.state.held.contains_key(&next)), (1, true));
    // It's over, so the next time it's told again.
    std::fs::create_dir(cfg.state_dir.join("state.tmp")).unwrap();
    let another = submit(&db, &mara, "Coin", "plugin", "1.0", 0, coin("1.0"));
    db.set_submission_status(another, SubmissionStatus::Approved, "").unwrap();
    for _ in 0..12 {
        k.pass().unwrap();
    }
    assert_eq!(db.new_bug_count(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// What the owner takes off the list, from outside, while Claude's reading a new version of it stays off.
#[test]
fn whats_taken_off_while_its_read_stays_off() {
    struct Slow(Config);
    impl Reviewer for Slow {
        fn review(&self, _: &Request) -> Result<Verdict> {
            struct Nobody;
            impl Reviewer for Nobody {
                fn review(&self, _: &Request) -> Result<Verdict> {
                    anyhow::bail!("nobody's asked")
                }
            }
            Keeper::new(self.0.clone(), &Nobody, &FakeBuild).unwrap().unlist("Polls").unwrap();
            Ok(Verdict { decision: "approve".into(), reasons: vec![], note_to_author: "Fine.".into(), whats_new: "More".into() })
        }
    }
    let dir = std::env::temp_dir().join(format!("pyr-keeper-off-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let release = Identity::generate();
    let (db, cfg) = setup(&dir, &release);
    let web = cfg.web_library.clone();
    let up = || library::open(&std::fs::read_to_string(web.join("index3.json")).unwrap(), &release.user_id()).unwrap().find_made("polls").is_some();
    let mara = Identity::generate().user_id();
    let first = submit(&db, &mara, "Polls", "plugin", "1.0", 0, polls("1.0", r#""commands""#, ""));
    db.set_submission_status(first, SubmissionStatus::Approved, "").unwrap();
    let slow = Slow(cfg.clone());
    let mut k = Keeper::new(cfg.clone(), &slow, &FakeBuild).unwrap();
    k.pass().unwrap();
    assert!(up());
    let next = submit(&db, &mara, "Polls", "plugin", "1.1", first, polls("1.1", r#""commands""#, "// more"));
    for _ in 0..2 {
        k.pass().unwrap();
        assert!(!up());
    }
    assert!(status(&db, next).1.contains("its listing is gone"), "{:?}", status(&db, next));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The list is signed again a week before it runs out, for as long as that makes it last longer: with the certificate near its own end it was written every minute. And its owner
/// hears of that end while there's time.
#[test]
fn the_list_is_signed_again_while_that_helps() {
    let dir = std::env::temp_dir().join(format!("pyr-keeper-renews-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let release = Identity::generate();
    let (db, cfg) = setup(&dir, &release);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    let keeper = Keeper::load_key(&cfg.key_file).unwrap().user_id();
    let index = cfg.web_library.join("index3.json");
    let claude = FakeClaude { answer: RefCell::new(vec![]), seen: RefCell::new(vec![]) };
    let ends = |k: &Keeper| (k.state.library.expires - now) / 86_400;
    // Three days to go, and a certificate that's good for years.
    let mut k = Keeper::new(cfg.clone(), &claude, &FakeBuild).unwrap();
    k.publish().unwrap();
    k.state.library.expires = now + 3 * 86_400;
    std::fs::write(cfg.state_dir.join("state.json"), serde_json::to_string(&k.state).unwrap()).unwrap();
    k.pass().unwrap();
    assert!((29..=30).contains(&ends(&k)) && db.new_bug_count() == 0, "{}", ends(&k));
    // A certificate with five days left: it's signed to the end of that, once, and the owner's told, once.
    std::fs::write(&cfg.cert_file, serde_json::to_string(&library::certify(&release, &keeper, now + 5 * 86_400)).unwrap()).unwrap();
    let mut k = Keeper::new(cfg.clone(), &claude, &FakeBuild).unwrap();
    k.state.library.expires = now + 2 * 86_400;
    std::fs::write(cfg.state_dir.join("state.json"), serde_json::to_string(&k.state).unwrap()).unwrap();
    k.pass().unwrap();
    assert!((4..=5).contains(&ends(&k)), "{}", ends(&k));
    let was = std::fs::metadata(&index).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(30));
    k.pass().unwrap();
    assert_eq!((std::fs::metadata(&index).unwrap().modified().unwrap(), db.new_bug_count()), (was, 1));
    // Once also where it can't be written down that it was.
    std::fs::remove_file(cfg.state_dir.join("alerted")).unwrap();
    std::fs::create_dir(cfg.state_dir.join("alerted")).unwrap();
    let mut k = Keeper::new(cfg.clone(), &claude, &FakeBuild).unwrap();
    for _ in 0..3 {
        k.pass().unwrap();
    }
    assert_eq!(db.new_bug_count(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// With no room to build it in, a new version waits, is tried again less and less often, and is built once there is. The owner hears of it once, and of nothing else: all that's not to
/// be built goes up meanwhile. What the compiler says is another matter, whatever it says.
#[test]
fn whats_the_machines_trouble_isnt_the_authors() {
    struct Full(std::cell::Cell<u32>);
    impl Builder for Full {
        fn build_addon(&self, files: &[(String, Vec<u8>)]) -> Result<Vec<u8>> {
            let lib = files.iter().find(|(p, _)| p == "src/lib.rs").map(|(_, b)| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
            anyhow::ensure!(!lib.contains("compile_error"), "it didn't build (exit status: 1):\nerror: no space left on device");
            if self.0.get() > 0 {
                self.0.set(self.0.get() - 1);
                return Err(pyr_keeper::build::Machines("cp: error writing '/src/out.wasm': No space left on device".into()).into());
            }
            FakeBuild.build_addon(files)
        }
    }
    let dir = std::env::temp_dir().join(format!("pyr-keeper-full-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let release = Identity::generate();
    let (db, cfg) = setup(&dir, &release);
    let mara = Identity::generate().user_id();
    let of = |version: &str, lib: &[u8]| src(&[("Cargo.toml", CARGO_V1.replace("1.0.0", version).as_bytes()), ("src/lib.rs", lib)]);
    let first = submit(&db, &mara, "Dice", "addon", "1.0.0", 0, of("1.0.0", b"// v1\n"));
    db.set_submission_status(first, SubmissionStatus::Listed, "").unwrap();
    let theirs = submit(&db, &mara, "Dice", "addon", "1.1.0", first, of("1.1.0", b"compile_error!(\"no space left on device\");\n"));
    let next = submit(&db, &mara, "Dice", "addon", "1.2.0", first, of("1.2.0", b"// v1\n// faster\n"));
    let claude = FakeClaude { answer: RefCell::new(vec!["approve"]), seen: RefCell::new(vec![]) };
    // (At the first pass, the second, the fourth and the eighth: at the sixteenth there's room.)
    let full = Full(std::cell::Cell::new(4));
    let mut k = Keeper::new(cfg.clone(), &claude, &full).unwrap();
    for _ in 0..15 {
        k.pass().unwrap();
    }
    let (s, note) = status(&db, theirs);
    assert!(s == SubmissionStatus::Rejected && note.contains("didn't build"), "{s:?} {note}");
    assert_eq!((status(&db, next).0, db.new_bug_count(), claude.seen.borrow().len(), full.0.get()), (SubmissionStatus::New, 1, 0, 0));
    assert_eq!(std::fs::read_to_string(cfg.state_dir.join("alerted")).unwrap(), "build", "not that nothing goes up");
    k.pass().unwrap();
    assert_eq!((status(&db, next).0, db.new_bug_count()), (SubmissionStatus::Listed, 1), "{}", status(&db, next).1);
    k.pass().unwrap();
    assert!(!cfg.state_dir.join("alerted").exists(), "it's over");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A build may take ten minutes, and what's taken off the list meanwhile stays off it, whether it builds or not. (Where it didn't, what was written down after it was from before that.)
#[test]
fn whats_taken_off_while_it_builds_stays_off() {
    struct Meanwhile<'a>(Box<dyn Fn() + 'a>, bool);
    impl Builder for Meanwhile<'_> {
        fn build_addon(&self, files: &[(String, Vec<u8>)]) -> Result<Vec<u8>> {
            (self.0)();
            if self.1 { FakeBuild.build_addon(files) } else { anyhow::bail!("it didn't build (exit status: 1)") }
        }
    }
    for builds in [false, true] {
        let dir = std::env::temp_dir().join(format!("pyr-keeper-meanwhile-{builds}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let release = Identity::generate();
        let (db, cfg) = setup(&dir, &release);
        let mara = Identity::generate().user_id();
        let of = |version: &str, lib: &[u8]| src(&[("Cargo.toml", CARGO_V1.replace("1.0.0", version).as_bytes()), ("src/lib.rs", lib)]);
        let first = submit(&db, &mara, "Dice", "addon", "1.0.0", 0, of("1.0.0", b"// v1\n"));
        db.set_submission_status(first, SubmissionStatus::Listed, "").unwrap();
        submit(&db, &mara, "Dice", "addon", "1.1.0", first, of("1.1.0", b"// v1\n// faster\n"));
        let listed = || std::fs::read_to_string(cfg.state_dir.join("state.json")).unwrap();
        let claude = FakeClaude { answer: RefCell::new(vec!["approve"]), seen: RefCell::new(vec![]) };
        let theirs = FakeClaude { answer: RefCell::new(vec![]), seen: RefCell::new(vec![]) };
        let off = Meanwhile(Box::new(|| drop(Keeper::new(cfg.clone(), &theirs, &FakeBuild).unwrap().unlist("dice").unwrap())), builds);
        let mut k = Keeper::new(cfg.clone(), &claude, &off).unwrap();
        k.pass().unwrap();
        k.pass().unwrap();
        let st: serde_json::Value = serde_json::from_str(&listed()).unwrap();
        assert!(st["unlisted"].as_array().unwrap().iter().any(|u| u == "dice") && !st["library"].to_string().contains("\"dice\""), "{builds}: {st}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// What's been built is built once, however long Claude can't be asked. A line that goes down once Claude's been asked, which may be paid for, is tried less and less often. And
/// one that isn't built in all the time there is is a person's to look at, after a few times.
#[test]
fn nothing_costs_more_than_it_has_to() {
    use pyr_keeper::build::{Machines, TooMuch};
    use pyr_keeper::review::Dropped;
    struct Counts(std::cell::Cell<u32>, bool);
    impl Builder for Counts {
        fn build_addon(&self, files: &[(String, Vec<u8>)]) -> Result<Vec<u8>> {
            self.0.set(self.0.get() + 1);
            if self.1 { Err(TooMuch("it took longer than 600 seconds".into()).into()) } else { FakeBuild.build_addon(files) }
        }
    }
    /// No room to build it in, seven times over; then there is.
    struct NoRoom(std::cell::Cell<u32>);
    impl Builder for NoRoom {
        fn build_addon(&self, files: &[(String, Vec<u8>)]) -> Result<Vec<u8>> {
            self.0.set(self.0.get() + 1);
            if self.0.get() <= 7 { Err(Machines("no room".into()).into()) } else { FakeBuild.build_addon(files) }
        }
    }
    struct Cut(std::cell::Cell<u32>);
    impl Reviewer for Cut {
        fn review(&self, _: &Request) -> Result<Verdict> {
            self.0.set(self.0.get() + 1);
            Err(Dropped("connection reset".into()).into())
        }
    }
    let dir = std::env::temp_dir().join(format!("pyr-keeper-costs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let release = Identity::generate();
    let (db, cfg) = setup(&dir, &release);
    let mara = Identity::generate().user_id();
    let of = |version: &str, lib: &[u8]| src(&[("Cargo.toml", CARGO_V1.replace("1.0.0", version).as_bytes()), ("src/lib.rs", lib)]);
    let first = submit(&db, &mara, "Dice", "addon", "1.0.0", 0, of("1.0.0", b"// v1\n"));
    db.set_submission_status(first, SubmissionStatus::Listed, "").unwrap();
    let next = submit(&db, &mara, "Dice", "addon", "1.1.0", first, of("1.1.0", b"// v1\n// faster\n"));
    let passes = |claude: &dyn Reviewer, slow: bool, n: u32| {
        let built = Counts(Default::default(), slow);
        let mut k = Keeper::new(cfg.clone(), claude, &built).unwrap();
        (0..n).for_each(|_| _ = k.pass().unwrap());
        built.0.get()
    };
    assert_eq!(passes(&BrokeClaude, false, 20), 1);
    let cut = Cut(Default::default());
    assert_eq!((passes(&cut, false, 15), cut.0.get(), status(&db, next).0), (1, 4, SubmissionStatus::New));
    assert_eq!(passes(&cut, true, 9), 3);
    let (s, note) = status(&db, next);
    assert!(s == SubmissionStatus::New && note.starts_with("Waiting for Firelit Games") && note.contains("longer than 600 seconds"), "{s:?} {note}");
    // And a line that goes down every time isn't asked about for good.
    let last = submit(&db, &mara, "Dice", "addon", "1.2.0", first, of("1.2.0", b"// v1\n// faster still\n"));
    let cut = Cut(Default::default());
    passes(&cut, false, 126);
    let (s, note) = status(&db, last);
    assert!(cut.0.get() == 8 && s == SubmissionStatus::New && note.contains("the line to Claude went down each time"), "{} {s:?} {note}", cut.0.get());
    // (Eight times the line: what else was in the way before doesn't count towards it.)
    let after = submit(&db, &mara, "Dice", "addon", "1.3.0", first, of("1.3.0", b"// v1\n// and faster\n"));
    let (cut, room) = (Cut(Default::default()), NoRoom(Default::default()));
    let mut k = Keeper::new(cfg.clone(), &cut, &room).unwrap();
    (0..260).for_each(|_| _ = k.pass().unwrap());
    assert!((room.0.get(), cut.0.get()) == (8, 8) && status(&db, after).1.contains("the line to Claude went down each time"), "{} {} {:?}", room.0.get(), cut.0.get(), status(&db, after));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A list Firelit Games signed is taken in with every version that's in it: the newest, and the one the Pyrs too old for that
/// have beside it. What's sent in from the Studio after that goes up only in the list the new key's Pyrs read. (A list that's taken in goes in both: a Pyr from before the
/// Studio passes that part of it over.)
#[test]
fn a_list_taken_in_keeps_the_version_older_pyrs_have() {
    let dir = std::env::temp_dir().join(format!("pyr-keeper-older-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let release = Identity::generate();
    let (db, mut cfg) = setup(&dir, &release);
    let release2 = Identity::generate();
    let keeper = Keeper::load_key(&cfg.key_file).unwrap().user_id();
    std::fs::write(dir.join("cert2.json"), serde_json::to_string(&library::certify(&release2, &keeper, i64::MAX / 4)).unwrap()).unwrap();
    cfg.release_key2 = release2.user_id();
    cfg.cert2_file = Some(dir.join("cert2.json"));
    let web = cfg.web_library.clone();
    let claude = FakeClaude { answer: RefCell::new(vec![]), seen: RefCell::new(vec![]) };
    let mut k = Keeper::new(cfg.clone(), &claude, &FakeBuild).unwrap();
    let made = |version: &str, needs: &str| -> library::MadeEntry {
        let file = |path: &str| serde_json::json!({"path": path, "url": format!("files/trivia/{version}/{path}"), "sha256": pyr_proto::release::sha256_hex(path.as_bytes()), "size": 3});
        serde_json::from_value(serde_json::json!({
            "id": "trivia", "what": "app", "manifest": {"name": "Trivia", "version": version}, "needs": needs,
            "files": [file("app.json"), file("index.html")],
        }))
        .unwrap()
    };
    let lib = Library { issued: 300, expires: i64::MAX / 2, made: vec![made("2.0", "99.0.0"), made("1.0", "")], ..Default::default() };
    let signed = serde_json::to_string(&library::sign(&release2, &lib)).unwrap();
    for _ in 0..2 {
        k.import(&signed).unwrap();
        let text = std::fs::read_to_string(web.join("index4.json")).unwrap();
        let whole = library::open_whole(&text, &release2.user_id()).unwrap();
        assert_eq!(whole.made.iter().map(|m| (m.version(), m.needs.as_str())).collect::<Vec<_>>(), [("2.0", "99.0.0"), ("1.0", "")]);
        assert_eq!(library::open(&text, &release2.user_id()).unwrap().find_made("trivia").map(|m| m.version()), Some("1.0"), "what this Pyr can run");
    }
    // One that's sent in goes up there too, and not in the list Pyrs from before the Studio read.
    let mara = Identity::generate().user_id();
    let id = submit(&db, &mara, "Polls", "plugin", "1.0", 0, polls("1.0", r#""commands""#, ""));
    db.set_submission_status(id, SubmissionStatus::Approved, "").unwrap();
    k.pass().unwrap();
    assert_eq!(status(&db, id).0, SubmissionStatus::Listed, "{:?}", status(&db, id));
    assert!(library::open(&std::fs::read_to_string(web.join("index4.json")).unwrap(), &release2.user_id()).unwrap().find_made("polls").is_some());
    let three: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(web.join("index3.json")).unwrap()).unwrap();
    assert!(!three["index"].as_str().unwrap().contains("polls"));
    let _ = std::fs::remove_dir_all(&dir);
}
