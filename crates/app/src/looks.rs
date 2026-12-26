//! How Pyr looks and sounds now: the skin in use (one installed from the Pyr Library, or
//! Campfire, Pyr's own), or one being tried for a while without installing it: a skin Claude
//! is making with you (the Claude connector puts it in the `skin-preview` folder next to
//! Pyr's settings, see [`PREVIEW_DIR`]), one you're making in a folder of your own (worn
//! again whenever its files change), or one sent in that the owner of a server collecting them
//! is looking at. Putting a skin on sets the palette (`theme`), its fonts (each parsed first),
//! the picture behind the chat, its sounds and its mouse pointers. Each of those pieces can be
//! turned off or worn from another skin (`Settings::outfit` says which comes from where).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::{self, Color32, Rect, pos2};
use pyr_engine::Engine;
use pyr_engine::config::Settings;
use pyr_proto::skin::{self, Manifest, Piece};

use crate::theme;

/// Where the Claude connector puts a skin to try (`pyr-mcp`'s `preview_skin`): its files,
/// then the stamp saying which (written last, and removed by `stop_preview`).
pub use pyr_engine::skins::{PREVIEW_DIR, PREVIEW_STAMP};

/// A skin tried for a while instead of the one in use.
#[derive(Clone, Debug, PartialEq)]
pub enum Trial {
    /// From the Claude connector; `stamp` tells one preview from the next.
    Claude { stamp: String },
    /// Sent in to a server I own (`key`), not approved yet.
    SentIn { key: String, id: i64 },
    /// A folder on this PC (a skin someone's making by hand).
    Folder { path: PathBuf },
    /// One that's open in the Studio, which says when it's changed.
    Studio { path: PathBuf },
}

pub struct Trying {
    pub what: Trial,
    pub name: String,
    /// Who made it (its skin.json's author), to say so while it's on.
    pub author: String,
    files: Vec<(String, Vec<u8>)>,
    /// Counts the times its files changed (each is worn again).
    rev: u32,
    /// A folder's files as they were when read (size and time), to see when they change.
    seen: Vec<(String, u64, Option<SystemTime>)>,
    checked: Option<Instant>,
}

impl Trying {
    fn new(what: Trial, name: String, files: Vec<(String, Vec<u8>)>) -> Trying {
        let seen = match &what {
            Trial::Folder { path } => stamps(path, &files),
            _ => Vec::new(),
        };
        let author = author_of(&files);
        Trying { what, name, author, files, rev: 0, seen, checked: Some(Instant::now()) }
    }
}

/// What a skin's skin.json says now, if that's in its colors, or in how much of its picture shows, and in nothing else: every other file of it is what it was.
fn only_colors(was: &[(String, Vec<u8>)], now: &[(String, Vec<u8>)]) -> Option<Manifest> {
    let of = |f: &[(String, Vec<u8>)]| f.iter().find(|(p, _)| p == skin::MANIFEST).and_then(|(_, b)| serde_json::from_slice::<Manifest>(b).ok());
    let rest = |f: &[(String, Vec<u8>)]| f.iter().filter(|(p, _)| p != skin::MANIFEST).cloned().collect::<Vec<_>>();
    let bare = |mut m: Manifest| {
        m.colors.clear();
        if let Some(b) = &mut m.background {
            (b.show, b.under) = (0.3, String::new());
        }
        m
    };
    let (a, b) = (of(was)?, of(now)?);
    (bare(a) == bare(b.clone()) && rest(was) == rest(now)).then_some(b)
}

/// The author a skin's files name (in its skin.json), or "".
fn author_of(files: &[(String, Vec<u8>)]) -> String {
    files
        .iter()
        .find(|(p, _)| p == pyr_proto::skin::MANIFEST)
        .and_then(|(_, b)| serde_json::from_slice::<pyr_proto::skin::Manifest>(b).ok())
        .map(|m| m.author.trim().to_string())
        .unwrap_or_default()
}

/// Each file's size and when it was last changed (skin.json first: what it names can change).
fn stamps(folder: &Path, files: &[(String, Vec<u8>)]) -> Vec<(String, u64, Option<SystemTime>)> {
    let mut paths: Vec<&str> = vec![pyr_proto::skin::MANIFEST];
    paths.extend(files.iter().map(|(p, _)| p.as_str()).filter(|p| *p != pyr_proto::skin::MANIFEST));
    paths
        .into_iter()
        .map(|p| {
            let m = std::fs::metadata(folder.join(p)).ok();
            (p.to_string(), m.as_ref().map(|m| m.len()).unwrap_or(u64::MAX), m.and_then(|m| m.modified().ok()))
        })
        .collect()
}

/// What's on now.
struct Worn {
    /// "" (Campfire), "skin:<id>" or "try".
    what: String,
    picture: Option<egui::TextureHandle>,
    fonts: bool,
    pointers: Vec<Pointer>,
    /// The scale (the screen's, and mine) the pointers were last made for.
    pointers_at: f32,
    /// The first of them as it was made for that, to show it as it is.
    first: Option<egui::TextureHandle>,
    /// How many pixels a point was when their small pictures were made.
    small_at: f32,
}

