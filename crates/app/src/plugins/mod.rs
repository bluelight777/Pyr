//! Plugins: programs and add-ons from the Pyr Library (see `pyr_proto::library`).
//!
//! - `library`: the signed list, fetched from firelitgames.com.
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
pub mod programs;
pub mod scripts;
mod shelf;
pub mod skins;
pub mod source;
pub mod ui;
pub mod wine;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};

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
    fetched: Option<Result<Library, String>>,
    /// Installs in progress: (bytes done, total), by plugin id (`skin:<id>` for a skin).
    installing: HashMap<String, (u64, u64)>,
    installed: Vec<(String, Result<InstalledPlugin, String>)>,
    installed_skins: Vec<Result<skins::InstalledSkin, String>>,
    installed_made: Vec<Result<Made, String>>,
    /// Plugins made in the Studio, started in the background.
    started_made: Vec<(String, Result<scripts::On, String>)>,
    /// Add-ons started in the background: (id, what came of it, tried rather than installed).
    started: Vec<(String, Result<AddOn, String>, bool)>,
    icons: Vec<(String, Vec<u8>)>,
    /// Programs whose files were gone or blocked when looked at again just after installing
    /// (antivirus often takes a new program away within seconds): what to tell the person.
    rechecked: Vec<String>,
}

