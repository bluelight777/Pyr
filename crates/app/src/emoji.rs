//! Color emoji, like Discord: Twemoji pictures (graphics CC-BY 4.0 by Twitter/X and
//! contributors) drawn over the space text layout leaves for them, plus each server's own
//! uploaded emoji (written `<:name:id>` in messages, `<a:name:id>` when animated).
//!
//! The text keeps the real characters (so copy and paste work); they're set in one of two
//! placeholder fonts — "blank" for the first character of an emoji (1em wide, invisible) and
//! "zero" for the rest (no width) — and the picture is painted where the blank one landed.
//! See `scripts/make-emoji.py` for how the assets are made, and `scripts/pack-emoji.py`.
//!
//! Only the emoji that have been drawn are in memory (0.16.24): each picture's unpacked when it's first
//! wanted and put on a sheet (`Sheets`). All 3,720 of them were, from the start: 35 MB.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};

use eframe::egui::{self, Color32, FontFamily, FontId, Pos2, Rect, pos2};
use serde::Deserialize;

static INDEX: &[u8] = include_bytes!("../assets/emoji/index.json");
/// Every emoji's picture by itself (scripts/pack-emoji.py packs them, and says how).
static CELLS: &[u8] = include_bytes!("../assets/emoji/cells.bin");
pub static BLANK_TTF: &[u8] = include_bytes!("../assets/emoji/blank.ttf");
pub static ZERO_TTF: &[u8] = include_bytes!("../assets/emoji/zero.ttf");

/// Emoji are this much bigger than the text around them (22px on 16px text in Discord).
pub const SCALE: f32 = 1.375;
/// A message that's only emoji (up to this many) shows them big.
pub const JUMBO_MAX: usize = 27;
pub const JUMBO_SIZE: f32 = 48.0;

pub fn blank_family() -> FontFamily {
    FontFamily::Name("emoji-blank".into())
}
pub fn zero_family() -> FontFamily {
    FontFamily::Name("emoji-zero".into())
}