/// A skin's mouse pointer: its picture as it came, and how it's shown.
struct Pointer {
    icons: &'static [egui::CursorIcon],
    picture: image::RgbaImage,
    at: [u32; 2],
    /// The longer side, at a screen's 100%.
    size: f32,
    /// To show it in Pyr's own pages, [`PREVIEW`] big.
    texture: egui::TextureHandle,
}

/// How big a pointer's shown on its row, in points: its picture's made for that (made smaller by the graphics card, its
/// edges break up).
pub const PREVIEW: f32 = 24.0;

/// A skin's files, checked.
struct Read {
    files: Vec<(String, Vec<u8>)>,
    manifest: Manifest,
}

impl Read {
    fn new(files: Vec<(String, Vec<u8>)>) -> Result<Read, String> {
        let report = pyr_engine::skins::check(&files);
        if !report.ok() {
            return Err(report.problems.join(" "));
        }
        Ok(Read { files, manifest: report.manifest })
    }

    fn file(&self, path: &str) -> Option<&[u8]> {
        self.files.iter().find(|(p, _)| p == path).map(|(_, b)| b.as_slice())
    }
}

/// Everything decoded, before any of it's put on.
struct Ready {
    palette: Option<[[u8; 3]; 25]>,
    look: Option<skin::Look>,
    picture: Option<(egui::ColorImage, f32, bool)>,
    fonts: Option<theme::SkinFonts>,
    sounds: Vec<(pyr_engine::sfx::Sound, std::sync::Arc<Vec<f32>>)>,
    pointers: Vec<Drawn>,
    visualizer: Option<skin::Visualizer>,
}

impl Ready {
    /// Each piece from the skin it's worn from (none: Pyr's own).
    fn new<'a>(from: impl Fn(Piece) -> Option<&'a Read>) -> Result<Ready, String> {
        let from = |p: Piece| from(p).filter(|r| r.manifest.has(p));
        let picture = match from(Piece::Background).and_then(|r| r.manifest.background.as_ref().map(|b| (r, b))) {
            Some((r, b)) => {
                let img = image::load_from_memory(r.file(&b.file).ok_or("its picture is missing")?).map_err(|e| format!("its picture can't be read: {e}"))?;
                // (At most the size of a big screen.)
                let img = if img.width() > 2560 || img.height() > 2560 { img.resize(2560, 2560, image::imageops::FilterType::Triangle) } else { img };
                let rgba = img.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                Some((egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()), b.show, b.whole_window()))
            }
            None => None,
        };
        let mut sounds = Vec::new();
        if let Some(r) = from(Piece::Sounds) {
            for (name, path) in &r.manifest.sounds {
                let (Some(sound), Some(bytes)) = (pyr_engine::sfx::Sound::from_name(name), r.file(path)) else { continue };
                let pcm = pyr_engine::soundboard::decode(bytes).map_err(|e| format!("its {name} sound can't be played: {e:#}"))?;
                sounds.push((sound, std::sync::Arc::new(pcm)));
            }
        }
        let mut pointers = Vec::new();
        if let Some(r) = from(Piece::Cursor) {
            for (name, c) in r.manifest.cursors.each() {
                let img = image::load_from_memory(r.file(&c.file).ok_or("a pointer's picture is missing")?).map_err(|e| format!("its {name} pointer can't be read: {e}"))?.to_rgba8();
                if !can_be_seen(&img, c.at) {
                    return Err(format!("its {name} pointer can't be seen where it clicks"));
                }
                pointers.push((name, img, c.at, r.manifest.cursors.size));
            }
        }
        let pointers = in_order(pointers);
        Ok(Ready {
            palette: from(Piece::Colors).map(|r| r.manifest.palette()),
            look: from(Piece::Shapes).map(|r| r.manifest.look.clone()),
            picture,
            fonts: from(Piece::Fonts).map(|r| {
                let f = &r.manifest.fonts;
                let file = |p: &Option<String>| p.as_deref().and_then(|p| r.file(p)).map(<[u8]>::to_vec);
                theme::SkinFonts { body: file(&f.body), bold: file(&f.bold), scale: f.scale }
            }),
            sounds,
            pointers,
            visualizer: from(Piece::Visualizer).map(|r| r.manifest.visualizer.clone()),
        })
    }
}

/// A pointer nobody could aim with isn't put on: one with next to nothing in its picture, or that
/// clicks somewhere away from it.
pub(crate) fn can_be_seen(img: &image::RgbaImage, at: [u32; 2]) -> bool {
    let (mut n, mut x, mut y) = (0u32, (u32::MAX, 0), (u32::MAX, 0));
    for (px, py, p) in img.enumerate_pixels() {
        if p[3] >= 128 {
            n += 1;
            x = (x.0.min(px), x.1.max(px));
            y = (y.0.min(py), y.1.max(py));
        }
    }
    let near = img.width().max(img.height()) / 8;
    let inside = |v: u32, (from, to): (u32, u32)| v + near >= from && v <= to + near;
    n * 50 >= img.width() * img.height() && inside(at[0], x) && inside(at[1], y)
}

