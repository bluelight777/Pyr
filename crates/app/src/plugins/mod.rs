//! Plugins: programs and add-ons from the Pyr Library (see `pyr_proto::library`).
//!
//! - `library`: the signed list, fetched from firelitgames.com.
//! - `pictures`: its pictures, kept here and got before they're looked at.
//! - `install`: downloading, checking, installing, opening and removing.
//! - `programs`: programs running inside Pyr's window.
//! - `addon`: running add-ons (WebAssembly, sandboxed) and talking to them.
//! - `source`: gathering a plugin's source to send in, and starting a new add-on.
//! - `made`: apps and plugins people made in the Studio (0.17.0), as they're installed.
//! - `scripts`: those plugins, at work in Pyr: their buttons, menus, panels, pings and timers.
//! - `places`: where those show in Pyr's window.
//! - `shelf`: the Library's Apps and Plugins, as they're shown.
//! - `skins`: skins from the library (installing, reading back; wearing one is `crate::looks`).
//! - `ui`: the Plugins page, add-on panels and the owner's review lists.

pub mod addon;
pub mod install;
pub mod library;
pub mod made;
pub(crate) mod places;
pub mod pictures;
pub mod programs;
pub mod scripts;
pub(crate) mod shelf;
pub mod skins;
pub mod source;
pub mod opening;
pub mod ui;
pub mod veil;
pub mod wine;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};

use pyr_engine::studio::Saved;
use pyr_proto::control::{ChannelId, MessageId};
use pyr_proto::library::{Entry, Kind, Library, MadeEntry, Permission, SkinEntry};
use pyr_proto::made::What;
use parking_lot::Mutex;

use addon::{AddOn, Panel, Place, Request, Response};
use install::{Installed, InstalledPlugin};
use made::Made;

/// What goes before the Library's name for something made in the Studio, where it's among programs and add-ons (what's being
/// installed, whose command it is, which page is open).
pub const MADE: &str = "made:";

/// Which tab of the Plugins page is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Library,
    /// (0.17.0) What changes how Pyr works.
    Plugins,
    Installed,
    Studio,
    /// Sending in something made in Rust (from the Studio).
    Make,
}

/// What the Library's Apps and Plugins show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Show {
    #[default]
    All,
    Games,
    Tools,
    Favorites,
    /// Plugins that change this part of Pyr.
    Of(pyr_proto::made::Part),
}

/// Which of the two places in the rail is open: Plugins (programs and add-ons) or Skins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Plugins,
    Skins,
}

/// Which tab of the Skins page is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SkinsTab {
    /// Every skin in the Pyr Library.
    #[default]
    Gallery,
    /// Campfire and the skins installed, to wear.
    Yours,
    Make,
}

/// What background work hands back to the window.
#[derive(Default)]
struct Work {
    fetching: bool,
    /// The list, or none: it's the one there is.
    fetched: Option<Result<Option<Library>, String>>,
    /// Installs in progress: (bytes done, total), by plugin id (`skin:<id>` for a skin).
    installing: HashMap<String, (u64, u64)>,
    installed: Vec<(String, Result<InstalledPlugin, String>)>,
    installed_skins: Vec<Result<skins::InstalledSkin, String>>,
    /// (By its id: whether it came or not.)
    installed_made: Vec<(String, Result<Made, String>)>,
    /// Plugins made in the Studio, started in the background.
    started_made: Vec<(String, Result<scripts::On, String>)>,
    /// Add-ons started in the background: (id, what came of it, tried rather than installed).
    started: Vec<(String, Result<AddOn, String>, bool)>,
    icons: Vec<pictures::Came>,
    /// Programs that were to be opened: started, or why not.
    begun: Vec<BegunProgram>,
    /// Programs whose files were gone or blocked when looked at again just after installing
    /// (antivirus often takes a new program away within seconds): what to tell the person.
    rechecked: Vec<String>,
}

/// A program that was to be opened, once its files had been looked at.
struct BegunProgram {
    p: InstalledPlugin,
    launch: install::Launch,
    child: Result<(std::process::Child, programs::Begun), String>,
    /// Its files aren't its own any more, or can't be read; and they were got again just now, for this.
    wrong: bool,
    mended: bool,
}

/// (0.16.29) How long after Pyr starts the Library's looked at, before anyone's asked to see it, and how often again.
const LOOK_AHEAD: Duration = Duration::from_secs(12);
const LOOK_AGAIN: Duration = Duration::from_secs(6 * 60 * 60);
/// (0.17.1) How soon again while its pages are looked at: whoever's just put a new version up looks for its button there. (It only asks whether there's anything new:
/// `library::fetch`.) As it's opened, that's no sooner than this after the last time.
pub const LOOK_WHILE: Duration = Duration::from_secs(60);
const LOOK_OPENED: Duration = Duration::from_secs(5);

/// How long after installing a program its files are looked at again.
const RECHECK_AFTER: std::time::Duration = std::time::Duration::from_secs(5);

/// A program that lost its files again so soon after they were got again has something on this PC taking them.
const TAKEN_AGAIN: std::time::Duration = std::time::Duration::from_secs(30 * 60);

/// An open add-on panel.
pub struct OpenPanel {
    pub id: String,
    pub panel: Option<Panel>,
    pub error: Option<String>,
    /// The text boxes' contents, by widget id.
    pub inputs: HashMap<String, String>,
    pub open: bool,
}

/// Where an answer goes when it comes.
enum Waiting {
    /// A /command typed in a channel: its answer is sent there.
    Command { key: String, channel: ChannelId, reply_to: Option<MessageId>, place: Place },
    /// A panel's drawing (or a click in it, which may also send a message).
    Panel { key: Option<(String, ChannelId)> },
}

struct Pending {
    id: String,
    rx: std::sync::mpsc::Receiver<Result<Response, String>>,
    waiting: Waiting,
    since: Instant,
}

/// What the window should do with an answer.
#[derive(Debug)]
pub enum Outcome {
    Send { key: String, channel: ChannelId, text: String, reply_to: Option<MessageId> },
    /// These emoji under what was just sent, once it's there.
    React { key: String, channel: ChannelId, text: String, emoji: Vec<String> },
    Toast(String, bool),
    /// (0.16.29) Something that couldn't be done, through no fault of Pyr's: shown as one, and not sent in as a bug.
    Refused(String),
    /// A plugin finished installing (or updating).
    Installed(String),
    /// (0.16.29) A program whose files had to be got again is open.
    Opened(String),
    /// One of my own skins is among mine now (its id there, and its name): it's to be worn.
    Wear(String, String),
}

/// What couldn't be installed, and why: it's sent in as a bug only where a file isn't what the Library's list says it is (no
/// connection, no room on the disk, the app still open: nobody's to mend but whoever's there).
fn couldnt(what: &str, e: &str) -> Outcome {
    let words = format!("{what}: {e}");
    if e.contains(install::MISMATCH) { Outcome::Toast(words, true) } else { Outcome::Refused(words) }
}

/// What a plugin somebody's handed me goes by while I try it.
pub const TRYING: &str = "~trying";
/// And one I'm making in the Studio that's on in this very Pyr: this, and its project.
pub const OWN: &str = "~own:";

/// What's known of one that was sent in, made out of its files once. (Its cover, of five megabytes maybe, was decoded for every frame it was on the screen; and two of them took
/// turns.)
#[derive(Default)]
pub struct SentLook {
    pub made: Option<pyr_proto::made::Manifest>,
    pub skin: Option<pyr_proto::skin::Manifest>,
    pub picture: Option<(String, Arc<Vec<u8>>)>,
}

impl SentLook {
    pub fn of(kind: &str, files: &[pyr_proto::control::SourceFile]) -> SentLook {
        let file = |p: &str| files.iter().find(|f| !p.is_empty() && f.path == p).and_then(|f| pyr_proto::b64::decode(&f.data).ok());
        let picture = |p: &str| file(p).map(|b| (p.to_string(), Arc::new(b)));
        match pyr_proto::made::What::of_sent(kind) {
            Some(what) => {
                let made = file(what.manifest()).and_then(|b| serde_json::from_slice::<pyr_proto::made::Manifest>(&b).ok());
                let picture = made.as_ref().and_then(|m| picture(&m.cover).or_else(|| picture(&m.icon)));
                SentLook { made, skin: None, picture }
            }
            None if kind == pyr_proto::control::SKIN_KIND => {
                let skin = file(pyr_proto::skin::MANIFEST).and_then(|b| serde_json::from_slice::<pyr_proto::skin::Manifest>(&b).ok());
                let own = || skin.as_ref()?.background.as_ref().map(|b| b.file.clone());
                let picture = ["preview.png", "preview.jpg", "preview.webp"].into_iter().find_map(picture).or_else(|| picture(&own()?));
                SentLook { made: None, skin, picture }
            }
            None => SentLook::default(),
        }
    }
}

pub struct Plugins {
    pub dir: PathBuf,
    pub index_url: String,
    pub library: Option<Library>,
    pub library_error: Option<String>,
    fetched_at: Option<Instant>,
    pub installed: Installed,
    /// Running add-ons, by id.
    pub addons: HashMap<String, AddOn>,
    /// Add-ons that couldn't start, and why (by id).
    pub broken: HashMap<String, String>,
    /// The id of an add-on being tried out from a file (not installed), if any.
    pub tried: Option<String>,
    /// The Library's pictures that are here: the apps' by id, the skins' as `skin:<id>` (read only as they're shown).
    pub icons: HashMap<String, pictures::Here>,
    shelf: pictures::Shelf,
    getting: pictures::Getting,
    /// Those on their way.
    coming: std::collections::HashSet<String>,
    /// When the Library's next looked at by itself.
    look_at: Instant,
    /// The list was asked for by itself: if it can't be had, nobody's told.
    quietly: bool,
    /// The page of a program that's opening; where covers are on the page now; and the last one's cover, made soft.
    pub scene: Option<opening::Scene>,
    covers: opening::Covers,
    soft: Option<opening::Soft>,
    /// Programs whose files are being looked at before they open: since when, and what they're to be told.
    beginning: HashMap<String, (Instant, install::Launch)>,
    /// Closed before it had begun: it ends as soon as it's handed over.
    unwanted: HashMap<String, u32>,
    /// It was looked for again with nobody asking, as every minute while its page is up: with a list there already, one that doesn't come isn't worth a word.
    again: bool,
    looking: bool,
    /// The Skins page's cards as last shown: how wide their pictures were unpacked, and since when it's been waiting for them.
    pub card_side: Option<u32>,
    pub dressing: Option<Instant>,
    work: Arc<Mutex<Work>>,
    repaint: Arc<dyn Fn() + Send + Sync>,
    pending: Vec<Pending>,
    pub panels: Vec<OpenPanel>,
    // The page.
    pub tab: Tab,
    pub search: String,
    pub detail: Option<String>,
    /// The plugin that's shown beside the others.
    pub picked: Option<String>,
    /// Where what's said of the picked one begins, from the left, and when that was laid out: nothing opens over it.
    pub beside: Option<(u64, f32)>,
    /// Which plugins were on as the Library's page of them came up, and when it was last shown.
    pub on_then: shelf::OnThen,
    /// Those that were removed while a new version of theirs was on its way.
    taken_away: std::collections::HashSet<String>,
    /// Those removed a moment ago, and when what they saved is looked for once more.
    swept: Vec<(Instant, String)>,
    /// The submission form: the folder's gathered source and what's typed in.
    pub form: Option<ui::SubmitForm>,
    /// Asked to remove this plugin (waiting for a yes).
    pub confirm_remove: Option<String>,
    /// What was sent in and is looked at: by whose server it was, its number and how many files it has. And the file of one that's open to be read.
    pub sent_looks: HashMap<(String, i64, usize), Arc<SentLook>>,
    pub sent_file: Option<((String, i64, String), Arc<Vec<u8>>)>,
    /// Something made in the Studio whose newer version may do more than the one that's here: it's asked about first.
    pub wants_more: Option<String>,
    /// The name for a new add-on ("Start an add-on").
    pub new_name: String,
    /// Programs running (inside Pyr, on Windows).
    pub programs: programs::Programs,
    /// The program whose page is showing (instead of the Plugins page).
    pub program_page: Option<String>,
    /// (0.16.29) Programs whose files were gone or changed as they were opened: being got again, and to be opened (told this)
    /// once they're there.
    mending: HashMap<String, install::Launch>,
    /// When each of those was last got again.
    mended: HashMap<String, Instant>,
    /// What to say, till the window asks (`step`).
    said: Vec<Outcome>,
    /// What the Library shows, and only one author's (clicked under a plugin).
    pub show: Show,
    pub author: Option<String>,
    /// Plugins or Skins (when the page is open).
    pub page: Page,
    /// The Skins page: its tab, the skin whose page is open, what's searched for, only one
    /// author's (clicked under a skin), only favorites.
    pub skins_tab: SkinsTab,
    pub skin_detail: Option<String>,
    pub skins_search: String,
    pub skins_author: Option<String>,
    pub skins_favorites: bool,
    /// Skins installed from the Library, and where.
    pub skins: skins::InstalledSkins,
    pub skins_dir: PathBuf,
    /// What each installed skin has in it, read once (again after an update).
    skins_have: HashMap<String, SkinBrings>,
    /// What people made in the Studio that's installed here (0.17.0), and where; and the plugins of it that are on.
    pub made: made::Installed,
    pub made_dir: PathBuf,
    pub scripts: scripts::Scripts,
    /// Those switched on by hand just now, till they've started.
    just_on: std::collections::HashSet<String>,
    /// The projects in the Studio that are on in this very Pyr, as they are: nobody has to send in what they made to use it.
    pub own: Vec<String>,
    /// The last start of each of those.
    own_turns: HashMap<String, Turn>,
    config: PathBuf,
    /// (Their list's written off the window's own thread.)
    disk: crate::studio::disk::Disk,
}