#[derive(Deserialize)]
struct RawIndex {
    cell: u32,
    files: Vec<String>,
    text_default: Vec<String>,
    groups: Vec<Group>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Group {
    pub name: String,
    pub items: Vec<Item>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Item {
    /// The emoji itself.
    pub e: String,
    /// Its name ("grinning face").
    pub n: String,
    /// Twemoji key (atlas cell lookup).
    pub k: String,
    /// Shortcodes, without colons ("grinning").
    #[serde(default)]
    pub s: Vec<String>,
    /// The five skin tones: (emoji, key).
    #[serde(default)]
    pub t: Option<Vec<(String, String)>>,
}

impl Item {
    /// This emoji in a skin tone (0 = default, 1–5), if it has them.
    pub fn toned(&self, tone: u8) -> (&str, &str) {
        match (&self.t, tone) {
            (Some(t), 1..=5) => (&t[tone as usize - 1].0, &t[tone as usize - 1].1),
            _ => (&self.e, &self.k),
        }
    }
}

pub struct Data {
    /// How many pixels an emoji's picture is on a side.
    pub cell: u32,
    cells: HashMap<String, u16>,
    text_default: HashSet<String>,
    first: HashSet<char>,
    pub groups: Vec<Group>,
    /// Shortcode → (group, item).
    pub by_short: HashMap<String, (usize, usize)>,
}

pub fn data() -> &'static Data {
    static D: OnceLock<Data> = OnceLock::new();
    D.get_or_init(|| {
        let raw: RawIndex = serde_json::from_slice(INDEX).expect("emoji index is valid");
        let mut cells = HashMap::new();
        let mut first = HashSet::new();
        for (i, f) in raw.files.iter().enumerate() {
            cells.insert(f.clone(), i as u16);
            // Twemoji keeps the emoji selector (fe0f) in some names; text is matched without.
            let bare: Vec<&str> = f.split('-').filter(|p| *p != "fe0f").collect();
            cells.entry(bare.join("-")).or_insert(i as u16);
            if let Some(c) = f.split('-').next().and_then(|h| u32::from_str_radix(h, 16).ok()).and_then(char::from_u32) {
                first.insert(c);
            }
        }
        let mut by_short = HashMap::new();
        for (g, grp) in raw.groups.iter().enumerate() {
            for (i, it) in grp.items.iter().enumerate() {
                for s in &it.s {
                    by_short.entry(s.clone()).or_insert((g, i));
                }
            }
        }
        Data {
            cell: raw.cell,
            cells,
            text_default: raw.text_default.into_iter().collect(),
            first,
            groups: raw.groups,
            by_short,
        }
    })
}

/// One emoji found in text.
#[derive(Clone, Debug, PartialEq)]
pub enum EmojiRef {
    /// A Twemoji atlas cell.
    Unicode(u16),
    /// A server's own emoji: (name, file id, animated).
    Custom { name: String, id: String, animated: bool },
}

fn key_of(chars: &[char]) -> String {
    chars.iter().filter(|c| **c != '\u{fe0f}').map(|c| format!("{:x}", *c as u32)).collect::<Vec<_>>().join("-")
}

/// An emoji's name, as it's typed (":fire:").
pub fn short_name(emoji: &str) -> Option<String> {
    let one = |it: &&Item| it.e == emoji || it.t.as_ref().is_some_and(|t| t.iter().any(|t| t.0 == emoji));
    data().groups.iter().flat_map(|g| &g.items).find(one).and_then(|it| it.s.first()).map(|s| format!(":{s}:"))
}

/// The atlas cell for an emoji written as text (if it's one).
pub fn cell_of(s: &str) -> Option<u16> {
    let chars: Vec<char> = s.chars().collect();
    match match_at(&chars, 0) {
        Some((n, EmojiRef::Unicode(c))) if n == chars.len() => Some(c),
        _ => None,
    }
}

/// The emoji starting at `chars[i]`, if any: how many chars it spans and what it is.
pub fn match_at(chars: &[char], i: usize) -> Option<(usize, EmojiRef)> {
    let c = *chars.get(i)?;
    if c == '<' {
        return custom_at(chars, i);
    }
    let d = data();
    if !d.first.contains(&c) {
        return None;
    }
    let max = (chars.len() - i).min(14);
    for len in (1..=max).rev() {
        let seq = &chars[i..i + len];
        if seq.last() == Some(&'\u{fe0f}') && len > 1 {
            // Counted below as trailing.
            continue;
        }
        let key = key_of(seq);
        let Some(&cell) = d.cells.get(&key) else { continue };
        let mut end = i + len;
        let has_fe0f = chars.get(end) == Some(&'\u{fe0f}') || seq.contains(&'\u{fe0f}');
        // Characters like ❤ or © are plain text unless followed by the emoji selector.
        if !key.contains('-') && d.text_default.contains(&key) && !has_fe0f {
            return None;
        }
        // Digits, # and * are only emoji as keycaps.
        if len == 1 && (c.is_ascii()) {
            return None;
        }
        while chars.get(end) == Some(&'\u{fe0f}') {
            end += 1;
        }
        return Some((end - i, EmojiRef::Unicode(cell)));
    }
    None
}

/// `<:name:id>` or `<a:name:id>`.
fn custom_at(chars: &[char], i: usize) -> Option<(usize, EmojiRef)> {
    let rest: String = chars[i..chars.len().min(i + 110)].iter().collect();
    let close = rest.find('>')?;
    let inner = &rest[1..close];
    let (animated, inner) = match inner.strip_prefix("a:") {
        Some(r) => (true, r),
        None => (false, inner.strip_prefix(':')?),
    };
    let (name, id) = inner.split_once(':')?;
    let ok_name = (2..=32).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let ok_id = (8..=80).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if !(ok_name && ok_id) {
        return None;
    }
    Some((rest[..=close].chars().count(), EmojiRef::Custom { name: name.into(), id: id.into(), animated }))
}

/// A name that starts with an emoji ("📜 Rules"): the emoji, and the rest of the name without
/// the spaces after it. A symbol that's text unless marked as emoji (⚔, ♠ typed without the
/// marker) counts too, and is drawn as the emoji, so every channel's emoji is the same size
/// and its name starts in the same place (bug report #6).
pub fn split_lead(name: &str) -> (Option<EmojiRef>, &str) {
    let chars: Vec<char> = name.chars().collect();
    let Some(&first) = chars.first() else { return (None, name) };
    let found = match_at(&chars, 0).or_else(|| {
        // Marked as emoji, it's one: take it as that (one char).
        let marked = [first, '\u{fe0f}'];
        match match_at(&marked, 0) {
            Some((2, e @ EmojiRef::Unicode(_))) if !first.is_ascii() => Some((1, e)),
            _ => None,
        }
    });
    match found {
        Some((n, e)) => {
            let at = name.char_indices().nth(n).map(|(i, _)| i).unwrap_or(name.len());
            (Some(e), name[at..].trim_start())
        }
        None => (None, name),
    }
}

/// How wide the place for a leading emoji is (see [`split_lead`]), and the gap after it, for
/// text of size `size`.
pub fn lead_slot(size: f32) -> (f32, f32) {
    ((size * SCALE).round(), (size * 0.4).round())
}

/// Every emoji in `text`: (char index, char count, emoji).
pub fn find_all(text: &str) -> Vec<(usize, usize, EmojiRef)> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if let Some((n, e)) = match_at(&chars, i) {
            out.push((i, n, e));
            i += n;
        } else {
            i += 1;
        }
    }
    out
}