/// Which of egui's pointers a skin's stand in for (0.16.29: every one of them has a name here; Blue, over the size slider: "I see a
/// double sided arrow that doesn't follow the theme of the cursor"). One a skin hasn't stays the system's, for it says something of
/// its own.
fn stands_for(name: &str) -> &'static [egui::CursorIcon] {
    use egui::CursorIcon as C;
    match name {
        // (The last six Pyr never shows.)
        "normal" => &[C::Default, C::ContextMenu, C::Help, C::Alias, C::Copy, C::ZoomIn, C::ZoomOut],
        "pointing" => &[C::PointingHand],
        "typing" => &[C::Text, C::VerticalText],
        "open" => &[C::Grab],
        // (Where a skin has no `open` or `moving`, this is for those too: see `in_order`.)
        "dragging" => &[C::Grabbing, C::Grab, C::Move, C::AllScroll],
        "moving" => &[C::Move, C::AllScroll],
        "resizing" => &[C::ResizeHorizontal, C::ResizeColumn, C::ResizeEast, C::ResizeWest],
        "resizing_vertical" => &[C::ResizeVertical, C::ResizeRow, C::ResizeNorth, C::ResizeSouth],
        "resizing_nwse" => &[C::ResizeNwSe, C::ResizeNorthWest, C::ResizeSouthEast],
        "resizing_nesw" => &[C::ResizeNeSw, C::ResizeNorthEast, C::ResizeSouthWest],
        "not_allowed" => &[C::NotAllowed, C::NoDrop],
        "waiting" => &[C::Wait, C::Progress],
        "aiming" => &[C::Crosshair, C::Cell],
        _ => &[],
    }
}

/// A skin's pointer as it's read: its name, its picture, the pixel of it that clicks, and how long its longer side shows.
type Drawn = (&'static str, image::RgbaImage, [u32; 2], f32);

/// A skin's pointers with its arrow both ways turned for up and down and for the slants, where they've no pictures of their own; and
/// `dragging` last, so the open hand and the arrow every way come before it (the first that stands for one of egui's is shown).
fn in_order(mut all: Vec<Drawn>) -> Vec<Drawn> {
    if let Some((_, img, at, size)) = all.iter().find(|p| p.0 == "resizing").cloned() {
        for (name, turn) in [("resizing_vertical", 90.0), ("resizing_nwse", 45.0), ("resizing_nesw", -45.0)] {
            if !all.iter().any(|p| p.0 == name) {
                let (t, to, long) = turned(&img, at, turn);
                all.push((name, t, to, size * long));
            }
        }
    }
    all.sort_by_key(|p| p.0 == "dragging");
    all
}

/// A skin's pointers as they'd be put on: each one's name, which of egui's it stands for, its picture, where it clicks, and how long
/// its longer side is.
#[cfg(test)]
pub(crate) fn pointers_of(files: &[(String, Vec<u8>)]) -> Result<Vec<(&'static str, &'static [egui::CursorIcon], image::RgbaImage, [u32; 2], f32)>, String> {
    let r = Read::new(files.to_vec())?;
    Ok(Ready::new(|p| (p == Piece::Cursor).then_some(&r))?.pointers.into_iter().map(|(name, img, at, size)| (name, stands_for(name), img, at, size)).collect())
}

/// `img` turned about the pixel that clicks (degrees, the way a clock goes), cut to what's in it; where that pixel came to, and how
/// long its longer side is beside what it was.
fn turned(img: &image::RgbaImage, at: [u32; 2], degrees: f32) -> (image::RgbaImage, [u32; 2], f32) {
    let was = img.width().max(img.height()).max(1) as f32;
    if degrees == 90.0 {
        // (Pixel for pixel.)
        let t = image::imageops::rotate90(img);
        return (t, [img.height() - 1 - at[1], at[0]], 1.0);
    }
    let (sin, cos) = degrees.to_radians().sin_cos();
    let c = [at[0] as f32 + 0.5, at[1] as f32 + 0.5];
    let far = [(0.0, 0.0), (img.width() as f32, 0.0), (0.0, img.height() as f32), (img.width() as f32, img.height() as f32)].map(|(x, y)| (x - c[0]).hypot(y - c[1])).into_iter().fold(0.0, f32::max);
    let half = far.ceil() as u32 + 1;
    let solid = |x: i64, y: i64| -> [f32; 4] {
        if x < 0 || y < 0 || x >= img.width() as i64 || y >= img.height() as i64 {
            return [0.0; 4];
        }
        let p = img.get_pixel(x as u32, y as u32).0.map(|v| v as f32 / 255.0);
        [p[0] * p[3], p[1] * p[3], p[2] * p[3], p[3]]
    };
    let mut out = image::RgbaImage::from_fn(half * 2 + 1, half * 2 + 1, |x, y| {
        let (dx, dy) = (x as f32 - half as f32, y as f32 - half as f32);
        // (Where it comes from.)
        let (sx, sy) = (c[0] + dx * cos + dy * sin - 0.5, c[1] - dx * sin + dy * cos - 0.5);
        let (fx, fy) = (sx - sx.floor(), sy - sy.floor());
        let (x0, y0) = (sx.floor() as i64, sy.floor() as i64);
        let mut p = [0.0f32; 4];
        for (ox, oy, w) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
            let q = solid(x0 + ox, y0 + oy);
            for i in 0..4 {
                p[i] += q[i] * w;
            }
        }
        let c = |v: f32| if p[3] > 0.0 { (v / p[3] * 255.0).round().clamp(0.0, 255.0) as u8 } else { 0 };
        image::Rgba([c(p[0]), c(p[1]), c(p[2]), (p[3] * 255.0).round() as u8])
    });
    let (mut x, mut y) = ((half, half), (half, half));
    for (px, py, p) in out.enumerate_pixels() {
        if p[3] > 0 {
            x = (x.0.min(px), x.1.max(px));
            y = (y.0.min(py), y.1.max(py));
        }
    }
    let (w, h) = (x.1 - x.0 + 1, y.1 - y.0 + 1);
    let cut = image::imageops::crop(&mut out, x.0, y.0, w, h).to_image();
    (cut, [half - x.0, half - y.0], w.max(h) as f32 / was)
}