/// Which start of one it is (the last one's the one), and whether what that saves is to go nowhere any more. And it's off for a moment, to go on as it was before. (`used`: when it
/// was last noted that the person's doing something in it.)
#[derive(Default)]
struct Turn {
    n: Arc<AtomicU64>,
    held: Arc<Mutex<bool>>,
    rests: bool,
    used: Option<Instant>,
}

/// What's said of one that Pyr didn't start, though it would have.
pub const NOT_STARTED: &str = "It wasn't started: ";

/// The version of one I'm making that's on in this very Pyr (`Project::own_version`).
#[derive(serde::Serialize, serde::Deserialize)]
struct Version {
    manifest: pyr_proto::made::Manifest,
    source: String,
}

impl Version {
    /// The same for the same version, and for no other.
    fn goes_by(&self) -> String {
        pyr_proto::release::sha256_hex(&serde_json::to_vec(self).unwrap_or_default())
    }
}

/// What an installed skin has in it.
struct SkinBrings {
    /// (As installed then.)
    when: i64,
    pieces: Vec<pyr_proto::skin::Piece>,
    visualizer: Option<pyr_proto::skin::Visualizer>,
}

/// Programs Pyr does itself now: never shown from the Library, whatever list it gives, and
/// taken off this PC as Pyr starts (Dominó Cubano is dealt in Pyr Casino: 0.13.12, 0.13.25).
const PYR_DOES_ITSELF: &[&str] = &["domino-cubano"];

/// The Library's list without the programs Pyr does itself.
fn without_pyrs_own(mut lib: Library) -> Library {
    lib.plugins.retain(|e| !PYR_DOES_ITSELF.contains(&e.id.as_str()));
    lib
}

/// Takes the programs Pyr does itself off this PC: their files, their data, and the list.
fn remove_pyrs_own(dir: &std::path::Path, installed: &mut Installed) {
    for id in PYR_DOES_ITSELF {
        if installed.get(id).is_none() && !dir.join(id).exists() {
            continue;
        }
        match install::uninstall(dir, id) {
            Ok(()) => tracing::info!(id, "apps: a program Pyr took over was removed"),
            Err(e) => tracing::warn!(id, "apps: a program Pyr took over couldn't be removed: {e}"),
        }
        installed.plugins.retain(|p| p.id != *id);
        if let Err(e) = installed.save(dir) {
            tracing::warn!("apps: couldn't save the list of installed apps: {e}");
        }
    }
}

impl Plugins {
    pub fn new(config_dir: &std::path::Path, repaint: Arc<dyn Fn() + Send + Sync>) -> Plugins {
        let dir = install::plugins_dir(config_dir);
        let mut installed = Installed::load(&dir);
        remove_pyrs_own(&dir, &mut installed);
        let skins_dir = skins::skins_dir(config_dir);
        let skins = skins::InstalledSkins::load(&skins_dir);
        let library = library::cached(&dir).map(without_pyrs_own);
        let made_dir = made::dir(&dir);
        let made = made::Installed::load(&made_dir);
        let mut p = Plugins {
            index_url: library::index_url(),
            library,
            library_error: None,
            fetched_at: None,
            installed,
            addons: HashMap::new(),
            broken: HashMap::new(),
            tried: None,
            icons: HashMap::new(),
            shelf: pictures::Shelf::new(&dir),
            getting: Default::default(),
            coming: Default::default(),
            look_at: Instant::now() + LOOK_AHEAD,
            quietly: false,
            scene: None,
            covers: HashMap::new(),
            soft: None,
            beginning: HashMap::new(),
            unwanted: HashMap::new(),
            again: false,
            looking: false,
            card_side: None,
            dressing: None,
            work: Arc::new(Mutex::new(Work::default())),
            repaint,
            pending: Vec::new(),
            panels: Vec::new(),
            tab: Tab::default(),
            search: String::new(),
            detail: None,
            picked: None,
            beside: None,
            on_then: Default::default(),
            taken_away: Default::default(),
            swept: Vec::new(),
            form: None,
            confirm_remove: None,
            sent_looks: HashMap::new(),
            sent_file: None,
            wants_more: None,
            new_name: String::new(),
            programs: Default::default(),
            program_page: None,
            mending: HashMap::new(),
            mended: HashMap::new(),
            said: Vec::new(),
            show: Show::default(),
            author: None,
            page: Page::default(),
            skins_tab: SkinsTab::default(),
            skin_detail: None,
            skins_search: String::new(),
            skins_author: None,
            skins_favorites: false,
            skins,
            skins_dir,
            skins_have: HashMap::new(),
            made,
            made_dir,
            scripts: Default::default(),
            just_on: Default::default(),
            own: pyr_engine::studio::on_here(config_dir),
            own_turns: HashMap::new(),
            config: config_dir.to_path_buf(),
            disk: crate::studio::disk::Disk::new(),
            dir,
        };
        p.start_installed_addons();
        p
    }

    /// Starts every installed add-on that's switched on (and still in the library, if the
    /// list is known), each after checking its files, in the background.
    fn start_installed_addons(&mut self) {
        let todo: Vec<InstalledPlugin> = self
            .installed
            .plugins
            .iter()
            .filter(|p| p.kind == Kind::Addon && p.enabled && self.listed(&p.id) != Some(false))
            .cloned()
            .collect();
        for p in todo {
            self.start_addon_bg(p);
        }
        for m in self.made.made.iter().filter(|m| m.what == What::Plugin && m.enabled && self.made_listed(&m.id) != Some(false)) {
            self.start_made(m.clone());
        }
        for p in self.own.clone() {
            self.own_starts(&p, true);
        }
    }

    pub fn own_on(&self, project: &str) -> bool {
        self.own.iter().any(|p| p == project)
    }

    /// Switches one that's being made on or off in this very Pyr. On, it's there as one from the Library would be, and as it is after each change that's made to it. (`apart`: an AI's at
    /// it. It's the version that was on here that goes on then: what's there now is half of the next, and began on all they have.)
    pub fn set_own(&mut self, project: &str, on: bool, apart: bool) {
        self.own.retain(|p| p != project);
        let id = format!("{OWN}{project}");
        self.broken.remove(&id);
        if on {
            self.own.push(project.to_string());
            self.just_on.insert(id);
            self.own_starts(project, apart);
        } else {
            self.just_on.remove(&id);
            self.scripts.turn_off(&id);
        }
        let (config, own) = (self.config.clone(), self.own.clone());
        self.disk.does(move || {
            if let Err(e) = pyr_engine::studio::keep_on_here(&config, &own) {
                tracing::warn!("which of those being made are on here couldn't be kept: {e:#}");
            }
        });
    }

    /// Starts one that's being made, as its files are now, in the background.
    pub fn start_own(&mut self, project: &str) {
        self.own_starts(project, false);
    }

    /// (`again`: Pyr's just been opened. The version that was on goes on then: what's in the project may be an AI's half of the next one, or one that doesn't start.)
    fn own_starts(&mut self, project: &str, again: bool) {
        let (config, work, repaint, project) = (self.config.clone(), self.work.clone(), self.repaint.clone(), project.to_string());
        // (One that's slow to start may be there after the next: the last one's the one.)
        let t = self.own_turns.entry(project.clone()).or_default();
        t.held = Arc::default();
        let (turn, held, rested) = (t.n.clone(), t.held.clone(), std::mem::take(&mut t.rests));
        let n = turn.fetch_add(1, Ordering::AcqRel) + 1;
        let _ = std::thread::Builder::new().name("pyr-plugin-own".into()).spawn(move || {
            let id = format!("{OWN}{project}");
            let r = pyr_engine::studio::open(&config, &project).map_err(|e| format!("{e:#}")).and_then(|p| {
                // (There, and not to be read just now, isn't none: what's in the project was begun in its place, and that may be an AI's half.)
                let was = || {
                    let b = pyr_engine::studio::there(&p.own_version()).map_err(|e| format!("{NOT_STARTED}the version that was on can't be read just now ({e})."))?;
                    Ok::<Option<Version>, String>(b.and_then(|b| serde_json::from_slice(&b).ok()))
                };
                let now = || {
                    let read = |f: &str| p.read(f).map_err(|e| format!("{e:#}"));
                    let manifest = serde_json::from_slice(&read("plugin.json")?).map_err(|e| format!("plugin.json can't be read: {e}"))?;
                    Ok::<Version, String>(Version { manifest, source: String::from_utf8_lossy(&read("main.js")?).into_owned() })
                };
                let run = |v: Version| {
                    let (saves, timers) = p.own();
                    let code = addon::Code::Script { name: v.manifest.name.trim().to_string(), file: "main.js".into(), source: v.source.clone(), uses: v.manifest.uses.clone() };
                    let addon = AddOn::run_till_held(&id, code, Some(saves), held.clone(), repaint.clone())?;
                    // (Not once it's been told to rest: what's put by is what was on before, by then.)
                    let held = held.lock();
                    if turn.load(Ordering::Acquire) == n
                        && !*held
                        && let Err(e) = std::fs::write(p.own_version(), serde_json::to_vec(&v).unwrap_or_default())
                    {
                        tracing::warn!("the version of {project} that's on couldn't be put by: {e}");
                    }
                    Ok(scripts::On { id: id.clone(), manifest: v.manifest, addon, timers })
                };
                match if again { was()? } else { None } {
                    Some(v) => {
                        p.goes_on(Saved::Own, &v.goes_by());
                        run(v)
                    }
                    // (There's a later one on its way: nobody's to have this one.)
                    None if turn.load(Ordering::Acquire) != n => Err(String::new()),
                    None => {
                        // (The one before has saved till this moment. With another version about to begin on that it's kept, to come back with Undo; and where it can't be, this one
                        // doesn't begin.)
                        let r = now().and_then(|v| {
                            let given = p.begins_on(Saved::Own, &p.most_of_it(), &v.goes_by()).map_err(|e| format!("{NOT_STARTED}what it has saved couldn't be kept first, to come back to ({e:#}). The one before goes on."))?;
                            let r = run(v);
                            // (The one before goes on, then, and saves more.)
                            if r.is_err() && turn.load(Ordering::Acquire) == n {
                                p.didnt_begin(Saved::Own, given);
                            }
                            r
                        });
                        match r {
                            // (It was off for a step back, to one that doesn't start: the one that was on is better than none.)
                            Err(e) if rested => match was() {
                                Ok(Some(v)) => {
                                    p.goes_on(Saved::Own, &v.goes_by());
                                    run(v)
                                }
                                _ => Err(e),
                            },
                            r => r,
                        }
                    }
                }
            });
            if turn.load(Ordering::Acquire) != n {
                return;
            }
            work.lock().started_made.push((id, r));
            repaint();
        });
    }