/// A message that's nothing but (a few) emoji and spaces: shown big.
pub fn is_jumbo(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let found = find_all(text);
    if found.is_empty() || found.len() > JUMBO_MAX {
        return false;
    }
    let covered: usize = found.iter().map(|f| f.1).sum();
    let spaces = chars.iter().filter(|c| c.is_whitespace()).count();
    covered + spaces == chars.len()
}

/// Text formats holding the space for an emoji at text size `size`.
pub fn formats(size: f32) -> (egui::text::TextFormat, egui::text::TextFormat) {
    let s = size;
    let mut lead = egui::text::TextFormat::simple(FontId::new(s, blank_family()), Color32::TRANSPARENT);
    lead.valign = egui::Align::Center;
    let mut rest = egui::text::TextFormat::simple(FontId::new(s, zero_family()), Color32::TRANSPARENT);
    rest.valign = egui::Align::Center;
    (lead, rest)
}

/// Where each emoji (by its first char index) ended up in a laid-out galley.
pub fn placed(galley: &egui::Galley, starts: &[usize]) -> Vec<Rect> {
    let mut want: Vec<(usize, usize)> = starts.iter().copied().enumerate().map(|(n, s)| (s, n)).collect();
    want.sort();
    let mut out = vec![Rect::NOTHING; starts.len()];
    let mut idx = 0usize;
    let mut w = 0usize;
    for row in &galley.rows {
        for g in &row.glyphs {
            while w < want.len() && want[w].0 < idx {
                w += 1;
            }
            if w < want.len() && want[w].0 == idx {
                let size = g.advance_width;
                let cy = row.pos.y + row.size.y / 2.0;
                let x = row.pos.x + g.pos.x;
                // A hair of space around each, like Discord.
                let r = Rect::from_min_max(pos2(x, cy - size / 2.0), pos2(x + size, cy + size / 2.0));
                out[want[w].1] = r.shrink(size * 0.045);
                w += 1;
            }
            idx += 1;
        }
        if row.ends_with_newline {
            idx += 1;
        }
    }
    out
}

// ------------------------------------------------------------------ the pictures

/// Emoji on a sheet: across, and down.
const ACROSS: usize = 16;
const DOWN: usize = 8;
/// Pictures unpacked in one frame at most (a few milliseconds of them: the picker opened, a page of
/// them at once); the rest are there in the next.
const UNPACK_PER_FRAME: usize = 64;

/// The emoji drawn so far, on textures of `ACROSS` by `DOWN` of them.
#[derive(Default)]
struct Sheets {
    /// Where each is: its sheet and its place there (`None`: it couldn't be unpacked).
    at: HashMap<u16, Option<(usize, usize)>>,
    sheets: Vec<egui::TextureHandle>,
    /// Places taken on the last sheet.
    taken: usize,
    /// Unpacked in this frame.
    pass: (u64, usize),
}

/// The graphics card was opened again, with nothing on it: the emoji are put on new sheets as they're
/// shown.
pub fn forget(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Arc<Mutex<Sheets>>>(egui::Id::new("emoji-sheets")));
}