/// A pointer at the size a screen shows it (its longer side `side` pixels, and neither under `least`), and where it
/// clicks.
fn at_size(img: &image::RgbaImage, at: [u32; 2], side: f32, least: u32) -> (image::RgbaImage, [u16; 2]) {
    let (w, h) = img.dimensions();
    let k = side / w.max(h) as f32;
    let (nw, nh) = (((w as f32 * k).round() as u32).max(least.max(1)), ((h as f32 * k).round() as u32).max(least.max(1)));
    // (A pixel's middle, so it's still the same spot.)
    let to = |v: u32, n: u32| (((v as f32 + 0.5) * k) as u32).min(n - 1) as u16;
    let at = [to(at[0], nw), to(at[1], nh)];
    if (nw, nh) == (w, h) {
        return (img.clone(), at);
    }
    if nw % w == 0 && nh % h == 0 {
        // Pixel art stays sharp.
        return (image::imageops::resize(img, nw, nh, image::imageops::FilterType::Nearest), at);
    }
    (resized(img, nw, nh), at)
}

/// `img` at another size, its colors weighed by how solid they are, or the edges come out dark.
fn resized(img: &image::RgbaImage, nw: u32, nh: u32) -> image::RgbaImage {
    let mut f = image::Rgba32FImage::from_fn(img.width(), img.height(), |x, y| {
        let p = img.get_pixel(x, y).0.map(|v| v as f32 / 255.0);
        image::Rgba([p[0] * p[3], p[1] * p[3], p[2] * p[3], p[3]])
    });
    f = image::imageops::resize(&f, nw, nh, image::imageops::FilterType::CatmullRom);
    image::RgbaImage::from_fn(nw, nh, |x, y| {
        let p = f.get_pixel(x, y).0;
        let a = p[3].clamp(0.0, 1.0);
        let c = |v: f32| if a > 0.0 { (v / a * 255.0).round().clamp(0.0, 255.0) as u8 } else { 0 };
        image::Rgba([c(p[0]), c(p[1]), c(p[2]), (a * 255.0).round() as u8])
    })
}

fn color_image(img: &image::RgbaImage) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw())
}

impl Pointer {
    fn new(ctx: &egui::Context, name: &str, picture: image::RgbaImage, at: [u32; 2], size: f32) -> Pointer {
        let texture = Pointer::small(ctx, name, &picture);
        Pointer { icons: stands_for(name), picture, at, size, texture }
    }

    /// Its picture made [`PREVIEW`] big for the screen Pyr's on.
    fn small(ctx: &egui::Context, name: &str, picture: &image::RgbaImage) -> egui::TextureHandle {
        // (Small enough to be pixel art: kept sharp.)
        let long = picture.width().max(picture.height()).max(1);
        let k = PREVIEW * ctx.pixels_per_point() / long as f32;
        let side = |v: u32| ((v as f32 * k).round() as u32).max(1);
        if long <= 32 || k >= 1.0 {
            ctx.load_texture(format!("skin-pointer-{name}"), color_image(picture), if long <= 32 { egui::TextureOptions::NEAREST } else { egui::TextureOptions::LINEAR })
        } else {
            ctx.load_texture(format!("skin-pointer-{name}"), color_image(&resized(picture, side(picture.width()), side(picture.height()))), egui::TextureOptions::LINEAR)
        }
    }
}

/// A pointer's longer side on the screen, at most (in its pixels: Windows shows none bigger).
const MAX_POINTER: f32 = 256.0;

/// How many of a pointer's pixels make one of the screen's at 100%. (macOS takes a pointer in points, and makes it bigger
/// itself. Wayland does too, but winit is given the screen's pixels there as anywhere, and works its points out.)
fn pointer_scale(ctx: &egui::Context) -> f32 {
    if cfg!(target_os = "macos") { 1.0 } else { ctx.input(|i| i.viewport().native_pixels_per_point).unwrap_or(1.0).clamp(0.5, 4.0) }
}