    /// One that's on goes off for a moment, and saves nothing more: what it has saved is to be as it was before. (It's started again as the project is, or goes on as it was:
    /// `own_goes_on`.) So does one that's only just being started.
    pub fn own_rests(&mut self, project: &str) {
        if !self.own_on(project) {
            return;
        }
        let t = self.own_turns.entry(project.to_string()).or_default();
        t.n.fetch_add(1, Ordering::AcqRel);
        *t.held.lock() = true;
        t.rests = true;
        self.scripts.rests(&format!("{OWN}{project}"));
    }

    /// The version that was on goes on, after a rest: what's in the project now doesn't start.
    pub fn own_goes_on(&mut self, project: &str) {
        self.own_starts(project, true);
    }

    /// Of two by one name, the one I'm making and the one from the Library, it's the one that's been switched on last that's on: with both, there was each of its panels twice.
    /// What's said of the other, if it was switched off for it.
    fn only_one(&mut self, name: &str, id: &str) -> Option<&'static str> {
        let same = |n: &str| n.trim().to_lowercase() == name.trim().to_lowercase();
        let others: Vec<String> = self.scripts.on.iter().filter(|o| o.id != id && o.id != TRYING && same(o.name())).map(|o| o.id.clone()).collect();
        let mut mine = false;
        for other in &others {
            match other.strip_prefix(OWN) {
                Some(p) => {
                    self.set_own(p, false, false);
                    mine = true;
                }
                None => self.set_made_enabled(other, false),
            }
        }
        if others.is_empty() {
            None
        } else if mine {
            Some("The one you're making is off now.")
        } else {
            Some("The one by that name from the Library is off now.")
        }
    }

    /// Starts a plugin made in the Studio, after checking its files, in the background.
    fn start_made(&self, m: Made) {
        let (dir, work, repaint) = (self.made_dir.clone(), self.work.clone(), self.repaint.clone());
        let _ = std::thread::Builder::new().name("pyr-plugin-start".into()).spawn(move || {
            let r = made::files(&dir, &m).and_then(|files| {
                let source = files.iter().find(|(p, _)| p == "main.js").map(|(_, b)| String::from_utf8_lossy(b).into_owned()).ok_or("there's no main.js in it")?;
                let code = addon::Code::Script { name: m.name().to_string(), file: "main.js".into(), source, uses: m.manifest.uses.clone() };
                let addon = AddOn::run(&m.id, code, Some(made::saves(&dir, &m.id)), repaint.clone())?;
                Ok(scripts::On { timers: made::timers(&dir, &m.id), id: m.id.clone(), manifest: m.manifest.clone(), addon })
            });
            work.lock().started_made.push((m.id.clone(), r));
            repaint();
        });
    }

    fn start_addon_bg(&self, p: InstalledPlugin) {
        let (dir, work, repaint) = (self.dir.clone(), self.work.clone(), self.repaint.clone());
        let _ = std::thread::Builder::new().name("pyr-addon-start".into()).spawn(move || {
            let r = install::verify(&dir, &p)
                .and_then(|_| std::fs::read(dir.join(&p.id).join(&p.run)).map_err(|e| e.to_string()))
                .and_then(|bytes| AddOn::load(&p.id, bytes, Some(install::data_path(&dir, &p.id)), repaint.clone()));
            work.lock().started.push((p.id.clone(), r, false));
            repaint();
        });
    }

    /// Whether a plugin is in the library's list (`None`: the list isn't known yet).
    pub fn listed(&self, id: &str) -> Option<bool> {
        self.library.as_ref().map(|l| l.find(id).is_some())
    }

    /// Whether something made in the Studio is in the library's list (`None`: the list isn't known yet).
    pub fn made_listed(&self, id: &str) -> Option<bool> {
        self.library.as_ref().map(|l| l.find_made(id).is_some())
    }

    /// The library's entry for one that's installed, if it has a newer version.
    pub fn made_update_for(&self, m: &Made) -> Option<&MadeEntry> {
        let e = self.library.as_ref()?.find_made(&m.id)?;
        (e.version() != m.version()).then_some(e)
    }

    /// What this newer version of one can do that the one that's here can't, as whoever gets it is told.
    pub fn more_in(m: &Made, e: &MadeEntry) -> Vec<String> {
        let now = m.manifest.says(m.what).0;
        e.manifest.says(e.what).0.into_iter().filter(|c| !now.contains(c)).collect()
    }

    /// Installs (or updates) something made in the Studio, in the background.
    pub fn install_made(&mut self, entry: &MadeEntry) {
        let key = format!("{MADE}{}", entry.id);
        let (dir, url, work, repaint, entry) = (self.made_dir.clone(), self.index_url.clone(), self.work.clone(), self.repaint.clone(), entry.clone());
        self.taken_away.remove(&entry.id);
        if work.lock().installing.insert(key.clone(), (0, entry.size())).is_some() {
            return;
        }
        let _ = std::thread::Builder::new().name("pyr-made-install".into()).spawn(move || {
            let _ = std::fs::create_dir_all(&dir);
            let r = made::install(&dir, &url, &entry, |done, total| {
                work.lock().installing.insert(key.clone(), (done, total));
                repaint();
            });
            let mut w = work.lock();
            w.installing.remove(&key);
            w.installed_made.push((entry.id.clone(), r));
            drop(w);
            repaint();
        });
    }

    /// Gets one's files again, in place of those there are: they aren't as they came. What it has saved stays. (Removed and got again, that was gone.)
    pub fn again_made(&mut self, id: &str) {
        if let Some(e) = self.library.as_ref().and_then(|l| l.find_made(id)).cloned() {
            self.install_made(&e);
        }
    }

    /// Takes one off this PC (it's closed first: the caller's to see to).
    pub fn uninstall_made(&mut self, id: &str) {
        self.scripts.turn_off(id);
        // (A new version that's on its way isn't put back in its place; and what the one that's closing yet may write is looked for once more, in a moment.)
        if self.progress(&format!("{MADE}{id}")).is_some() {
            self.taken_away.insert(id.to_string());
        }
        self.swept.push((Instant::now() + Duration::from_secs(2), id.to_string()));
        self.broken.remove(&format!("{MADE}{id}"));
        self.made.made.retain(|m| m.id != id);
        self.save_made();
        let (dir, id, work, repaint) = (self.made_dir.clone(), id.to_string(), self.work.clone(), self.repaint.clone());
        self.disk.does(move || {
            if let Err(e) = made::uninstall(&dir, &id) {
                work.lock().rechecked.push(e);
                repaint();
            }
        });
    }

    fn save_made(&self) {
        let (made, dir, work, repaint) = (self.made.clone(), self.made_dir.clone(), self.work.clone(), self.repaint.clone());
        self.disk.does(move || {
            if let Err(e) = made.save(&dir) {
                work.lock().rechecked.push(format!("Couldn't save the list of installed apps: {e}"));
                repaint();
            }
        });
    }

    /// Switches a plugin made in the Studio on or off.
    pub fn set_made_enabled(&mut self, id: &str, on: bool) {
        let Some(m) = self.made.made.iter_mut().find(|m| m.id == id) else { return };
        m.enabled = on;
        let m = m.clone();
        self.save_made();
        self.broken.remove(&format!("{MADE}{id}"));
        if on {
            self.just_on.insert(id.to_string());
            self.start_made(m);
        } else {
            self.scripts.turn_off(id);
        }
    }

    /// The library's entry for an installed plugin, if it has a newer version.
    pub fn update_for(&self, p: &InstalledPlugin) -> Option<&Entry> {
        let e = self.library.as_ref()?.find(&p.id)?;
        // (A Windows program through Wine on Linux is updated the same way, 0.16.4; given a
        // Linux build, it updates to that.)
        (e.version != p.version && (!e.files_for(install::os()).is_empty() || install::through_wine(e))).then_some(e)
    }

    /// The library's entry for an installed skin, if it has a newer version.
    pub fn skin_update_for(&self, s: &skins::InstalledSkin) -> Option<&SkinEntry> {
        let e = self.library.as_ref()?.find_skin(&s.id)?;
        (e.version != s.version).then_some(e)
    }

    /// How many installed plugins have an update.
    pub fn plugin_updates(&self) -> usize {
        self.installed.plugins.iter().filter(|p| self.update_for(p).is_some()).count() + self.made.made.iter().filter(|m| self.made_update_for(m).is_some()).count()
    }

    /// How many installed skins have an update.
    pub fn skin_updates(&self) -> usize {
        self.skins.skins.iter().filter(|s| self.skin_update_for(s).is_some()).count()
    }

    /// Installs (or updates) a skin from the library, in the background.
    pub fn install_skin(&mut self, entry: &SkinEntry) {
        let key = format!("skin:{}", entry.id);
        if self.work.lock().installing.contains_key(&key) {
            return;
        }
        let (dir, url, work, repaint, entry) = (self.skins_dir.clone(), self.index_url.clone(), self.work.clone(), self.repaint.clone(), entry.clone());
        work.lock().installing.insert(key.clone(), (0, entry.size()));
        let _ = std::thread::Builder::new().name("pyr-skin-install".into()).spawn(move || {
            let _ = std::fs::create_dir_all(&dir);
            let w2 = work.clone();
            let k2 = key.clone();
            let r = skins::install(&dir, &url, &entry, |done, total| {
                w2.lock().installing.insert(k2.clone(), (done, total));
                repaint();
            });
            let mut w = work.lock();
            w.installing.remove(&key);
            w.installed_skins.push(r);
            drop(w);
            repaint();
        });
    }

    /// Puts a skin that's made here among mine, as it is now, and has it worn.
    pub fn keep_skin(&self, project: &str, files: Arc<Vec<(String, Vec<u8>)>>) {
        let (dir, work, repaint, project) = (self.skins_dir.clone(), self.work.clone(), self.repaint.clone(), project.to_string());
        // (One after another: pressed twice, two were at the same folders at once.)
        self.disk.does(move || {
            let r = skins::keep_own(&dir, &project, &files);
            work.lock().installed_skins.push(r);
            repaint();
        });
    }

    /// Removes an installed skin (it's taken off first, if it's on: see the caller).
    pub fn uninstall_skin(&mut self, id: &str) -> Result<(), String> {
        skins::uninstall(&self.skins_dir, id)?;
        self.skins.skins.retain(|s| s.id != id);
        self.skins.save(&self.skins_dir)
    }

    /// Whether an installed skin has this piece (Campfire, "", brings none: it's Pyr's own).
    pub fn skin_has(&mut self, id: &str, piece: pyr_proto::skin::Piece) -> bool {
        self.skin_brings(id).is_some_and(|b| b.pieces.contains(&piece))
    }

    /// An installed skin's audio visualizer, if it brings one.
    pub fn skin_visualizer(&mut self, id: &str) -> Option<pyr_proto::skin::Visualizer> {
        self.skin_brings(id)?.visualizer.clone()
    }

    fn skin_brings(&mut self, id: &str) -> Option<&SkinBrings> {
        let when = self.skins.get(id)?.installed_at;
        if self.skins_have.get(id).is_none_or(|b| b.when != when) {
            let m = std::fs::read(self.skins_dir.join(id).join(pyr_proto::skin::MANIFEST)).ok().and_then(|b| serde_json::from_slice::<pyr_proto::skin::Manifest>(&b).ok());
            let brings = SkinBrings {
                when,
                pieces: m.iter().flat_map(|m| pyr_proto::skin::Piece::ALL.into_iter().filter(|p| m.has(*p))).collect(),
                visualizer: m.map(|m| m.visualizer).filter(|v| v.is_set()),
            };
            self.skins_have.insert(id.to_string(), brings);
        }
        self.skins_have.get(id)
    }

    /// A skin's files as installed (checked against what was installed).
    pub fn skin_files(&self, id: &str) -> Option<Result<Vec<(String, Vec<u8>)>, String>> {
        self.skins.get(id).map(|s| skins::files(&self.skins_dir, s))
    }

    /// Fetches the list (if it isn't already being fetched, and wasn't just now).
    pub fn refresh(&mut self, force: bool) {
        self.quietly = false;
        if force {
            self.look(Duration::ZERO);
        } else {
            self.look(Duration::from_secs(10 * 60));
        }
    }

    /// Fetches it unless it was so lately.
    fn look(&mut self, ago: Duration) {
        if self.fetched_at.is_some_and(|t| t.elapsed() < ago) {
            return;
        }
        {
            let mut w = self.work.lock();
            if w.fetching {
                return;
            }
            w.fetching = true;
        }
        (self.fetched_at, self.again) = (Some(Instant::now()), false);
        let (dir, work, repaint) = (self.dir.clone(), self.work.clone(), self.repaint.clone());
        let _ = std::thread::Builder::new().name("pyr-library".into()).spawn(move || {
            let _ = std::fs::create_dir_all(&dir);
            let r = library::fetch(&dir);
            let mut w = work.lock();
            w.fetching = false;
            w.fetched = Some(r);
            drop(w);
            repaint();
        });
    }

    pub fn fetching(&self) -> bool {
        self.work.lock().fetching
    }

    /// (0.16.29) Whether the Library's pages are being looked at (told every frame): what's still to come comes as fast as it can.
    pub fn looked_at(&mut self, on: bool) {
        if on {
            self.quietly = false;
            let was = self.fetched_at;
            self.look(if self.looking { LOOK_WHILE } else { LOOK_OPENED });
            if self.looking && was.is_some() && self.fetched_at != was {
                self.again = true;
            }
        }
        if self.looking == on {
            return;
        }
        self.looking = on;
        self.getting.hurry(on);
        if on {
            // (Those from the list Pyr had: no waiting for a new one.)
            self.fetch_icons();
        }
    }

    /// One of the pictures that couldn't be unpacked: let go of, and got again the next time they're looked for.
    pub fn lost_picture(&mut self, key: &str) {
        self.icons.remove(key);
        if let Some(f) = self.pictures().into_iter().find(|p| p.0 == key).map(|p| p.1) {
            self.shelf.drop(&f);
        }
    }

    /// An install (or update) in progress: bytes done and in all.
    pub fn progress(&self, id: &str) -> Option<(u64, u64)> {
        self.work.lock().installing.get(id).copied()
    }

    pub fn install(&mut self, entry: &Entry) {
        if self.work.lock().installing.contains_key(&entry.id) {
            return;
        }
        // An add-on being updated is stopped first (it starts again from the new files).
        self.addons.remove(&entry.id);
        let (dir, url, work, repaint, entry) = (self.dir.clone(), self.index_url.clone(), self.work.clone(), self.repaint.clone(), entry.clone());
        work.lock().installing.insert(entry.id.clone(), (0, entry.size_for(install::os())));
        let _ = std::thread::Builder::new().name("pyr-plugin-install".into()).spawn(move || {
            let w2 = work.clone();
            let id = entry.id.clone();
            let r = install::install(&dir, &url, &entry, |done, total| {
                w2.lock().installing.insert(id.clone(), (done, total));
                repaint();
            });
            // A program is looked at again a few seconds later: antivirus often removes or
            // blocks a new one right away, and that's better said now than when it's opened.
            let recheck = r.as_ref().ok().filter(|p| p.kind == Kind::Program).cloned();
            let mut w = work.lock();
            w.installing.remove(&entry.id);
            w.installed.push((entry.id.clone(), r));
            drop(w);
            repaint();
            if let Some(p) = recheck {
                std::thread::sleep(RECHECK_AFTER);
                if let Err(e) = install::verify(&dir, &p) {
                    tracing::warn!("{} right after installing: {e}", p.id);
                    work.lock().rechecked.push(e);
                    repaint();
                }
            }
        });
    }

    pub fn uninstall(&mut self, id: &str) -> Result<(), String> {
        if let Some(p) = self.programs.get(id) {
            return Err(format!("{} is open: close it first.", p.name));
        }
        self.addons.remove(id);
        self.panels.retain(|p| p.id != id);
        install::uninstall(&self.dir, id)?;
        self.installed.plugins.retain(|p| p.id != id);
        self.installed.save(&self.dir)
    }

    /// Opens a program (inside Pyr on Windows), or finds it open already (and tells it to join
    /// `launch.join`, if that's given).
    pub fn open_program(&mut self, id: &str, launch: &install::Launch) -> Result<(), String> {
        let p = self.installed.get(id).ok_or("it isn't installed")?.clone();
        if self.listed(id) == Some(false) {
            return Err(format!("{} was taken out of the Pyr Library, so Pyr won't open it. Remove it.", p.name));
        }
        if !self.programs.open_already(id, launch) {
            self.begin(p, launch.clone(), false);
        }
        Ok(())
    }

    /// Its files are looked at, all of them, and it's started: on a thread of its own, and `step` hears of it.
    fn begin(&mut self, p: InstalledPlugin, launch: install::Launch, mended: bool) {
        if let Some((_, l)) = self.beginning.get_mut(&p.id) {
            // (On its way already: it's to go to this room, then.)
            l.join = launch.join.or(l.join.take());
            return;
        }
        self.beginning.insert(p.id.clone(), (Instant::now(), launch.clone()));
        let (dir, work, repaint) = (self.dir.clone(), self.work.clone(), self.repaint.clone());
        let (id, l) = (p.id.clone(), launch.clone());
        let made = std::thread::Builder::new().name("pyr-opens".into()).spawn(move || {
            let child = programs::begin(&dir, &p, &launch, repaint.clone());
            let wrong = child.is_err() && matches!(install::wrong(&dir, &p), Some(install::Wrong::Unreadable(..) | install::Wrong::Changed));
            work.lock().begun.push(BegunProgram { p, launch, child, wrong, mended });
            repaint();
        });
        if let Err(e) = made {
            self.beginning.remove(&id);
            self.said.push(Outcome::Refused(format!("{id} couldn't be opened{}: {e}", l.join.map(|_| " to join").unwrap_or_default())));
        }
    }

    /// Closes a program, whatever it's at: also while its files are looked at, before there's any of it.
    pub fn close_program(&mut self, id: &str) {
        if self.beginning.remove(id).is_some() {
            // (Each time: opened, closed, opened and closed again in the time it's looked at, the second came up after all.)
            *self.unwanted.entry(id.to_string()).or_default() += 1;
        }
        self.programs.close(id);
    }

    /// Whether it's being opened: its files are being looked at.
    pub fn is_beginning(&self, id: &str) -> bool {
        self.beginning.contains_key(id)
    }

    pub fn any_beginning(&self) -> bool {
        !self.beginning.is_empty()
    }

    /// (0.16.29) An installed program's files are gone, or aren't its own any more: they're got again from the Library, each
    /// checked as ever, and it's opened then. (Before, it said to look for them in Windows Security and to reinstall it, and on a
    /// PC where nothing there had taken them that was no help.) `why`: what's wrong, said if that can't be, or if they're gone
    /// again so soon that something on this PC is taking them.
    fn mend(&mut self, p: &InstalledPlugin, launch: &install::Launch, why: String) -> Result<(), String> {
        if self.mended.get(&p.id).is_some_and(|t| t.elapsed() < TAKEN_AGAIN) {
            return Err(format!("{} lost its files again, right after Pyr got them again. {why}", p.name));
        }
        tracing::warn!("{}: {why} Getting its files again", p.id);
        self.mending.insert(p.id.clone(), launch.clone());
        self.said.push(Outcome::Toast(format!("Some of {}'s files are missing or damaged. Pyr is getting them again, and then it opens.", p.name), false));
        match self.library.as_ref().and_then(|l| l.find(&p.id)).cloned() {
            Some(e) => self.install(&e),
            // (Once the list's here: `step`.)
            None => self.refresh(true),
        }
        Ok(())
    }

    /// The Library's newest version of a plugin (or the one installed, when the Library's
    /// list isn't here).
    pub fn newest_version(&self, id: &str) -> Option<String> {
        let have = self.installed.get(id)?;
        Some(self.library.as_ref().and_then(|l| l.find(id)).map(|e| e.version.clone()).unwrap_or_else(|| have.version.clone()))
    }

    /// Fetches the Library's list again now (an update asked for may need a newer list).
    pub fn refetch(&mut self) {
        self.refresh(true);
    }

    /// Switches an installed add-on on or off.
    pub fn set_enabled(&mut self, id: &str, on: bool) {
        let Some(p) = self.installed.plugins.iter_mut().find(|p| p.id == id) else { return };
        p.enabled = on;
        let p = p.clone();
        let _ = self.installed.save(&self.dir);
        if on {
            self.broken.remove(id);
            self.start_addon_bg(p);
        } else {
            self.addons.remove(id);
            self.panels.retain(|q| q.id != id);
        }
    }

    /// Tries an add-on from a file (not installed, nothing kept): sandboxed like any other.
    pub fn try_addon(&mut self, bytes: Vec<u8>) {
        if let Some(old) = self.tried.take() {
            self.addons.remove(&old);
            self.panels.retain(|p| p.id != old);
        }
        let (work, repaint) = (self.work.clone(), self.repaint.clone());
        let _ = std::thread::Builder::new().name("pyr-addon-try".into()).spawn(move || {
            let id = "trying".to_string();
            let r = AddOn::load(&id, bytes, None, repaint.clone());
            work.lock().started.push((id, r, true));
            repaint();
        });
    }

    /// Runs a plugin somebody's handed me, till Pyr's closed: nothing of it is kept.
    pub fn try_script(&mut self, files: Vec<(String, Vec<u8>)>, manifest: pyr_proto::made::Manifest) {
        static NTH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let id = TRYING.to_string();
        self.scripts.turn_off(&id);
        // (Its own, and not what the one tried before it was to be woken for.)
        let timers = |n: u32| std::env::temp_dir().join(format!("pyr-trying-{}-{n}.json", std::process::id()));
        let nth = NTH.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let _ = std::fs::remove_file(timers(nth.wrapping_sub(1)));
        let timers = timers(nth);
        let (work, repaint) = (self.work.clone(), self.repaint.clone());
        let _ = std::thread::Builder::new().name("pyr-plugin-try".into()).spawn(move || {
            let source = files.iter().find(|(p, _)| p == "main.js").map(|(_, b)| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
            let code = addon::Code::Script { name: manifest.name.trim().to_string(), file: "main.js".into(), source, uses: manifest.uses.clone() };
            let r = AddOn::run(&id, code, None, repaint.clone()).map(|addon| scripts::On { id: id.clone(), manifest, addon, timers });
            work.lock().started_made.push((id, r));
            repaint();
        });
    }

    /// Whether an add-on may send messages (it said so, and was installed saying so; one
    /// being tried may).
    fn may_send(&self, id: &str) -> bool {
        self.tried.as_deref() == Some(id) || self.installed.get(id).is_some_and(|p| p.permissions.contains(&Permission::Commands))
    }

    /// `/name args` in the message box, when it's one of a running add-on's commands: the
    /// add-on, the command and the rest.
    pub fn command_in(&self, text: &str) -> Option<(String, String, String)> {
        let rest = text.strip_prefix('/')?;
        let (name, args) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        let name = name.to_lowercase();
        // Pyr's own come first.
        if ["giphy", "gif", "klipy"].contains(&name.as_str()) {
            return None;
        }
        let mut ids: Vec<&String> = self.addons.keys().collect();
        ids.sort();
        let id = ids.into_iter().find(|id| self.addons[*id].has_command(&name) && self.may_send(id)).cloned();
        let id = id.or_else(|| self.scripts.command(&name).map(|o| format!("{MADE}{}", o.id)))?;
        Some((id, name, args.trim().to_string()))
    }

    /// Every running add-on's commands that start with `typed` (for the hint above the box).
    pub fn commands_like(&self, typed: &str) -> Vec<(String, String)> {
        let typed = typed.to_lowercase();
        let mut out: Vec<(String, String)> = self
            .addons
            .iter()
            .filter(|(id, _)| self.may_send(id))
            .flat_map(|(_, a)| a.info.commands.iter().map(|c| (c.name.clone(), format!("{}: {}", a.info.name, c.help))))
            .chain(self.scripts.commands())
            .filter(|(n, _)| n.starts_with(&typed))
            .collect();
        out.sort();
        out.truncate(8);
        out
    }

    pub fn run_command(&mut self, id: &str, name: &str, args: &str, place: Place, key: String, channel: ChannelId, reply_to: Option<MessageId>) {
        let q = Request::Command { name: name.to_string(), args: args.to_string() };
        if let Some(id) = id.strip_prefix(MADE) {
            return self.scripts.ask(id, q, scripts::From::Command(reply_to), place, Some((key, channel)));
        }
        let Some(a) = self.addons.get(id) else { return };
        let rx = a.ask(q, place.clone());
        self.pending.push(Pending { id: id.to_string(), rx, waiting: Waiting::Command { key, channel, reply_to, place }, since: Instant::now() });
    }

    /// Opens (or brings back) an add-on's panel.
    pub fn open_panel(&mut self, id: &str, place: Place, here: Option<(String, ChannelId)>) {
        if !self.panels.iter().any(|p| p.id == id) {
            self.panels.push(OpenPanel { id: id.to_string(), panel: None, error: None, inputs: HashMap::new(), open: true });
        }
        if let Some(a) = self.addons.get(id) {
            let rx = a.ask(Request::Panel, place);
            self.pending.push(Pending { id: id.to_string(), rx, waiting: Waiting::Panel { key: here }, since: Instant::now() });
        }
    }

    /// A click (or Enter in a text box) in an add-on's panel.
    pub fn panel_event(&mut self, id: &str, widget: &str, value: String, place: Place, here: Option<(String, ChannelId)>) {
        let Some(a) = self.addons.get(id) else { return };
        let rx = a.ask(Request::Event { id: widget.to_string(), value }, place);
        self.pending.push(Pending { id: id.to_string(), rx, waiting: Waiting::Panel { key: here }, since: Instant::now() });
    }

    /// Something's being worked on for this add-on (its panel shows it).
    pub fn busy(&self, id: &str) -> bool {
        self.pending.iter().any(|p| p.id == id)
    }

    /// Takes in what background work and add-ons handed back; returns what the window should
    /// do (send messages, show notices).
    pub fn step(&mut self) -> Vec<Outcome> {
        let mut out = Vec::new();
        let (fetched, installed, started, icons, installed_skins, rechecked, installed_made, started_made, begun) = {
            let mut w = self.work.lock();
            (
                w.fetched.take(),
                std::mem::take(&mut w.installed),
                std::mem::take(&mut w.started),
                std::mem::take(&mut w.icons),
                std::mem::take(&mut w.installed_skins),
                std::mem::take(&mut w.rechecked),
                std::mem::take(&mut w.installed_made),
                std::mem::take(&mut w.started_made),
                std::mem::take(&mut w.begun),
            )
        };
        // (What's saved in one I'm making is more and more my own from now on. Noted once a minute.)
        for project in std::mem::take(&mut self.scripts.used).iter().filter_map(|id| id.strip_prefix(OWN)) {
            let Some(t) = self.own_turns.get_mut(project) else { continue };
            if t.used.is_none_or(|t| t.elapsed() >= crate::studio::stage::USE) {
                t.used = Some(Instant::now());
                let (config, project) = (self.config.clone(), project.to_string());
                self.disk.does(move || {
                    if let Ok(p) = pyr_engine::studio::open(&config, &project) {
                        p.used(Saved::Own);
                    }
                });
            }
        }
        let (due, later) = std::mem::take(&mut self.swept).into_iter().partition(|(at, _)| *at <= Instant::now());
        self.swept = later;
        for (_, id) in due {
            if self.made.get(&id).is_none() {
                let dir = self.made_dir.clone();
                self.disk.does(move || made::nothing_saved(&dir, &id));
            }
        }
        for (id, r) in installed_made {
            if self.taken_away.remove(&id) {
                if r.is_ok() {
                    let dir = self.made_dir.clone();
                    self.disk.does(move || drop(made::uninstall(&dir, &id)));
                }
                continue;
            }
            match r {
                Ok(mut m) => {
                    // (One that was off is off still.)
                    m.enabled = self.made.get(&m.id).is_none_or(|was| was.enabled);
                    if self.made.get(&m.id).is_none() {
                        self.just_on.insert(m.id.clone());
                    }
                    self.made.put(m.clone());
                    self.save_made();
                    // (What was wrong with the version before isn't with this one, as far as anyone knows.)
                    self.broken.remove(&format!("{MADE}{}", m.id));
                    let on = m.what == What::Plugin && m.enabled;
                    out.push(Outcome::Toast(format!("{} is {}.", m.name(), if on { "on" } else { "installed" }), false));
                    out.push(Outcome::Installed(format!("{MADE}{}", m.id)));
                    if on {
                        self.start_made(m);
                    }
                }
                Err(e) => out.push(couldnt("Couldn't install it", &e)),
            }
        }
        for (id, r) in started_made {
            match r {
                Ok(on) if id.starts_with(OWN) => {
                    // (Switched off again, or taken away, while it started; or it's been told to rest since.)
                    if !self.own_on(&id[OWN.len()..]) || on.addon.is_held() {
                        continue;
                    }
                    self.broken.remove(&id);
                    let new = self.just_on.remove(&id);
                    // (Also after a change: it may go by another's name now.)
                    let other = self.only_one(on.name(), &id);
                    if new || other.is_some() {
                        let wher = scripts::whereabouts(&on.addon.info);
                        out.push(Outcome::Toast(format!("{} is on in your Pyr{}{wher}.{}{}", on.name(), if wher.is_empty() { "" } else { ", " }, if other.is_some() { " " } else { "" }, other.unwrap_or_default()), false));
                    }
                    let show = on.panel_at("window") && (new || self.scripts.windows.contains(&id));
                    self.scripts.turn_on(on);
                    if show {
                        self.scripts.windows.push(id);
                    }
                }
                // (What ran of it before goes on. The Studio says what's wrong with it.)
                // (Said once. It's still to be on, and that's said once it is: it was on then without a word, beside another of its name.)
                Err(e) if id.starts_with(OWN) => {
                    // (Pyr's own doing is said by Pyr: the Studio knows nothing of that.)
                    if e.starts_with(NOT_STARTED) && self.broken.get(&id) != Some(&e) {
                        out.push(Outcome::Refused(format!("On in your Pyr: {}{}", e[..1].to_lowercase(), &e[1..])));
                    } else if self.just_on.contains(&id) && !self.broken.contains_key(&id) {
                        out.push(Outcome::Refused(format!("It'll be on in your Pyr once it starts: {e}")));
                    }
                    self.broken.insert(id, e);
                }
                // (Switched off again, or taken away, while it started.)
                Ok(on) if self.made.get(&id).is_some_and(|m| m.enabled) => {
                    self.broken.remove(&format!("{MADE}{id}"));
                    // (Just switched on by hand, one with a window of its own shows it.)
                    let new = self.just_on.remove(&id);
                    if new && let Some(other) = self.only_one(on.name(), &id) {
                        out.push(Outcome::Toast(format!("{} from the Library is on. {other}", on.name()), false));
                    }
                    let show = new && on.panel_at("window");
                    self.scripts.turn_on(on);
                    if show {
                        self.scripts.windows.push(id);
                    }
                }
                Ok(on) if id == TRYING => {
                    out.push(Outcome::Toast(format!("{} is on till Pyr's closed.", on.name()), false));
                    let show = on.panel_at("window");
                    self.scripts.turn_on(on);
                    if show {
                        self.scripts.windows.push(id);
                    }
                }
                Ok(_) => {}
                // (There's nowhere else it'd be said.)
                Err(e) if id == TRYING => out.push(Outcome::Refused(format!("It didn't start: {e}"))),
                Err(e) => {
                    self.just_on.remove(&id);
                    tracing::warn!("plugin {id} didn't start: {e}");
                    self.broken.insert(format!("{MADE}{id}"), e);
                }
            }
        }
        out.extend(self.scripts.step());
        if Instant::now() >= self.look_at {
            self.look_at = Instant::now() + LOOK_AGAIN;
            self.fetch_icons();
            if !self.fetching() {
                self.refresh(true);
                self.quietly = true;
            }
        }
        out.append(&mut self.said);
        for e in rechecked {
            out.push(Outcome::Refused(e));
        }
        for mut b in begun {
            if let Some(n) = self.unwanted.get_mut(&b.p.id) {
                *n -= 1;
                if *n == 0 {
                    self.unwanted.remove(&b.p.id);
                }
                if let Ok((child, _)) = &mut b.child {
                    let _ = child.kill().and_then(|()| child.wait());
                    programs::let_go_of(child);
                }
                continue;
            }
            let room = self.beginning.remove(&b.p.id).and_then(|(_, l)| l.join).filter(|r| b.launch.join.as_ref() != Some(r));
            match b.child {
                Ok((child, begun)) => {
                    self.programs.take_on(child, &b.p, begun, self.repaint.clone());
                    // (Asked to go to a room while it was on its way.)
                    self.programs.open_already(&b.p.id, &install::Launch { join: room, ..b.launch });
                    if b.mended {
                        out.push(Outcome::Opened(b.p.id));
                    }
                }
                Err(e) if b.mended => out.push(Outcome::Refused(format!("{} lost its files again, right after Pyr got them again. {e}", b.p.name))),
                Err(e) if b.wrong => {
                    // (With the room they asked for meanwhile.)
                    let launch = install::Launch { join: room.or(b.launch.join), ..b.launch };
                    if let Err(e) = self.mend(&b.p, &launch, e) {
                        out.push(Outcome::Refused(e));
                    }
                }
                Err(e) => out.push(Outcome::Refused(e)),
            }
        }
        for r in installed_skins {
            match r {
                Ok(s) => {
                    let (id, name) = (s.id.clone(), s.name.clone());
                    self.skins.put(s);
                    if let Err(e) = self.skins.save(&self.skins_dir) {
                        out.push(Outcome::Toast(format!("Couldn't save the list of installed skins: {e}"), true));
                    }
                    if id.starts_with(skins::OWN) {
                        out.push(Outcome::Wear(id, name));
                        continue;
                    }
                    out.push(Outcome::Toast(format!("{name} is installed: Wear it from its card, or in Settings → Appearance."), false));
                }
                Err(e) => out.push(couldnt("Couldn't install the skin", &e)),
            }
        }
        if let Some(r) = fetched {
            match r {
                Ok(lib) => {
                    if let Some(lib) = lib {
                        self.library = Some(without_pyrs_own(lib));
                    }
                    self.library_error = None;
                    self.quietly = false;
                    self.fetch_icons();
                    // Anything taken out of the library stops.
                    let gone: Vec<String> = self.addons.keys().filter(|id| self.tried.as_deref() != Some(id.as_str()) && self.listed(id) == Some(false)).cloned().collect();
                    for id in gone {
                        self.addons.remove(&id);
                        self.panels.retain(|p| p.id != id);
                        let name = self.installed.get(&id).map_or(id, |p| p.name.clone());
                        out.push(Outcome::Refused(format!("{name} was taken out of the Pyr Library, so it was turned off.")));
                    }
                    // (Those waiting for the list to be got again.)
                    let waiting: Vec<(String, Option<Entry>)> = self.mending.keys().filter(|id| self.progress(id).is_none()).map(|id| (id.clone(), self.library.as_ref().and_then(|l| l.find(id)).cloned())).collect();
                    for (id, e) in waiting {
                        match e {
                            Some(e) => self.install(&e),
                            None => {
                                self.mending.remove(&id);
                                out.push(Outcome::Refused(format!("{} isn't in the Pyr Library any more, so Pyr can't get its missing files again.", self.installed.get(&id).map_or(id.as_str(), |p| &p.name))));
                            }
                        }
                    }
                    let gone: Vec<(String, String)> = self.scripts.on.iter().filter(|o| o.id != TRYING && !o.id.starts_with(OWN) && self.made_listed(&o.id) == Some(false)).map(|o| (o.id.clone(), o.name().to_string())).collect();
                    for (id, name) in gone {
                        self.scripts.turn_off(&id);
                        out.push(Outcome::Refused(format!("{name} was taken out of the Pyr Library, so it was turned off.")));
                    }
                }
                Err(e) => {
                    tracing::info!("app list: {e}");
                    // (Those whose files are on their way need no list for it: they were said to have failed, and weren't opened once they were there.)
                    let waiting: Vec<String> = self.mending.keys().filter(|id| self.progress(id).is_none()).cloned().collect();
                    for id in waiting {
                        self.mending.remove(&id);
                        out.push(Outcome::Refused(format!("{} is missing some of its files, and the Pyr Library can't be reached to get them again: {e}", self.installed.get(&id).map_or(id.as_str(), |p| &p.name))));
                    }
                    // (Nobody asked: nothing's said, and it's asked for again as soon as somebody does.)
                    if std::mem::take(&mut self.quietly) {
                        self.fetched_at = None;
                    } else if !self.again || self.library.is_none() {
                        self.library_error = Some(e);
                    }
                }
            }
        }
        for (id, r) in installed {
            match r {
                Ok(p) => {
                    let name = p.name.clone();
                    let kind = p.kind;
                    self.installed.put(p.clone());
                    if let Err(e) = self.installed.save(&self.dir) {
                        out.push(Outcome::Toast(format!("Couldn't save the list of installed apps: {e}"), true));
                    }
                    // (Its files got again: open now, as it was asked to be.)
                    if let Some(launch) = self.mending.remove(&id) {
                        self.mended.insert(id.clone(), Instant::now());
                        self.begin(p, launch, true);
                        continue;
                    }
                    if kind == Kind::Addon {
                        self.broken.remove(&id);
                        self.start_addon_bg(p);
                    }
                    out.push(Outcome::Toast(format!("{name} is installed."), false));
                    out.push(Outcome::Installed(id.clone()));
                }
                Err(e) if self.mending.remove(&id).is_some() => out.push(couldnt(&format!("Couldn't get {}'s missing files again", self.installed.get(&id).map_or(id.as_str(), |p| &p.name)), &e)),
                Err(e) => out.push(couldnt("Couldn't install it", &e)),
            }
        }
        for (id, r, tried) in started {
            match r {
                Ok(a) => {
                    if tried {
                        out.push(Outcome::Toast(format!("Trying {}: its commands work in chat, and its panel is open.", a.info.name), false));
                        self.tried = Some(id.clone());
                        self.addons.insert(id.clone(), a);
                        self.open_panel(&id, Place::default(), None);
                    } else {
                        self.broken.remove(&id);
                        self.addons.insert(id, a);
                    }
                }
                Err(e) => {
                    if tried {
                        out.push(Outcome::Refused(format!("That add-on didn't start: {e}")));
                    } else {
                        tracing::warn!("add-on {id} didn't start: {e}");
                        self.broken.insert(id, e);
                    }
                }
            }
        }
        for (id, here) in icons {
            self.coming.remove(&id);
            if let Some(h) = here {
                self.icons.insert(id, h);
            }
        }
        // Answers.
        let mut i = 0;
        while i < self.pending.len() {
            let answer = match self.pending[i].rx.try_recv() {
                Ok(r) => r,
                Err(TryRecvError::Empty) => {
                    i += 1;
                    continue;
                }
                Err(TryRecvError::Disconnected) => Err("the add-on stopped".into()),
            };
            let p = self.pending.remove(i);
            let name = self.addons.get(&p.id).map(|a| a.info.name.clone()).unwrap_or_else(|| p.id.clone());
            let may_send = self.may_send(&p.id);
            match (p.waiting, answer) {
                (Waiting::Command { key, channel, reply_to, place }, Ok(r)) => {
                    // Its panel, when open, may show what the command changed (Dice's last rolls).
                    if r.error.is_none() && self.panels.iter().any(|x| x.id == p.id && x.open) {
                        self.open_panel(&p.id, place, Some((key.clone(), channel)));
                    }
                    match (r.say, r.error) {
                        (_, Some(e)) => out.push(Outcome::Toast(format!("{name}: {e}"), false)),
                        (Some(text), None) if !text.trim().is_empty() => out.push(Outcome::Send { key, channel, text, reply_to }),
                        _ => {}
                    }
                }
                (Waiting::Panel { key }, Ok(r)) => {
                    if let Some(panel) = self.panels.iter_mut().find(|x| x.id == p.id) {
                        if let Some(pn) = r.panel {
                            panel.panel = Some(pn);
                        }
                        panel.error = r.error.clone();
                    }
                    if let Some(text) = r.say.filter(|t| !t.trim().is_empty()) {
                        match key {
                            Some((key, channel)) if may_send => out.push(Outcome::Send { key, channel, text, reply_to: None }),
                            Some(_) => {}
                            None => out.push(Outcome::Toast("Open a channel first: that goes to the channel you have open.".into(), false)),
                        }
                    }
                }
                (waiting, Err(e)) => {
                    out.push(Outcome::Refused(format!("{name} stopped: {e}. Turn it off and on again (Library → Installed) to restart it.")));
                    if let Waiting::Panel { .. } = waiting {
                        if let Some(panel) = self.panels.iter_mut().find(|x| x.id == p.id) {
                            panel.error = Some(e.clone());
                        }
                    }
                    self.broken.insert(p.id.clone(), e);
                    self.addons.remove(&p.id);
                }
            }
            let _ = p.since;
        }
        self.panels.retain(|p| p.open);
        out
    }

    /// Every picture the Library's list has: the plugins' icons, and the skins' (as `skin:<id>`).
    fn pictures(&self) -> Vec<pictures::Wanted> {
        let Some(lib) = &self.library else { return Vec::new() };
        // A skin's picture of Pyr wearing it; without one, its own picture (the biggest at the top of its folder).
        let of = |s: &SkinEntry| {
            let own = || {
                s.files
                    .iter()
                    .filter(|f| !f.path.contains('/') && [".webp", ".png", ".jpg", ".jpeg"].iter().any(|x| f.path.to_ascii_lowercase().ends_with(x)))
                    .max_by_key(|f| f.size)
                    .cloned()
            };
            s.preview.clone().or_else(own).map(|f| (format!("skin:{}", s.id), f))
        };
        let icons = lib.plugins.iter().filter_map(|p| p.icon.clone().map(|i| (p.id.clone(), i)));
        // (And of what's made in the Studio, their covers too: `made:<id>`, `cover:<id>`.)
        let made = lib.made.iter().flat_map(|m| {
            let one = |what: &str, path: &str| m.picture(path).map(|f| (format!("{what}{}", m.id), f.clone()));
            [one(MADE, &m.manifest.icon), one("cover:", &m.manifest.cover)].into_iter().flatten()
        });
        // (Theirs before the skins': they're few and small, and it's the page the Library opens at.)
        icons.chain(made).chain(lib.skins.iter().filter_map(of)).collect()
    }

    /// Gets those that aren't here yet, or on their way (see `pictures`).
    pub(crate) fn fetch_icons(&mut self) {
        let all = self.pictures();
        let todo: Vec<pictures::Wanted> = all.iter().filter(|(id, f)| self.icons.get(id).is_none_or(|h| h.sha256 != f.sha256) && !self.coming.contains(id)).cloned().collect();
        if todo.is_empty() {
            return;
        }
        self.coming.extend(todo.iter().map(|t| t.0.clone()));
        let (work, repaint) = (self.work.clone(), self.repaint.clone());
        self.getting.start(self.shelf.clone(), self.index_url.clone(), todo, all.into_iter().map(|p| p.1.sha256).collect(), move |came| {
            work.lock().icons.extend(came);
            repaint();
        });
    }

    /// Whether a picture's on its way.
    pub fn coming(&self, key: &str) -> bool {
        self.coming.contains(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dominó Cubano is dealt in Pyr Casino: its old program is taken off this PC as Pyr
    /// starts (its files, its data and its line in the list, as 0.13.28 does), and never shown
    /// from the Library, whatever list it gives (0.13.12, 0.13.25).
    /// (Dec 22, 0.16.23, Blue: "rename Plugins in Pyr to Apps", "rename it everywhere") Nothing Pyr
    /// says has the old word in it: every piece of text in the app's, the engine's, the server's and
    /// the connector's code, but for the names other programs go by (folders, ids, the kit's crate,
    /// what's in the protocol and the database) and the one sentence older Pyrs look for.
    #[test]
    fn pyr_says_apps_not_plugins() {
        fn texts(src: &str) -> Vec<(usize, String)> {
            let (b, mut out, mut i, mut line) = (src.as_bytes(), Vec::new(), 0, 1);
            while i < b.len() {
                match b[i] {
                    b'\n' => line += 1,
                    b'/' if b.get(i + 1) == Some(&b'/') => {
                        while i < b.len() && b[i] != b'\n' {
                            i += 1;
                        }
                        continue;
                    }
                    // (A quote as a character, '"'.)
                    b'\'' if b.get(i + 1) == Some(&b'"') && b.get(i + 2) == Some(&b'\'') => i += 2,
                    b'"' => {
                        let (from, at) = (i + 1, line);
                        i += 1;
                        while i < b.len() && b[i] != b'"' {
                            line += (b[i] == b'\n') as usize;
                            i += if b[i] == b'\\' && b.get(i + 1) != Some(&b'\n') { 2 } else { 1 };
                        }
                        out.push((at, src.get(from..i).unwrap_or_default().to_string()));
                    }
                    _ => {}
                }
                i += 1;
            }
            out
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut said = Vec::new();
        let mut looked = 0;
        let mut dirs: Vec<std::path::PathBuf> = ["app", "engine", "server", "mcp"].iter().map(|c| root.join(c).join("src")).collect();
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    dirs.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("tests.rs") {
                    let src = std::fs::read_to_string(&p).unwrap().replace("\r\n", "\n");
                    let src = src.split("#[cfg(test)]\nmod tests").next().unwrap();
                    // (What's about plugins themselves: 0.17.0's scripts that change how Pyr works, the shelf they're on and the Studio they're made in.)
                    let about = p.components().any(|c| c.as_os_str() == "studio") || ["scripts.rs", "shelf.rs", "studio.rs"].iter().any(|f| p.ends_with(f));
                    if about {
                        continue;
                    }
                    for (line, t) in texts(src) {
                        looked += 1;
                        // (Words with a letter, a slash, a dash, a dot or an underscore against them
                        // are names.)
                        let low = t.to_lowercase();
                        let word = low.match_indices("plugin").any(|(at, _)| {
                            let near = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || "/\\-._".contains(c));
                            let rest = low[at + 6..].strip_prefix('s').unwrap_or(&low[at + 6..]);
                            let ends = rest.chars().next();
                            !near(low[..at].chars().next_back()) && !(near(ends) && !(ends == Some('.') && rest[1..].chars().next().is_none_or(|c| c == ' ')))
                        });
                        let a_name = ["plugin", "plugins"].contains(&t.as_str())
                            || t.contains("CREATE TABLE")
                            || t.starts_with("claude connector mcp")
                            || t == "This server doesn't collect plugins or skins."
                            || t == "doesn't collect plugins"
                            || t == "bad plugin id {:?}"
                            // (What an AI's told of the Studio as it connects, where the three it makes are named.)
                            || t.contains("apps (a web page), plugins (a script) and skins")
                            || t.starts_with("pyr.say wasn't sent: a plugin writes only")
                            // (0.17.0: where the two are beside each other, each by its own name.)
                            || [
                                "Show your plugins' panels",
                                "plugin {id} didn't start: {e}",
                                "PLUGIN",
                                "Apps you open. Plugins that change how Pyr works.",
                                "Search plugins",
                                "Plugins",
                                "Apps and plugins",
                                "Apps and plugins sent in",
                            ]
                            .contains(&t.as_str());
                        if word && !a_name {
                            said.push(format!("{}:{line}: {t}", p.display()));
                        }
                    }
                }
            }
        }
        assert!(looked > 5_000, "only {looked} looked at");
        assert!(said.is_empty(), "still says plugin:\n{}", said.join("\n"));
    }

    /// What I'm making is on in my own Pyr with nobody having read it: it's there after each change that lets it start, the next time Pyr's opened too, and till I turn it off. With one
    /// by its name from the Library, it's whichever I switched on last.
    #[test]
    fn one_im_making_is_on_in_my_own_pyr() {
        let c = library::temp_dir("own");
        let p = pyr_engine::studio::start(&c, pyr_engine::studio::Sort::Plugin, "Countdown", "Rae").unwrap();
        p.write("plugin.json", br#"{"name":"Countdown","version":"1","author":"Rae","uses":["panel","saves","commands"],"panel":"channels"}"#).unwrap();
        let script = |say: &str| format!("pyr.saved.n = (pyr.saved.n || 0) + 1\npyr.panel('channels', () => [pyr.text('{say}')])\npyr.command('due', 'When', () => '{say} ' + pyr.saved.n)");
        let write = |say: &str| p.write("main.js", script(say).as_bytes()).unwrap();
        fn till(s: &mut Plugins, what: &str, f: impl Fn(&Plugins) -> bool) -> Vec<String> {
            let (t, mut out) = (Instant::now(), Vec::new());
            while !f(s) {
                assert!(t.elapsed() < Duration::from_secs(20), "{what}: {out:?}");
                std::thread::sleep(Duration::from_millis(10));
                out.extend(s.step().into_iter().filter_map(|o| match o {
                    Outcome::Toast(t, _) | Outcome::Refused(t) => Some(t),
                    _ => None,
                }));
            }
            out
        }
        let id = format!("{OWN}countdown");
        let says = |s: &Plugins| -> Option<String> { s.scripts.get(&id)?.addon.ask(Request::Command { name: "due".into(), args: String::new() }, Place::default()).recv_timeout(Duration::from_secs(5)).ok()?.ok()?.say };
        write("one");
        let mut s = Plugins::new(&c, Arc::new(|| {}));
        assert!(!s.own_on("countdown") && s.scripts.on.is_empty());
        s.set_own("countdown", true, false);
        assert_eq!(till(&mut s, "it's on", |s| s.scripts.get(&id).is_some()), ["Countdown is on in your Pyr, over your channels and as /due."]);
        assert_eq!(says(&s).as_deref(), Some("one 1"));
        assert!(!p.saves().exists() && p.own().0.exists(), "what it saves there is apart from what it saves as it's tried");
        // A change that can't start leaves what's there; and one that can takes its place, with what it had saved.
        p.write("main.js", b"pyr.panel(").unwrap();
        s.start_own("countdown");
        till(&mut s, "it's known to be broken", |s| s.broken.contains_key(&id));
        assert_eq!(says(&s).as_deref(), Some("one 1"));
        write("two");
        s.start_own("countdown");
        assert!(till(&mut s, "it's the new one", |s| says(s).as_deref() == Some("two 2")).is_empty() && !s.broken.contains_key(&id));
        // The Library's list, that knows nothing of it, takes nothing away; and one by that name from there, switched on after it, is the one that's on.
        s.work.lock().fetched = Some(Ok(Some(Library::default())));
        till(&mut s, "the list's here", |s| s.library.is_some());
        assert!(s.scripts.get(&id).is_some());
        let theirs = |n: &str| Made { id: n.into(), what: What::Plugin, manifest: pyr_proto::made::Manifest { name: "countdown ".into(), version: "1".into(), ..Default::default() }, files: Vec::new(), installed_at: 0, enabled: true };
        let run = |n: &str| scripts::On { id: n.into(), manifest: theirs(n).manifest, timers: c.join("t.json"), addon: AddOn::run(n, addon::Code::Script { name: "Countdown".into(), file: "main.js".into(), source: "pyr.command('due', 'x', () => 'theirs')".into(), uses: vec!["commands".into()] }, None, Arc::new(|| {})).unwrap() };
        s.made.put(theirs("countdown"));
        s.just_on.insert("countdown".into());
        s.work.lock().started_made.push(("countdown".into(), Ok(run("countdown"))));
        let said = till(&mut s, "theirs is on", |s| s.scripts.get("countdown").is_some());
        assert_eq!(said, ["countdown from the Library is on. The one you're making is off now."]);
        assert!(s.scripts.get(&id).is_none() && !s.own_on("countdown"));
        s.set_own("countdown", true, false);
        let said = till(&mut s, "mine is on", |s| s.scripts.get(&id).is_some());
        assert!(said[0].ends_with("The one by that name from the Library is off now."), "{said:?}");
        assert!(s.scripts.get("countdown").is_none() && !s.made.get("countdown").unwrap().enabled);
        // Switched on while it doesn't start, that's said once; and once it does it's on, and theirs is off.
        s.set_own("countdown", false, false);
        s.made.put(theirs("countdown"));
        s.scripts.turn_on(run("countdown"));
        p.write("main.js", b"pyr.panel(").unwrap();
        s.set_own("countdown", true, false);
        let said = till(&mut s, "it doesn't start", |s| s.broken.contains_key(&id));
        assert!(said.len() == 1 && said[0].starts_with("It'll be on in your Pyr once it starts"), "{said:?}");
        s.start_own("countdown");
        std::thread::sleep(Duration::from_millis(300));
        assert!(till(&mut s, "", |_| true).is_empty() && s.step().is_empty());
        write("three");
        s.start_own("countdown");
        let said = till(&mut s, "it's mended", |s| s.scripts.get(&id).is_some());
        assert!(said.len() == 1 && said[0].starts_with("Countdown is on in your Pyr") && said[0].ends_with("is off now."), "{said:?}");
        assert!(s.scripts.get("countdown").is_none());
        // Of two starts it's the last that counts, however long the first one takes.
        p.write("main.js", format!("const t = Date.now(); while (Date.now() - t < 700);\n{}", script("slow")).as_bytes()).unwrap();
        s.start_own("countdown");
        std::thread::sleep(Duration::from_millis(150));
        write("quick");
        s.start_own("countdown");
        let quick = |s: &Plugins| says(s).is_some_and(|t| t.starts_with("quick"));
        till(&mut s, "the last one's on", quick);
        std::thread::sleep(Duration::from_millis(1_200));
        s.step();
        assert!(quick(&s));
        // While what it has saved is put back it's off, and saves nothing more; then it goes on from that.
        let was = s.scripts.get(&id).unwrap().clone();
        s.own_rests("countdown");
        assert!(s.scripts.get(&id).is_none() && s.own_on("countdown"));
        std::fs::write(p.own().0, "{\"n\":40}").unwrap();
        was.addon.ask(Request::Command { name: "due".into(), args: String::new() }, Place::default()).recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
        assert_eq!(std::fs::read_to_string(p.own().0).unwrap(), "{\"n\":40}");
        s.start_own("countdown");
        till(&mut s, "it's on again", |s| says(s).as_deref() == Some("quick 41"));
        // So does one that's only just being started: what it saves goes nowhere, it isn't put by as the one that's on, and it isn't on for a moment. The one before goes on.
        p.write("main.js", format!("const t = Date.now(); while (Date.now() - t < 700);\n{}", script("slow")).as_bytes()).unwrap();
        s.start_own("countdown");
        std::thread::sleep(Duration::from_millis(150));
        s.own_rests("countdown");
        std::fs::write(p.own().0, "{\"n\":50}").unwrap();
        std::thread::sleep(Duration::from_millis(1_200));
        assert!(s.step().is_empty() && s.scripts.get(&id).is_none() && std::fs::read_to_string(p.own().0).unwrap() == "{\"n\":50}");
        s.own_goes_on("countdown");
        till(&mut s, "the one before goes on", |s| says(s).as_deref() == Some("quick 51"));
        // And where what's gone back to doesn't start.
        p.write("main.js", b"pyr.panel(").unwrap();
        s.own_rests("countdown");
        s.start_own("countdown");
        till(&mut s, "it goes on all the same", |s| says(s).as_deref() == Some("quick 52"));
        // An AI's version has just become mine, and begins here. What the one before had saved till that moment comes back with Undo, and so does that one.
        write("quick");
        p.keep().unwrap();
        write("an AI");
        s.scripts.get(&id).unwrap().addon.ask(Request::Command { name: "due".into(), args: String::new() }, Place::default()).recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
        std::fs::write(p.own().0, "{\"n\":60}").unwrap();
        s.start_own("countdown");
        till(&mut s, "it's on", |s| says(s).as_deref() == Some("an AI 61"));
        s.own_rests("countdown");
        assert!(p.back(|| ()).unwrap().went);
        // (All that was there is in what there is now, and one more: that stays.)
        assert_eq!(std::fs::read_to_string(p.own().0).unwrap(), "{\"n\":61}");
        s.own_goes_on("countdown");
        till(&mut s, "the one before is on", |s| says(s).as_deref() == Some("quick 62"));
        // Flipped off and on while an AI's at it: it's the version that was on that goes on, on all they have. (Its half was, and emptied that.)
        p.keep().unwrap();
        p.write("main.js", format!("pyr.saved = {{}}\n{}", script("half")).as_bytes()).unwrap();
        s.set_own("countdown", false, true);
        s.set_own("countdown", true, true);
        till(&mut s, "it goes on as it was", |s| says(s).as_deref() == Some("quick 63"));
        // Once that's theirs it begins here; and with one that empties their list and then falls over, that's as it was.
        p.write("main.js", format!("pyr.saved = {{}}\n{}\nthrow new Error('no')", script("half")).as_bytes()).unwrap();
        s.start_own("countdown");
        till(&mut s, "it doesn't start", |s| s.broken.contains_key(&id));
        assert_eq!(std::fs::read_to_string(p.own().0).unwrap(), "{\"n\":63}");
        assert_eq!(says(&s).as_deref(), Some("quick 63"));
        p.write("main.js", format!("pyr.saved = {{}}\n{}", script("whole")).as_bytes()).unwrap();
        s.start_own("countdown");
        till(&mut s, "it's the AI's", |s| says(s).as_deref() == Some("whole 1"));
        // They press something in it: that's noted with what's kept of theirs, once a minute, and by nobody else's asking. (Its panel's drawn meanwhile.)
        let noted = |n: u32| std::fs::read_to_string(p.dir.with_extension("back").join(format!("{}.own.json", p.ways_back().last().unwrap()))).unwrap().contains(&format!("\"used\":{n},"));
        s.scripts.ask(&id, Request::PanelAt { at: "channels".into() }, scripts::From::Draw("channels".into()), Place::default(), None);
        s.step();
        assert!(s.own_turns["countdown"].used.is_none() && noted(0));
        for _ in 0..2 {
            s.scripts.ask(&id, Request::Command { name: "due".into(), args: String::new() }, scripts::From::Command(None), Place::default(), None);
            s.step();
        }
        let t = Instant::now();
        while !noted(1) {
            assert!(t.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(5));
        }
        s.own_rests("countdown");
        assert!(p.back(|| ()).unwrap().went);
        assert_eq!(std::fs::read_to_string(p.own().0).unwrap(), "{\"n\":63}");
        s.own_goes_on("countdown");
        till(&mut s, "the one before is on once more", |s| says(s).as_deref() == Some("quick 64"));
        // Pyr's opened again: it's on, and nothing's said.
        let t = Instant::now();
        while pyr_engine::studio::on_here(&c) != ["countdown"] {
            assert!(t.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(5));
        }
        drop(s);
        // (With somebody's half of the next version there: the one that was on is on.)
        p.write("main.js", b"pyr.saved = {}\npyr.panel(").unwrap();
        let mut s = Plugins::new(&c, Arc::new(|| {}));
        assert!(till(&mut s, "it's on the next time", |s| s.scripts.get(&id).is_some()).is_empty());
        assert_eq!(says(&s).as_deref(), Some("quick 65"));
        s.set_own("countdown", false, false);
        assert!(s.scripts.get(&id).is_none() && says(&s).is_none());
        let t = Instant::now();
        while !pyr_engine::studio::on_here(&c).is_empty() {
            assert!(t.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(5));
        }
        drop(s);
        let _ = std::fs::remove_dir_all(c);
    }

    /// (0.16.29) Chimbrowser said it was gone, and to look for it in Windows Security, which had never seen it. An app whose files are
    /// gone or changed has them got again from the Library as it's opened, only those, and opens; lost again right after, or the
    /// Library not to be had, it says so, and none of that's sent in as a bug.
    #[cfg(unix)]
    #[test]
    fn an_app_that_lost_a_file_gets_it_again_and_opens() {
        use pyr_proto::release::sha256_hex;
        fn sees_whats_wrong(p: &mut Plugins) {
            let t = Instant::now();
            while !p.mending.contains_key("tool") {
                assert!(t.elapsed() < Duration::from_secs(20));
                std::thread::sleep(Duration::from_millis(10));
                p.step();
            }
        }
        let config = library::temp_dir("lost-a-file");
        let (run, art) = (b"#!/bin/sh\nsleep 20\n".to_vec(), b"pictures".repeat(300));
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}/library/index.json", listener.local_addr().unwrap().port());
        let asked = Arc::new(Mutex::new(Vec::<String>::new()));
        let (seen, r2, a2) = (asked.clone(), run.clone(), art.clone());
        std::thread::spawn(move || {
            for s in listener.incoming() {
                let Ok(mut s) = s else { continue };
                let mut req = [0u8; 2048];
                let n = std::io::Read::read(&mut s, &mut req).unwrap_or(0);
                let path = String::from_utf8_lossy(&req[..n]).split(' ').nth(1).unwrap_or("/").rsplit('/').next().unwrap().to_string();
                let body = if path == "tool" { &r2 } else { &a2 };
                seen.lock().push(path);
                let _ = std::io::Write::write_all(&mut s, format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes());
                let _ = std::io::Write::write_all(&mut s, body);
            }
        });
        let file = |p: &str, b: &[u8]| serde_json::json!({ "path": p, "url": format!("files/tool/{p}"), "sha256": sha256_hex(b), "size": b.len() });
        let files = [file("tool", &run), file("art.pak", &art)];
        let entry: Entry = serde_json::from_value(serde_json::json!({ "id": "tool", "name": "Tool", "kind": "program", "version": "1", "summary": "A tool", "run": "tool", "linux": files, "windows": files })).unwrap();
        let mut p = Plugins::new(&config, Arc::new(|| {}));
        p.index_url = url;
        p.library = Some(Library { plugins: vec![entry.clone()], ..Default::default() });
        let until = |p: &mut Plugins, what: &str, done: &mut dyn FnMut(&Outcome) -> bool| -> Vec<(String, bool)> {
            let (from, mut said) = (Instant::now(), Vec::new());
            while from.elapsed() < Duration::from_secs(20) {
                for o in p.step() {
                    let is = done(&o);
                    match &o {
                        Outcome::Toast(t, bug) => said.push((t.clone(), *bug)),
                        Outcome::Refused(t) => said.push((t.clone(), false)),
                        _ => {}
                    }
                    if is {
                        return said;
                    }
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            panic!("timed out waiting for: {what} ({said:?})");
        };
        p.install(&entry);
        until(&mut p, "installed", &mut |o| matches!(o, Outcome::Installed(id) if id == "tool"));
        let home = p.dir.join("tool");
        // One file gone, and it's opened: got again, that one alone, and open.
        std::fs::remove_file(home.join("art.pak")).unwrap();
        asked.lock().clear();
        let launch = install::Launch { name: "Blue".into(), join: None };
        p.open_program("tool", &launch).unwrap();
        // (Its files are looked at first, and that's not waited for here: it's on its way.)
        assert!(p.programs.get("tool").is_none() && p.is_beginning("tool"));
        let said = until(&mut p, "open", &mut |o| matches!(o, Outcome::Opened(id) if id == "tool"));
        assert_eq!(*asked.lock(), ["art.pak"]);
        assert_eq!(said, [("Some of Tool's files are missing or damaged. Pyr is getting them again, and then it opens.".to_string(), false)]);
        assert!(p.programs.get("tool").is_some() && install::verify(&p.dir, p.installed.get("tool").unwrap()).is_ok());
        p.programs.kill("tool");
        let from = Instant::now();
        while p.programs.get("tool").is_some() && from.elapsed() < Duration::from_secs(5) {
            p.programs.step(&eframe::egui::Context::default(), None, None, &Default::default());
            std::thread::sleep(Duration::from_millis(10));
        }
        // Gone again so soon: something's taking it, and it's said.
        std::fs::remove_file(home.join("tool")).unwrap();
        p.open_program("tool", &launch).unwrap();
        until(&mut p, "it's said", &mut |o| matches!(o, Outcome::Refused(e) if e.contains("lost its files again") && e.contains("tool")));
        // Another time, one that was changed; and with no list, it's got again once the list comes.
        p.mended.clear();
        std::fs::write(home.join("tool"), b"something else").unwrap();
        let list = p.library.take();
        p.fetched_at = Some(Instant::now());
        p.work.lock().fetching = true;
        p.open_program("tool", &launch).unwrap();
        sees_whats_wrong(&mut p);
        assert!(p.progress("tool").is_none());
        p.work.lock().fetched = Some(Ok(list));
        until(&mut p, "open again", &mut |o| matches!(o, Outcome::Opened(id) if id == "tool"));
        assert_eq!(std::fs::read(home.join("tool")).unwrap(), run);
        p.programs.kill("tool");
        // Its files on their way already, and a look at the list that comes to nothing meanwhile: that's nothing to do with them. And the room they asked for as it was looked at goes along.
        p.mended.clear();
        while p.programs.get("tool").is_some() {
            p.programs.step(&eframe::egui::Context::default(), None, None, &Default::default());
            std::thread::sleep(Duration::from_millis(10));
        }
        std::fs::remove_file(home.join("art.pak")).unwrap();
        p.open_program("tool", &launch).unwrap();
        p.open_program("tool", &install::Launch { join: Some("room 9".into()), ..launch.clone() }).unwrap();
        sees_whats_wrong(&mut p);
        assert_eq!(p.mending.get("tool").and_then(|l| l.join.clone()).as_deref(), Some("room 9"));
        p.work.lock().installing.insert("tool".into(), (1, 2));
        p.work.lock().fetched = Some(Err("no connection".into()));
        for o in p.step() {
            assert!(!matches!(&o, Outcome::Refused(_)), "{o:?}");
        }
        until(&mut p, "open with its room", &mut |o| matches!(o, Outcome::Opened(id) if id == "tool"));
        p.programs.kill("tool");
        // And with no Library to be had: said, not sent in.
        p.mended.clear();
        while p.programs.get("tool").is_some() {
            p.programs.step(&eframe::egui::Context::default(), None, None, &Default::default());
            std::thread::sleep(Duration::from_millis(10));
        }
        std::fs::remove_file(home.join("art.pak")).unwrap();
        p.library = None;
        p.open_program("tool", &launch).unwrap();
        sees_whats_wrong(&mut p);
        p.work.lock().fetched = Some(Err("no connection".into()));
        let said = until(&mut p, "said so", &mut |o| matches!(o, Outcome::Refused(t) if t.contains("the Pyr Library can't be reached to get them again: no connection")));
        assert!(said.iter().all(|s| !s.1) && p.mending.is_empty(), "{said:?}");
        let _ = std::fs::remove_dir_all(config);
    }

    /// Closed while its files are looked at, it's never there: what had been started by then is ended, and the next time it opens as ever. (Close did nothing, and it opened all the same.)
    #[cfg(unix)]
    #[test]
    fn closed_before_it_had_begun() {
        use std::os::unix::fs::PermissionsExt;
        let config = library::temp_dir("closed-early");
        let mut p = Plugins::new(&config, Arc::new(|| {}));
        let home = p.dir.join("tool");
        std::fs::create_dir_all(&home).unwrap();
        let pid = config.join("pid");
        let run = format!("#!/bin/sh\necho $$ > '{}'\nexec sleep 60\n", pid.display());
        std::fs::write(home.join("tool"), &run).unwrap();
        std::fs::set_permissions(home.join("tool"), std::fs::Permissions::from_mode(0o755)).unwrap();
        let file = pyr_proto::library::File { path: "tool".into(), url: String::new(), sha256: pyr_proto::release::sha256_hex(run.as_bytes()), size: run.len() as u64 };
        p.installed.plugins.push(serde_json::from_value(serde_json::json!({ "id": "tool", "name": "Tool", "kind": "program", "version": "1", "run": "tool", "files": [file], "permissions": [], "installed_at": 1, "enabled": true })).unwrap());
        let launch = install::Launch { name: "Blue".into(), join: None };
        let goes = |p: &mut Plugins, till: &dyn Fn(&Plugins) -> bool| {
            let from = Instant::now();
            while !till(p) {
                assert!(from.elapsed() < Duration::from_secs(20), "it never came to that");
                assert!(p.step().iter().all(|o| !matches!(o, Outcome::Refused(_))));
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        p.open_program("tool", &launch).unwrap();
        assert!(p.is_beginning("tool"));
        p.close_program("tool");
        assert!(!p.is_beginning("tool"));
        goes(&mut p, &|p| p.unwanted.is_empty());
        assert!(p.programs.get("tool").is_none());
        if let Ok(n) = std::fs::read_to_string(&pid) {
            assert!(!std::path::Path::new(&format!("/proc/{}", n.trim())).exists(), "it's left running");
        }
        // Opened and closed twice over in the time it's looked at: neither of them's there.
        for _ in 0..2 {
            p.open_program("tool", &launch).unwrap();
            p.close_program("tool");
        }
        assert_eq!(p.unwanted.get("tool"), Some(&2));
        goes(&mut p, &|p| p.unwanted.is_empty());
        (0..20).for_each(|_| _ = p.step());
        assert!(p.programs.get("tool").is_none() && !p.is_beginning("tool"));
        p.open_program("tool", &launch).unwrap();
        goes(&mut p, &|p| p.programs.get("tool").is_some());
        p.programs.kill("tool");
        let _ = std::fs::remove_dir_all(config);
    }

    #[test]
    fn a_program_pyr_does_itself_goes() {
        let dir = library::temp_dir("pyrs-own");
        let program = |id: &str| InstalledPlugin {
            id: id.into(),
            name: id.into(),
            kind: Kind::Program,
            version: "1".into(),
            run: "x.exe".into(),
            files: vec![],
            permissions: vec![],
            installed_at: 0,
            enabled: true,
            wine: false,
        };
        Installed { plugins: vec![program("domino-cubano"), program("torch-conquer")] }.save(&dir).unwrap();
        for id in ["domino-cubano", "torch-conquer"] {
            std::fs::create_dir_all(dir.join(id)).unwrap();
            std::fs::write(dir.join(id).join("x.exe"), b"x").unwrap();
            std::fs::create_dir_all(dir.join("data")).unwrap();
            std::fs::write(install::data_path(&dir, id), b"{}").unwrap();
        }
        let mut installed = Installed::load(&dir);
        remove_pyrs_own(&dir, &mut installed);
        assert_eq!(installed.plugins.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["torch-conquer"]);
        assert_eq!(Installed::load(&dir).plugins.len(), 1);
        assert!(!dir.join("domino-cubano").exists() && !install::data_path(&dir, "domino-cubano").exists());
        assert!(dir.join("torch-conquer").join("x.exe").exists() && install::data_path(&dir, "torch-conquer").exists());
        let entry = |id: &str| -> Entry {
            serde_json::from_value(serde_json::json!({ "id": id, "name": id, "kind": "program", "version": "1", "summary": "" })).unwrap()
        };
        let lib = without_pyrs_own(Library { plugins: vec![entry("torch-conquer"), entry("domino-cubano")], ..Default::default() });
        assert_eq!(lib.plugins.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["torch-conquer"]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