/// Emoji `cell`'s picture as it's packed (WebP, nothing lost).
fn packed(cell: u16) -> Option<&'static [u8]> {
    let n = |i: usize| CELLS.get(i * 4..i * 4 + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let i = cell as usize;
    (i < n(0)?).then(|| CELLS.get(n(1 + i)?..n(2 + i)?)).flatten()
}

fn unpacked(cell: u16) -> Option<egui::ColorImage> {
    let img = image::load_from_memory_with_format(packed(cell)?, image::ImageFormat::WebP).ok()?.to_rgba8();
    let side = data().cell;
    (img.dimensions() == (side, side)).then(|| egui::ColorImage::from_rgba_unmultiplied([side as usize; 2], img.as_raw()))
}

/// Emoji `cell`'s picture: the texture it's on and where (`None`: it's there in the next frame).
///
/// Half a pixel in from each side of its place: the emoji sit edge to edge on the sheet and most touch
/// their place's edge, so smooth sampling right at the edge would blend in the emoji beside it, thin
/// lines around the picture.
fn picture(ctx: &egui::Context, cell: u16) -> Option<(egui::TextureId, Rect)> {
    let all = ctx.data_mut(|d| d.get_temp_mut_or_default::<Arc<Mutex<Sheets>>>(egui::Id::new("emoji-sheets")).clone());
    let mut all = all.lock().unwrap_or_else(|e| e.into_inner());
    let side = data().cell as usize;
    let place = match all.at.get(&cell) {
        Some(p) => (*p)?,
        None => {
            let pass = ctx.cumulative_pass_nr();
            if all.pass.0 != pass {
                all.pass = (pass, 0);
            }
            if all.pass.1 >= UNPACK_PER_FRAME {
                ctx.request_repaint();
                return None;
            }
            all.pass.1 += 1;
            let Some(img) = unpacked(cell) else {
                all.at.insert(cell, None);
                return None;
            };
            if all.sheets.is_empty() || all.taken == ACROSS * DOWN {
                let blank = egui::ColorImage::filled([ACROSS * side, DOWN * side], Color32::TRANSPARENT);
                let t = ctx.load_texture(format!("emoji-{}", all.sheets.len()), blank, egui::TextureOptions::LINEAR);
                all.sheets.push(t);
                all.taken = 0;
            }
            let (sheet, i) = (all.sheets.len() - 1, all.taken);
            all.taken += 1;
            all.sheets[sheet].set_partial([i % ACROSS * side, i / ACROSS * side], img, egui::TextureOptions::LINEAR);
            all.at.insert(cell, Some((sheet, i)));
            (sheet, i)
        }
    };
    let (w, h, cs) = ((ACROSS * side) as f32, (DOWN * side) as f32, side as f32);
    let (c, r) = ((place.1 % ACROSS) as f32, (place.1 / ACROSS) as f32);
    let uv = Rect::from_min_max(
        pos2((c * cs + 0.5) / w, (r * cs + 0.5) / h),
        pos2(((c + 1.0) * cs - 0.5) / w, ((r + 1.0) * cs - 0.5) / h),
    );
    Some((all.sheets[place.0].id(), uv))
}

/// Draws one emoji filling `rect`. `custom` turns a server emoji's file id into a texture.
pub fn paint(
    painter: &egui::Painter,
    rect: Rect,
    e: &EmojiRef,
    custom: &mut dyn FnMut(&str) -> Option<egui::TextureId>,
) {
    paint_faded(painter, rect, e, custom, 1.0);
}

/// `paint`, see-through by `alpha` (0 to 1), for emoji that fade away.
pub fn paint_faded(
    painter: &egui::Painter,
    rect: Rect,
    e: &EmojiRef,
    custom: &mut dyn FnMut(&str) -> Option<egui::TextureId>,
    alpha: f32,
) {
    let tint = Color32::WHITE.gamma_multiply(alpha.clamp(0.0, 1.0));
    match e {
        EmojiRef::Unicode(cell) => {
            if let Some((t, uv)) = picture(painter.ctx(), *cell) {
                // A plain textured quad: egui's image shape adds a soft half-pixel rim whose
                // texture coordinates reach past this place into the next emoji on the sheet.
                let mut mesh = egui::Mesh::with_texture(t);
                mesh.add_rect_with_uv(rect, uv, tint);
                painter.add(egui::Shape::mesh(mesh));
            }
        }
        EmojiRef::Custom { id, .. } => {
            if let Some(t) = custom(id) {
                painter.image(t, rect, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), tint);
            } else {
                painter.rect_filled(rect.shrink(rect.width() * 0.15), 4.0, Color32::from_white_alpha((14.0 * alpha.clamp(0.0, 1.0)) as u8));
            }
        }
    }
}