pub struct Looks {
    config_dir: PathBuf,
    pub trying: Option<Trying>,
    worn: Option<Worn>,
    /// What the skin that's being made says now, with only its colors changed.
    recolored: Option<Manifest>,
    /// Why the skin wanted couldn't be put on (it's Campfire meanwhile).
    pub problem: Option<String>,
    /// How big I have a skin's pointers, in percent (`Settings::cursor_size`), and as it's being
    /// changed, before it's kept.
    pub pointer_size: u32,
    pub sizing: Option<u32>,
    /// One of Pyr's own sets of pointers that's pointed at where they're chosen (asked for again each frame it is): it's
    /// the pointer meanwhile. And the one that's up for that.
    pub try_pointer: Option<String>,
    tried: Option<(String, Vec<Pointer>)>,
    /// The picture they're all on, while they're chosen from (and a little after), and how many pixels each has there.
    sets_picture: Option<(egui::TextureHandle, u32, Instant)>,
    preview_checked: Option<Instant>,
    preview_stamp: Option<String>,
}

impl Looks {
    pub fn new(config_dir: PathBuf) -> Looks {
        // A preview Claude asked for a while ago (and never stopped) isn't put on again when
        // Pyr starts; one from the last few minutes is.
        let stamp = config_dir.join(PREVIEW_STAMP);
        let recent = std::fs::metadata(&stamp).ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_some_and(|age| age < Duration::from_secs(600));
        let preview_stamp = if recent { None } else { std::fs::read_to_string(&stamp).ok().map(|s| s.trim().to_string()) };
        Looks { config_dir, trying: None, worn: None, recolored: None, problem: None, pointer_size: 100, sizing: None, try_pointer: None, tried: None, sets_picture: None, preview_checked: None, preview_stamp }
    }

    /// The graphics card was opened again, with nothing on it: the skin (its picture, its fonts) is put on
    /// again at the next `step`.
    pub fn wear_again(&mut self) {
        self.worn = None;
    }

    /// Try `files` (a skin sent in) instead of the one in use, until `stop_trying`.
    pub fn try_on(&mut self, what: Trial, name: String, files: Vec<(String, Vec<u8>)>) {
        self.trying = Some(Trying::new(what, name, files));
    }

    /// The skin that's being made in the Studio, as it is now. (With nothing but its colors changed, nothing else of it is made anew: a big picture took a moment each time.)
    pub fn wear_made(&mut self, path: PathBuf, name: String, files: Vec<(String, Vec<u8>)>) {
        let what = Trial::Studio { path };
        let was = self.trying.as_mut().filter(|t| t.what == what);
        let rev = match was {
            Some(t) => match only_colors(&t.files, &files) {
                Some(m) => {
                    (t.files, t.name) = (files, name);
                    self.recolored = Some(m);
                    return;
                }
                None => t.rev + 1,
            },
            None => 0,
        };
        let mut t = Trying::new(what, name, files);
        t.rev = rev;
        self.trying = Some(t);
    }

    /// Its colors, and how much of its picture shows, as they're being picked: from the next frame on.
    pub fn recolor(&mut self, m: &Manifest) {
        self.recolored = Some(m.clone());
    }

    /// Back to the skin in use. (A Claude preview stays stopped until Claude sends another.)
    pub fn stop_trying(&mut self) {
        if matches!(self.trying.as_ref().map(|t| &t.what), Some(Trial::Claude { .. })) {
            let _ = std::fs::remove_file(self.config_dir.join(PREVIEW_STAMP));
        }
        self.trying = None;
    }