/// How long after installing a program its files are looked at again.
const RECHECK_AFTER: std::time::Duration = std::time::Duration::from_secs(5);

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
pub enum Outcome {
    Send { key: String, channel: ChannelId, text: String, reply_to: Option<MessageId> },
    /// These emoji under what was just sent, once it's there.
    React { key: String, channel: ChannelId, text: String, emoji: Vec<String> },
    Toast(String, bool),
    /// A plugin finished installing (or updating).
    Installed(String),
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
    pub icons: HashMap<String, Arc<Vec<u8>>>,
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
    /// The submission form: the folder's gathered source and what's typed in.
    pub form: Option<ui::SubmitForm>,
    /// Asked to remove this plugin (waiting for a yes).
    pub confirm_remove: Option<String>,
    /// The name for a new add-on ("Start an add-on").
    pub new_name: String,
    /// Programs running (inside Pyr, on Windows).
    pub programs: programs::Programs,
    /// The program whose page is showing (instead of the Plugins page).
    pub program_page: Option<String>,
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
    /// (Their list's written off the window's own thread.)
    disk: crate::studio::disk::Disk,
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
        let p = Plugins {
            index_url: library::index_url(),
            library,
            library_error: None,
            fetched_at: None,
            installed,
            addons: HashMap::new(),
            broken: HashMap::new(),
            tried: None,
            icons: HashMap::new(),
            work: Arc::new(Mutex::new(Work::default())),
            repaint,
            pending: Vec::new(),
            panels: Vec::new(),
            tab: Tab::default(),
            search: String::new(),
            detail: None,
            picked: None,
            form: None,
            confirm_remove: None,
            new_name: String::new(),
            programs: Default::default(),
            program_page: None,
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
            disk: crate::studio::disk::Disk::new(),
            dir,
        };
        p.start_installed_addons();
        p
    }

    /// Starts every installed add-on that's switched on (and still in the library, if the
    /// list is known), each after checking its files, in the background.
    fn start_installed_addons(&self) {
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

    /// Installs (or updates) something made in the Studio, in the background.
    pub fn install_made(&mut self, entry: &MadeEntry) {
        let key = format!("{MADE}{}", entry.id);
        let (dir, url, work, repaint, entry) = (self.made_dir.clone(), self.index_url.clone(), self.work.clone(), self.repaint.clone(), entry.clone());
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
            w.installed_made.push(r);
            drop(w);
            repaint();
        });
    }

    /// Takes one off this PC (it's closed first: the caller's to see to).
    pub fn uninstall_made(&mut self, id: &str) {
        self.scripts.turn_off(id);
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
        if !force && self.fetched_at.is_some_and(|t| t.elapsed() < Duration::from_secs(10 * 60)) {
            return;
        }
        {
            let mut w = self.work.lock();
            if w.fetching {
                return;
            }
            w.fetching = true;
        }
        self.fetched_at = Some(Instant::now());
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
        self.programs.start(&self.dir, &p, launch, self.repaint.clone())
    }

    /// The Library's newest version of a plugin, when it's newer than the one installed.
    pub fn newer_version(&self, id: &str) -> Option<String> {
        let have = self.installed.get(id)?.clone();
        self.update_for(&have).map(|e| e.version.clone())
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
        let id = "~trying".to_string();
        self.scripts.turn_off(&id);
        let (work, repaint) = (self.work.clone(), self.repaint.clone());
        let _ = std::thread::Builder::new().name("pyr-plugin-try".into()).spawn(move || {
            let source = files.iter().find(|(p, _)| p == "main.js").map(|(_, b)| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
            let code = addon::Code::Script { name: manifest.name.trim().to_string(), file: "main.js".into(), source, uses: manifest.uses.clone() };
            let r = AddOn::run(&id, code, None, repaint.clone()).map(|addon| scripts::On { id: id.clone(), manifest, addon, timers: std::env::temp_dir().join(format!("pyr-trying-{}.json", std::process::id())) });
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
        let (fetched, installed, started, icons, installed_skins, rechecked, installed_made, started_made) = {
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
            )
        };
        for r in installed_made {
            match r {
                Ok(mut m) => {
                    // (One that was off is off still.)
                    m.enabled = self.made.get(&m.id).is_none_or(|was| was.enabled);
                    if self.made.get(&m.id).is_none() {
                        self.just_on.insert(m.id.clone());
                    }
                    self.made.put(m.clone());
                    self.save_made();
                    let on = m.what == What::Plugin && m.enabled;
                    out.push(Outcome::Toast(format!("{} is {}.", m.name(), if on { "on" } else { "installed" }), false));
                    out.push(Outcome::Installed(format!("{MADE}{}", m.id)));
                    if on {
                        self.start_made(m);
                    }
                }
                Err(e) => out.push(Outcome::Toast(format!("Couldn't install it: {e}"), true)),
            }
        }
        for (id, r) in started_made {
            match r {
                // (Switched off again, or taken away, while it started.)
                Ok(on) if self.made.get(&id).is_some_and(|m| m.enabled) => {
                    // (Just switched on by hand, one with a window of its own shows it.)
                    let show = self.just_on.remove(&id) && on.panel_at("window");
                    self.scripts.turn_on(on);
                    if show {
                        self.scripts.windows.push(id);
                    }
                }
                Ok(on) if id == "~trying" => {
                    out.push(Outcome::Toast(format!("{} is on till Pyr's closed.", on.name()), false));
                    let show = on.panel_at("window");
                    self.scripts.turn_on(on);
                    if show {
                        self.scripts.windows.push(id);
                    }
                }
                Ok(_) => {}
                Err(e) => {
                    self.just_on.remove(&id);
                    tracing::warn!("plugin {id} didn't start: {e}");
                    self.broken.insert(format!("{MADE}{id}"), e);
                }
            }
        }
        out.extend(self.scripts.step());
        for e in rechecked {
            out.push(Outcome::Toast(e, true));
        }
        for r in installed_skins {
            match r {
                Ok(s) => {
                    let name = s.name.clone();
                    self.skins.put(s);
                    if let Err(e) = self.skins.save(&self.skins_dir) {
                        out.push(Outcome::Toast(format!("Couldn't save the list of installed skins: {e}"), true));
                    }
                    out.push(Outcome::Toast(format!("{name} is installed: Wear it from its card, or in Settings → Appearance."), false));
                }
                Err(e) => out.push(Outcome::Toast(format!("Couldn't install the skin: {e}"), true)),
            }
        }
        if let Some(r) = fetched {
            match r {
                Ok(lib) => {
                    self.library = Some(without_pyrs_own(lib));
                    self.library_error = None;
                    self.fetch_icons();
                    // Anything taken out of the library stops.
                    let gone: Vec<String> = self.addons.keys().filter(|id| self.tried.as_deref() != Some(id.as_str()) && self.listed(id) == Some(false)).cloned().collect();
                    for id in gone {
                        self.addons.remove(&id);
                        self.panels.retain(|p| p.id != id);
                        out.push(Outcome::Toast(format!("{id} was taken out of the Pyr Library, so it was turned off."), true));
                    }
                    let gone: Vec<(String, String)> = self.scripts.on.iter().filter(|o| self.made_listed(&o.id) == Some(false)).map(|o| (o.id.clone(), o.name().to_string())).collect();
                    for (id, name) in gone {
                        self.scripts.turn_off(&id);
                        out.push(Outcome::Toast(format!("{name} was taken out of the Pyr Library, so it was turned off."), true));
                    }
                }
                Err(e) => {
                    tracing::info!("app list: {e}");
                    self.library_error = Some(e);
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
                    if kind == Kind::Addon {
                        self.broken.remove(&id);
                        self.start_addon_bg(p);
                    }
                    out.push(Outcome::Toast(format!("{name} is installed."), false));
                    out.push(Outcome::Installed(id.clone()));
                }
                Err(e) => out.push(Outcome::Toast(format!("Couldn't install it: {e}"), true)),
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
                        out.push(Outcome::Toast(format!("That add-on didn't start: {e}"), true));
                    } else {
                        tracing::warn!("add-on {id} didn't start: {e}");
                        self.broken.insert(id, e);
                    }
                }
            }
        }
        for (id, bytes) in icons {
            self.icons.insert(id, Arc::new(bytes));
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
                    out.push(Outcome::Toast(format!("{name} stopped: {e}. Turn it off and on again (Apps → Installed) to restart it."), true));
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

    /// Fetches the icons of the plugins in the list, and the skins' pictures (once each; a
    /// skin's as `skin:<id>`).
    fn fetch_icons(&self) {
        let Some(lib) = &self.library else { return };
        let mut todo: Vec<(String, pyr_proto::library::File)> =
            lib.plugins.iter().filter(|p| !self.icons.contains_key(&p.id)).filter_map(|p| p.icon.clone().map(|i| (p.id.clone(), i))).collect();
        todo.extend(
            lib.skins
                .iter()
                .filter(|s| !self.icons.contains_key(&format!("skin:{}", s.id)))
                // Its picture of Pyr wearing it; without one, its own picture (the biggest at
                // the top of its folder).
                .filter_map(|s| {
                    let own = || {
                        s.files
                            .iter()
                            .filter(|f| !f.path.contains('/') && [".webp", ".png", ".jpg", ".jpeg"].iter().any(|x| f.path.to_ascii_lowercase().ends_with(x)))
                            .max_by_key(|f| f.size)
                            .cloned()
                    };
                    s.preview.clone().or_else(own).map(|f| (format!("skin:{}", s.id), f))
                }),
        );
        // (And of what's made in the Studio, their covers too: `made:<id>`, `cover:<id>`.)
        for m in &lib.made {
            for (what, path) in [(MADE, &m.manifest.icon), ("cover:", &m.manifest.cover)] {
                let key = format!("{what}{}", m.id);
                if let Some(f) = m.picture(path).filter(|_| !self.icons.contains_key(&key)) {
                    todo.push((key, f.clone()));
                }
            }
        }
        if todo.is_empty() {
            return;
        }
        let (url, work, repaint) = (self.index_url.clone(), self.work.clone(), self.repaint.clone());
        let _ = std::thread::Builder::new().name("pyr-plugin-icons".into()).spawn(move || {
            for (id, f) in todo {
                if f.size as usize > pyr_proto::skin::MAX_FILE {
                    continue;
                }
                let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).build().into();
                let Ok(mut resp) = agent.get(&library::file_url(&url, &f.url)).call() else { continue };
                let Ok(bytes) = resp.body_mut().with_config().limit(f.size + 1).read_to_vec() else { continue };
                if pyr_proto::release::sha256_hex(&bytes) == f.sha256 {
                    work.lock().icons.push((id, bytes));
                    repaint();
                }
            }
        });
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
                            || t == "bad plugin id {:?}";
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