/// An emoji as a widget (picker cells, reactions).
pub fn widget(
    ui: &mut egui::Ui,
    size: f32,
    e: &EmojiRef,
    custom: &mut dyn FnMut(&str) -> Option<egui::TextureId>,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
    paint(ui.painter(), rect, e, custom);
    resp
}

/// Text with color emoji, laid out and drawn (one line or wrapped).
pub fn label(
    ui: &mut egui::Ui,
    text: &str,
    font: FontId,
    color: Color32,
    wrap: Option<f32>,
    custom: &mut dyn FnMut(&str) -> Option<egui::TextureId>,
) -> egui::Response {
    label_job(ui, text, font, color, wrap, false, custom)
}

/// `label` on one line at most `width` wide, cut with "…" (a reply's preview of a message).
pub fn label_line(
    ui: &mut egui::Ui,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
    custom: &mut dyn FnMut(&str) -> Option<egui::TextureId>,
) -> egui::Response {
    label_job(ui, text, font, color, Some(width), true, custom)
}

/// A channel's name in a row of widgets: its leading emoji (if any) in a place of its own, then
/// the rest on one line (cut short to `width` when given), as the channel list shows it.
pub fn name_line(
    ui: &mut egui::Ui,
    name: &str,
    font: FontId,
    color: Color32,
    width: Option<f32>,
    custom: &mut dyn FnMut(&str) -> Option<egui::TextureId>,
) {
    let (lead, title) = split_lead(name);
    let mut width = width;
    if let Some(e) = lead {
        let (w, gap) = lead_slot(font.size);
        let (r, _) = ui.allocate_exact_size(egui::vec2(w, w), egui::Sense::hover());
        paint(ui.painter(), r, &e, custom);
        ui.add_space((gap - ui.spacing().item_spacing.x).max(0.0));
        width = width.map(|x| (x - w - gap).max(20.0));
    }
    if title.is_empty() {
        return;
    }
    match width {
        Some(w) => label_line(ui, title, font, color, w, custom),
        None => label(ui, title, font, color, None, custom),
    };
}