    /// Every frame, before the panels: picks up a preview from Claude, puts on the skin that
    /// should be on (`skin`: the id of the one in use, from settings; `outfit`: whose each of its pieces
    /// is, see `Settings::outfit`; `own`: no skin's pointer; `files_of` reads an installed one), and paints its picture.
    pub fn step(&mut self, ctx: &egui::Context, engine: &Engine, skin: &str, outfit: &[String; Piece::ALL.len()], own: bool, files_of: impl Fn(&str) -> Option<Result<Vec<(String, Vec<u8>)>, String>>) -> Option<String> {
        let mut toast = None;
        // A preview from the Claude connector (looked for every second).
        if self.preview_checked.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
            self.preview_checked = Some(Instant::now());
            let stamp = std::fs::read_to_string(self.config_dir.join(PREVIEW_STAMP)).ok().map(|s| s.trim().to_string());
            if stamp != self.preview_stamp {
                self.preview_stamp = stamp.clone();
                match stamp {
                    Some(stamp) => match pyr_engine::skins::check_folder(&self.config_dir.join(PREVIEW_DIR)) {
                        Ok((files, report)) if report.ok() => {
                            let name = report.manifest.name.clone();
                            toast = Some(format!("Trying {name} from Claude."));
                            let rev = self.trying.as_ref().filter(|t| matches!(t.what, Trial::Claude { .. })).map(|t| t.rev + 1).unwrap_or(0);
                            let mut t = Trying::new(Trial::Claude { stamp }, name, files);
                            t.rev = rev;
                            self.trying = Some(t);
                        }
                        Ok((_, report)) => toast = Some(format!("Claude's skin can't be tried yet: {}", report.problems.join(" "))),
                        Err(e) => toast = Some(format!("Claude's skin can't be tried: {e:#}")),
                    },
                    None => {
                        if matches!(self.trying.as_ref().map(|t| &t.what), Some(Trial::Claude { .. })) {
                            self.trying = None;
                        }
                    }
                }
            }
        }
        // A folder being tried: worn again when its files change (looked at every second).
        if let Some(t) = self.trying.as_mut() {
            if let Trial::Folder { path } = &t.what {
                if t.checked.is_none_or(|c| c.elapsed() > Duration::from_secs(1)) {
                    t.checked = Some(Instant::now());
                    let now = stamps(path, &t.files);
                    if now != t.seen {
                        t.seen = now;
                        match pyr_engine::skins::check_folder(path) {
                            Ok((files, report)) if report.ok() => {
                                t.name = report.manifest.name.clone();
                                t.author = report.manifest.author.trim().to_string();
                                t.seen = stamps(path, &files);
                                t.files = files;
                                t.rev += 1;
                            }
                            Ok((_, report)) => toast = Some(format!("Your skin's latest change can't be worn yet: {}", report.problems.join(" "))),
                            Err(e) => toast = Some(format!("Your skin's folder can't be read: {e:#}")),
                        }
                    }
                }
            }
        }
        // What should be on. (One being tried is worn whole, but for the pointer of someone who
        // wants their own.)
        let want = match &self.trying {
            Some(t) => format!("try:{:?}:{}:{own}", t.what, t.rev),
            None if outfit.iter().all(String::is_empty) => String::new(),
            None => format!("skin:{skin}:{}", outfit.join(",")),
        };
        if self.worn.as_ref().is_none_or(|w| w.what != want) {
            self.problem = None;
            let ready = match &self.trying {
                Some(t) => Read::new(t.files.clone()).and_then(|r| Ready::new(|p| (p != Piece::Cursor || !own).then_some(&r))),
                None => {
                    let read = |id: &str| files_of(id).unwrap_or_else(|| Err("it isn't installed".into())).and_then(Read::new);
                    let mut skins: Vec<(&str, Read)> = Vec::new();
                    let mut without: Vec<&str> = Vec::new();
                    let mut wrong = None;
                    for id in outfit.iter().map(String::as_str).filter(|id| !id.is_empty()) {
                        if wrong.is_some() || without.contains(&id) || skins.iter().any(|(i, _)| *i == id) {
                            continue;
                        }
                        match read(id) {
                            Ok(r) => skins.push((id, r)),
                            Err(e) if id == skin => wrong = Some(e),
                            // A borrowed piece that can't be had doesn't cost the rest.
                            Err(e) => {
                                toast = Some(format!("A piece borrowed from another skin couldn't be put on: {e}"));
                                without.push(id);
                            }
                        }
                    }
                    match wrong {
                        Some(e) => Err(e),
                        None => {
                            let of = |id: &str| skins.iter().find(|(i, _)| *i == id).map(|(_, r)| r);
                            let from = |p: Piece| outfit.get(p as usize).and_then(|id| of(id));
                            Ready::new(from).or_else(|e| {
                                // One of the pictures or sounds borrowed can't be read: the skin by itself.
                                if of(skin).is_none() || outfit.iter().all(|id| id == skin || id.is_empty()) {
                                    return Err(e);
                                }
                                toast = Some(format!("A piece borrowed from another skin couldn't be put on: {e}"));
                                Ready::new(|p| from(p).filter(|_| outfit[p as usize] == skin))
                            })
                        }
                    }
                }
            };
            match ready {
                Ok(r) => self.put_on(ctx, engine, r),
                Err(e) => {
                    self.put_on(ctx, engine, Ready { palette: None, look: None, picture: None, fonts: None, sounds: Vec::new(), pointers: Vec::new(), visualizer: None });
                    toast = Some(if self.trying.is_some() { format!("That skin couldn't be put on: {e}") } else { format!("Your skin couldn't be put on: {e}") });
                    self.problem = Some(e);
                }
            }
            if let Some(w) = &mut self.worn {
                w.what = want;
            }
        }
        if let Some(m) = self.recolored.take().filter(|_| matches!(self.trying.as_ref().map(|t| &t.what), Some(Trial::Studio { .. }))) {
            theme::set_palette(Some(m.palette()));
            let picture = self.picture().is_some();
            if let Some(b) = m.background.as_ref().filter(|_| picture) {
                theme::set_picture(b.show, b.whole_window());
            }
            theme::apply_style(ctx);
        }
        self.try_on_pointer(ctx);
        self.size_pointers(ctx);
        self.paint(ctx);
        toast
    }

    /// The picture with all of Pyr's own sets of pointers, to choose from (cursor_sets.rs), each `side` points big.
    pub fn sets_picture(&mut self, ctx: &egui::Context, side: f32) -> Option<egui::TextureHandle> {
        let px = ((side * ctx.pixels_per_point()).round() as u32).max(1);
        if self.sets_picture.as_ref().is_none_or(|p| p.1 != px) {
            let img = image::load_from_memory(crate::cursor_sets::ALL_PICTURE).ok()?.to_rgba8();
            let across = 2 * crate::cursor_sets::ACROSS as u32;
            let was = img.width() / across;
            let img = if px < was { resized(&img, px * across, px * (img.height() / was)) } else { img };
            self.sets_picture = Some((ctx.load_texture("cursor-sets", color_image(&img), egui::TextureOptions::LINEAR), px, Instant::now()));
        }
        let (t, _, seen) = self.sets_picture.as_mut()?;
        *seen = Instant::now();
        Some(t.clone())
    }

    /// Puts up the pointers being tried on, or takes them off again.
    fn try_on_pointer(&mut self, ctx: &egui::Context) {
        if self.sets_picture.as_ref().is_some_and(|(.., seen)| seen.elapsed() > Duration::from_secs(10)) {
            self.sets_picture = None;
        }
        let want = self.try_pointer.take();
        if want.as_ref() == self.tried.as_ref().map(|t| &t.0) {
            return;
        }
        self.tried = want.and_then(|id| {
            let r = Read::new(crate::cursor_sets::files(&id)?).and_then(|r| Ready::new(|p| (p == Piece::Cursor).then_some(&r))).ok()?;
            Some((id, r.pointers.into_iter().map(|(name, picture, at, size)| Pointer::new(ctx, name, picture, at, size)).collect()))
        });
        if let Some(w) = &mut self.worn {
            w.pointers_at = 0.0;
        }
    }

    /// Puts on what's ready, in place of all that was on (what it hasn't is Campfire's).
    fn put_on(&mut self, ctx: &egui::Context, engine: &Engine, r: Ready) {
        let had_fonts = self.worn.as_ref().is_some_and(|w| w.fonts);
        theme::set_palette(r.palette);
        theme::set_look(r.look.as_ref());
        let picture = match r.picture {
            Some((image, show, whole_window)) => {
                theme::set_picture(show, whole_window);
                Some(ctx.load_texture("skin-picture", image, egui::TextureOptions::LINEAR))
            }
            None => {
                theme::set_picture(0.0, false);
                None
            }
        };
        theme::apply_style(ctx);
        let fonts = r.fonts.is_some();
        if fonts || had_fonts {
            theme::install_fonts(ctx, r.fonts);
        }
        engine.set_skin_sounds(r.sounds);
        crate::meter::wear(r.visualizer.as_ref());
        let pointers = r.pointers.into_iter().map(|(name, picture, at, size)| Pointer::new(ctx, name, picture, at, size)).collect();
        self.worn = Some(Worn { what: String::new(), picture, fonts, pointers, pointers_at: 0.0, first: None, small_at: ctx.pixels_per_point() });
    }

    /// Hands the pointers over at the size I want on the screen Pyr's on (again when either changes).
    fn size_pointers(&mut self, ctx: &egui::Context) {
        let Some(w) = &mut self.worn else { return };
        // (On another screen, or zoomed: a point's not as big as it was.)
        let ppp = ctx.pixels_per_point();
        if w.small_at != ppp {
            w.small_at = ppp;
            for (i, p) in w.pointers.iter_mut().enumerate() {
                p.texture = Pointer::small(ctx, &i.to_string(), &p.picture);
            }
        }
        let mine = self.sizing.unwrap_or(self.pointer_size).clamp(*Settings::CURSOR_SIZE.start(), *Settings::CURSOR_SIZE.end());
        let screens = pointer_scale(ctx);
        let scale = screens * mine as f32 / 100.0;
        if w.pointers_at == scale {
            return;
        }
        w.pointers_at = scale;
        // (Neither side under a point: Wayland closes a program that shows a pointer with no width.)
        let made = |p: &Pointer| at_size(&p.picture, p.at, (p.size * scale).round().clamp(8.0, MAX_POINTER), screens.ceil() as u32);
        w.first = w.pointers.first().map(|p| ctx.load_texture("pointer-as-it-is", color_image(&made(p).0), egui::TextureOptions::LINEAR));
        let up = self.tried.as_ref().map_or(&w.pointers, |t| &t.1);
        eframe::cursors::set(
            up.iter()
                .map(|p| {
                    let (img, at) = made(p);
                    eframe::cursors::Pointer { icons: p.icons, size: [img.width() as u16, img.height() as u16], rgba: img.into_raw(), at }
                })
                .collect(),
        );
    }

    /// The picture behind the chat, if there's one now.
    pub fn picture(&self) -> Option<&egui::TextureHandle> {
        self.worn.as_ref()?.picture.as_ref()
    }

    /// The first of the pointers worn now, as it is on the screen: a pixel of it is one of the screen's.
    pub fn pointer_shown(&self) -> Option<egui::TextureHandle> {
        self.worn.as_ref()?.first.clone()
    }

    /// The pointers worn now, to show.
    pub fn pointers(&self) -> impl Iterator<Item = &egui::TextureHandle> {
        self.worn.iter().flat_map(|w| w.pointers.iter().map(|p| &p.texture))
    }

    /// The skin's picture over the whole window, under everything (the panels' colors let it
    /// show through where it should: see `theme::panel`).
    fn paint(&self, ctx: &egui::Context) {
        let Some(tex) = self.worn.as_ref().and_then(|w| w.picture.as_ref()) else { return };
        let screen = ctx.content_rect();
        let [w, h] = tex.size();
        if w == 0 || h == 0 || screen.width() <= 0.0 {
            return;
        }
        // Cover the window, cut evenly from both sides of the longer way.
        let (sw, sh) = (screen.width(), screen.height());
        let scale = (sw / w as f32).max(sh / h as f32);
        let (cw, ch) = (sw / scale / w as f32, sh / scale / h as f32);
        let uv = Rect::from_min_max(pos2((1.0 - cw) / 2.0, (1.0 - ch) / 2.0), pos2((1.0 + cw) / 2.0, (1.0 + ch) / 2.0));
        let p = ctx.layer_painter(egui::LayerId::background());
        // (Under one that's see-through there's the skin's own color, and not the black of the window's.)
        p.rect_filled(screen, 0.0, crate::theme::MAIN());
        p.image(tex.id(), screen, uv, Color32::WHITE);
    }

    /// Something's being tried: its name and author (for the banner that says so and takes it
    /// off), and where it's from.
    pub fn trying_name(&self) -> Option<(&str, &str, &Trial)> {
        self.trying.as_ref().map(|t| (t.name.as_str(), t.author.as_str(), &t.what))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arrow(side: u32) -> image::RgbaImage {
        image::RgbaImage::from_fn(side, side, |x, y| if x <= y && y < side * 3 / 4 { image::Rgba([255, 120, 60, 255]) } else { image::Rgba([0, 0, 0, 0]) })
    }

    fn a_skin(json: &str, more: Vec<(&str, Vec<u8>)>) -> Read {
        let mut files = vec![("skin.json".to_string(), json.as_bytes().to_vec())];
        files.extend(more.into_iter().map(|(p, b)| (p.to_string(), b)));
        Read::new(files).unwrap()
    }

    fn png(img: &image::RgbaImage) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    /// With its colors alone changed, or how much of its picture shows, nothing else of a skin is made anew. Anything else, and it is.
    #[test]
    fn a_skin_thats_only_recolored_is_known() {
        let f = |json: &str, more: &[u8]| vec![("skin.json".to_string(), json.as_bytes().to_vec()), ("b.png".to_string(), more.to_vec())];
        let was = f(r##"{ "name": "A", "colors": { "ember": "#ff0000" }, "background": { "file": "b.png", "show": 0.3 } }"##, b"x");
        let now = f(r##"{ "name": "A", "colors": { "ember": "#00ff00", "main": "#101010" }, "background": { "file": "b.png", "show": 0.5, "under": "window" } }"##, b"x");
        let m = only_colors(&was, &now).unwrap();
        assert_eq!((m.palette()[13], m.background.map(|b| (b.show, b.whole_window()))), ([0, 255, 0], Some((0.5, true))));
        assert!(only_colors(&was, &f(std::str::from_utf8(&now[0].1).unwrap(), b"another picture")).is_none());
        assert!(only_colors(&was, &f(r##"{ "name": "A", "colors": { "ember": "#ff0000" }, "background": { "file": "b.png" }, "look": { "corners": 0 } }"##, b"x")).is_none());
        assert!(only_colors(&was, &f("{", b"x")).is_none());
    }

    #[test]
    fn each_piece_comes_from_its_own_skin() {
        let red = a_skin(r##"{ "name": "Red", "version": "1", "colors": { "ember": "#d4202c" }, "look": { "corners": 0 } }"##, vec![]);
        let mouse = a_skin(r#"{ "name": "Mouse", "version": "1", "cursors": { "normal": { "file": "n.png", "at": [0, 0] } } }"#, vec![("n.png", png(&arrow(64)))]);
        let r = Ready::new(|p| match p {
            Piece::Cursor => Some(&mouse),
            Piece::Shapes => None,
            _ => Some(&red),
        })
        .unwrap();
        assert_eq!(r.palette.unwrap()[13], [0xd4, 0x20, 0x2c]);
        assert!(r.look.is_none(), "turned off");
        assert_eq!(r.pointers.len(), 1);
        // A skin without a piece leaves it Pyr's own, whoever's asked.
        assert!(Ready::new(|_| Some(&mouse)).unwrap().palette.is_none());
    }

    #[test]
    fn a_pointer_has_to_be_seen_where_it_clicks() {
        assert!(can_be_seen(&arrow(32), [0, 0]));
        assert!(!can_be_seen(&arrow(32), [31, 31]), "clicks away from it");
        assert!(!can_be_seen(&image::RgbaImage::new(32, 32), [0, 0]), "nothing there");
    }

    #[test]
    fn a_pointer_is_made_for_the_screen() {
        let (same, at) = at_size(&arrow(32), [4, 2], 32.0, 1);
        assert_eq!((same.dimensions(), at), ((32, 32), [4, 2]));
        let (twice, at) = at_size(&arrow(32), [4, 2], 64.0, 1);
        assert_eq!((twice.dimensions(), at), ((64, 64), [9, 5]));
        let (small, _) = at_size(&arrow(128), [0, 0], 48.0, 1);
        assert_eq!(small.dimensions(), (48, 48));
        // No dark edge: every pixel that shows is still the arrow's color.
        assert!(small.pixels().filter(|p| p[3] > 40).all(|p| p[0] > 235), "a dark fringe");
        // (A bare line of a pointer: at least a point across, on a screen that's three pixels to one.)
        let (thin, at) = at_size(&image::RgbaImage::new(1, 24), [0, 12], 32.0, 3);
        assert!(thin.dimensions() == (3, 32) && at[0] < 3 && at[1] == 16);
        let (wide, at) = at_size(&image::RgbaImage::new(64, 32), [63, 31], 32.0, 1);
        assert_eq!((wide.dimensions(), at), ((32, 16), [31, 15]));
    }
}