/// `text` with its emoji taken out (and the spaces they leave tidied up): for places that
/// show plain text only, like the message box's hint.
pub fn without_emoji(text: &str) -> String {
    let found = find_all(text);
    if found.is_empty() {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    for (start, n, _) in found {
        out.extend(&chars[i..start]);
        i = start + n;
    }
    out.extend(&chars[i..]);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Words with their color emoji, laid out: how much room they take, to be drawn once their place is known.
pub struct Laid {
    galley: Arc<egui::Galley>,
    found: Vec<(usize, usize, EmojiRef)>,
}

impl Laid {
    /// `text` in lines at most `width` wide, `rows` of them at most (cut with "…" past them).
    pub fn new(p: &egui::Painter, text: &str, font: FontId, color: Color32, width: f32, rows: usize) -> Laid {
        let (mut job, found) = job_of(text, font, color, Some(width), false);
        (job.wrap.max_rows, job.wrap.overflow_character) = (rows, Some('…'));
        Laid { galley: p.layout_job(job), found }
    }

    pub fn size(&self) -> egui::Vec2 {
        self.galley.size()
    }

    /// Whether not all of it fit.
    pub fn cut(&self) -> bool {
        self.galley.elided
    }

    /// How tall its first line is.
    pub fn first_line(&self) -> f32 {
        self.galley.rows.first().map_or(0.0, |r| r.row.size.y)
    }

    /// Drawn with its top left corner at `at`.
    pub fn paint(&self, p: &egui::Painter, at: Pos2) {
        self.paint_with(p, at, &mut |_| None);
    }

    /// The same, with a server's own emoji (`custom`: a texture by its file's id).
    pub fn paint_with(&self, p: &egui::Painter, at: Pos2, custom: &mut dyn FnMut(&str) -> Option<egui::TextureId>) {
        let starts: Vec<usize> = self.found.iter().map(|f| f.0).collect();
        p.galley(at, self.galley.clone(), Color32::WHITE);
        for (r, f) in placed(&self.galley, &starts).into_iter().zip(&self.found) {
            if r.is_positive() {
                paint(p, r.translate(at.to_vec2()), &f.2, custom);
            }
        }
    }
}

/// How wide `text` is on one line (emoji and all), as `paint_text` would draw it.
pub fn text_width(painter: &egui::Painter, text: &str, font: FontId) -> f32 {
    let (job, _) = job_of(text, font, Color32::WHITE, None, true);
    painter.layout_job(job).size().x
}

/// How far below the middle of a line of `font` the middle of its capital letters is (cap
/// height to baseline), in points: what to move text up by to center its letters.
pub fn cap_offset(painter: &egui::Painter, font: &FontId) -> f32 {
    let galley = painter.layout_no_wrap("H".into(), font.clone(), Color32::WHITE);
    let Some(row) = galley.rows.first() else { return 0.0 };
    let Some(g) = row.row.glyphs.first() else { return 0.0 };
    if g.uv_rect.size.y <= 0.0 {
        return 0.0;
    }
    let top = row.pos.y + g.pos.y + g.uv_rect.offset.y;
    let bottom = top + g.uv_rect.size.y;
    let off = (top + bottom) / 2.0 - galley.rect.center().y;
    // (Bounded: a font that misreports shouldn't throw text off its row.)
    off.clamp(-font.size * 0.3, font.size * 0.3)
}

/// Like `Painter::text`, with color emoji: on one line, cut with "…" past `max_width`
/// (a channel's name in the list). Where it went.
pub fn paint_text(
    painter: &egui::Painter,
    pos: Pos2,
    anchor: egui::Align2,
    text: &str,
    font: FontId,
    color: Color32,
    max_width: Option<f32>,
) -> Rect {
    // (Development builds' A/B: PYR_DEV_LINE_BOX_CENTER set centers by the line box, as before.)
    // Centered on a line: by the letters themselves (the middle of a capital), not the font's
    // line box, whose middle sits higher or lower than the letters by the font (so names line up
    // with the icon or picture beside them, whatever the skin's font).
    static OFF: OnceLock<bool> = OnceLock::new();
    let off = *OFF.get_or_init(|| std::env::var_os("PYR_DEV_LINE_BOX_CENTER").is_some());
    let pos = if anchor.y() == egui::Align::Center && !off { pos2(pos.x, pos.y - cap_offset(painter, &font)) } else { pos };
    let (job, found) = job_of(text, font, color, max_width, true);
    let galley = painter.layout_job(job);
    let rect = anchor.anchor_size(pos, galley.size());
    let starts: Vec<usize> = found.iter().map(|f| f.0).collect();
    let spots = placed(&galley, &starts);
    painter.galley(rect.min, galley, color);
    for (r, f) in spots.into_iter().zip(&found) {
        if r.is_positive() {
            paint(painter, r.translate(rect.min.to_vec2()), &f.2, &mut |_| None);
        }
    }
    rect
}

fn label_job(
    ui: &mut egui::Ui,
    text: &str,
    font: FontId,
    color: Color32,
    wrap: Option<f32>,
    one_line: bool,
    custom: &mut dyn FnMut(&str) -> Option<egui::TextureId>,
) -> egui::Response {
    let (job, found) = job_of(text, font, color, wrap, one_line);
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let resp = ui.add(egui::Label::new(galley.clone()).sense(egui::Sense::click()));
    let starts: Vec<usize> = found.iter().map(|f| f.0).collect();
    for (r, f) in placed(&galley, &starts).into_iter().zip(&found) {
        if r.is_positive() {
            paint(ui.painter(), r.translate(resp.rect.min.to_vec2()), &f.2, custom);
        }
    }
    resp
}

/// `text` laid out with room for its color emoji (drawn over it afterwards), and where they are.
fn job_of(text: &str, font: FontId, color: Color32, wrap: Option<f32>, one_line: bool) -> (egui::text::LayoutJob, Vec<(usize, usize, EmojiRef)>) {
    let mut job = egui::text::LayoutJob::default();
    if let Some(w) = wrap {
        job.wrap.max_width = w;
    }
    if one_line {
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        job.wrap.overflow_character = Some('…');
    }
    let found = find_all(text);
    let chars: Vec<char> = text.chars().collect();
    let plain = egui::text::TextFormat::simple(font.clone(), color);
    let (lead, rest) = formats(font.size * SCALE);
    let mut i = 0;
    for (start, n, _) in &found {
        if *start > i {
            job.append(&chars[i..*start].iter().collect::<String>(), 0.0, plain.clone());
        }
        job.append(&chars[*start].to_string(), 0.0, lead.clone());
        if *n > 1 {
            job.append(&chars[start + 1..start + n].iter().collect::<String>(), 0.0, rest.clone());
        }
        i = start + n;
    }
    if i < chars.len() {
        job.append(&chars[i..].iter().collect::<String>(), 0.0, plain);
    }
    (job, found)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_leading_emoji_is_split_off_however_it_was_typed() {
        let lead = |n: &str| {
            let (e, rest) = super::split_lead(n);
            (e.map(|e| matches!(e, super::EmojiRef::Unicode(_))), rest.to_string())
        };
        assert_eq!(lead("📜 Rules"), (Some(true), "Rules".into()));
        assert_eq!(lead("🎮  Gaming night"), (Some(true), "Gaming night".into()));
        assert_eq!(lead("🍻Tavern"), (Some(true), "Tavern".into()));
        assert_eq!(lead("🛡️ Tanks"), (Some(true), "Tanks".into()));
        // Typed without the emoji marker: still the emoji.
        assert_eq!(lead("⚔ Raids"), (Some(true), "Raids".into()));
        assert_eq!(lead("♠ Cards"), (Some(true), "Cards".into()));
        assert_eq!(lead("1️⃣ First steps"), (Some(true), "First steps".into()));
        // No emoji first: the name as it is.
        assert_eq!(lead("General"), (None, "General".into()));
        assert_eq!(lead("1st raid"), (None, "1st raid".into()));
        assert_eq!(lead("# links"), (None, "# links".into()));
        assert_eq!(lead("Game 🎮 night"), (None, "Game 🎮 night".into()));
        assert_eq!(lead(""), (None, "".into()));
        assert_eq!(lead("🔥"), (Some(true), "".into()));
        let (e, rest) = super::split_lead("<:party_cat:abcdEFGH1234> Party");
        assert!(matches!(e, Some(super::EmojiRef::Custom { .. })));
        assert_eq!(rest, "Party");
    }

    #[test]
    fn emoji_come_out_of_plain_text() {
        assert_eq!(super::without_emoji("🍺 The Tavern"), "The Tavern");
        assert_eq!(super::without_emoji("General"), "General");
        assert_eq!(super::without_emoji("Game 🎮 night"), "Game night");
        assert_eq!(super::without_emoji("🔥"), "");
    }

    use super::*;

    #[test]
    fn finds_emoji_in_text() {
        let f = find_all("hi 😀 there 👍🏽 and 🇺🇸 ok");
        assert_eq!(f.len(), 3, "{f:?}");
        assert_eq!(f[0].0, 3);
        assert_eq!(f[1].1, 2); // thumbs up + skin tone
        assert_eq!(f[2].1, 2); // flag
        // Family (ZWJ sequence) is one emoji.
        let fam = "👨‍👩‍👧";
        assert_eq!(find_all(fam).len(), 1);
        assert_eq!(find_all(fam)[0].1, fam.chars().count());
        // Keycap, heart with and without the emoji selector, plain text.
        assert_eq!(find_all("1\u{fe0f}\u{20e3}").len(), 1);
        assert_eq!(find_all("❤\u{fe0f}").len(), 1);
        assert_eq!(find_all("© 2026 ❤").len(), 0);
        assert!(find_all("abc 123 #tag *x*").is_empty());
    }

    #[test]
    fn custom_emoji_and_jumbo() {
        let f = find_all("nice <:party_cat:abcdEFGH1234> <a:dance:xyz-12345678>");
        assert_eq!(f.len(), 2);
        assert_eq!(f[0].2, EmojiRef::Custom { name: "party_cat".into(), id: "abcdEFGH1234".into(), animated: false });
        assert!(matches!(&f[1].2, EmojiRef::Custom { animated: true, .. }));
        assert!(find_all("<b>bold</b> <:x:short>").is_empty());
        assert!(is_jumbo("😀 😀"));
        assert!(is_jumbo("<:party_cat:abcdEFGH1234>"));
        assert!(!is_jumbo("😀 hi"));
        assert!(!is_jumbo(""));
    }

    #[test]
    fn picker_data_is_complete() {
        let d = data();
        let n: usize = d.groups.iter().map(|g| g.items.len()).sum();
        assert!(n > 1500, "{n}");
        assert!(d.by_short.contains_key("joy") || d.by_short.contains_key("grinning"));
        for g in &d.groups {
            for it in &g.items {
                assert!(cell_of(&it.e).is_some() || d.cells.contains_key(&it.k), "{} {}", it.n, it.e);
            }
        }
    }

    /// Each emoji's own picture is the one on the sheet they're all made on (assets/emoji/atlas.png,
    /// which isn't in Pyr itself), to the pixel.
    #[test]
    fn every_emoji_unpacks_to_its_picture() {
        let sheet = image::open(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/emoji/atlas.png")).unwrap().to_rgba8();
        let raw: serde_json::Value = serde_json::from_slice(INDEX).unwrap();
        let (cols, n, side) = (raw["cols"].as_u64().unwrap() as u32, raw["files"].as_array().unwrap().len(), data().cell);
        assert_eq!(u32::from_le_bytes(CELLS[..4].try_into().unwrap()) as usize, n, "as many as there are names");
        for i in 0..n as u32 {
            let part = image::imageops::crop_imm(&sheet, i % cols * side, i / cols * side, side, side).to_image();
            let want = egui::ColorImage::from_rgba_unmultiplied([side as usize; 2], part.as_raw());
            assert_eq!(unpacked(i as u16).expect("unpacks").pixels, want.pixels, "emoji {i}");
        }
        assert!(packed(n as u16).is_none() && unpacked(u16::MAX).is_none());
    }

    /// Only what's drawn is unpacked, each once, on a sheet with room for more of them; a page of them
    /// at once comes over a few frames.
    #[test]
    fn only_the_emoji_drawn_are_in_memory() {
        let ctx = egui::Context::default();
        let sheets = |ctx: &egui::Context| {
            let s = ctx.data_mut(|d| d.get_temp_mut_or_default::<Arc<Mutex<Sheets>>>(egui::Id::new("emoji-sheets")).clone());
            let s = s.lock().unwrap();
            (s.at.len(), s.sheets.len())
        };
        let _ = ctx.run(Default::default(), |ctx| {
            assert_eq!(sheets(ctx), (0, 0), "nothing until one's drawn");
            let (t, a) = picture(ctx, 7).expect("there at once");
            assert_eq!(picture(ctx, 7), Some((t, a)), "the same again");
            let (u, b) = picture(ctx, 9).unwrap();
            assert_eq!(t, u, "one sheet for both");
            assert!(!a.intersects(b), "each in its own place: {a:?} {b:?}");
            // Its place is a cell's, half a pixel in from every side.
            let (w, h, cs) = ((ACROSS as u32 * data().cell) as f32, (DOWN as u32 * data().cell) as f32, data().cell as f32);
            assert!((a.min.x * w - 0.5).abs() < 1e-3 && (a.max.x * w - (cs - 0.5)).abs() < 1e-3 && (a.max.y * h - (cs - 0.5)).abs() < 1e-3);
            assert_eq!(sheets(ctx), (2, 1));
        });
        // The picker, a page of 200: 64 a frame, the rest soon after, two sheets.
        let mut frames = 0;
        loop {
            let mut waiting = 0;
            let _ = ctx.run(Default::default(), |ctx| waiting = (100..300).filter(|c| picture(ctx, *c).is_none()).count());
            frames += 1;
            if waiting == 0 {
                break;
            }
            assert!(frames < 10);
        }
        assert_eq!(frames, 4);
        assert_eq!(sheets(&ctx), (202, 2));
    }
}
