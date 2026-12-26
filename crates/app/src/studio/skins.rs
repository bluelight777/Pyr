//! A skin that's being made: all of Pyr wears it meanwhile. Its picture and its colors are picked on the right, and in the middle there's a little Pyr with a bit
//! of everything in it, to see them all at once. (Its page said that its colors were in skin.json, and that was all there was of it.)

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use eframe::egui::{self, Align, Align2, Color32, CornerRadius, Layout, Rect, RichText, Sense, Stroke, StrokeKind, UiBuilder, pos2, vec2};
use pyr_engine::state::AppState;
use pyr_engine::studio::{Project, Sort};
use pyr_proto::skin::{self, Background, Manifest, color_hex};

use super::desk::small;
use super::stage::Stage;
use crate::app::PyrApp;
use crate::looks::Trial;
use crate::settings::paint_switch;
use crate::{icons, theme};

/// Its colors, those that make the most of it first, and what each is called here.
const NAMED: [(&str, &str); 25] = [
    ("ember", "Buttons and what's picked"),
    ("ember2", "The same, lighter"),
    ("main", "The chat"),
    ("side", "Channels and members"),
    ("rail", "Server icons"),
    ("side_dark", "Under the channels"),
    ("elev", "Cards and boxes"),
    ("elev2", "Under the pointer"),
    ("hover", "A row under the pointer"),
    ("text", "Names and headings"),
    ("body", "Messages"),
    ("muted", "Smaller text"),
    ("dim", "The faintest text"),
    ("link", "Links"),
    ("glow", "Who's speaking"),
    ("online", "Online"),
    ("live", "LIVE and unread"),
    ("owner", "The owner's crown"),
    ("admin", "Admins"),
    ("line", "Lines"),
    ("shadow_line", "Lines under headers"),
    ("selection", "Selected text"),
    ("code_bg", "Code"),
    ("stage", "Behind a shared screen"),
    ("tile", "Faces in a call"),
];

/// What's picked for it and isn't in its file yet: all of Pyr has it already.
#[derive(Default)]
pub struct Picks {
    color: Option<(String, [u8; 3])>,
    behind: Option<Background>,
    /// When it last changed under the hand; and at which start of it, it was written.
    at: Option<Instant>,
    written: Option<u64>,
}

/// How long the hand's to be still before it's written.
const STILL: Duration = Duration::from_millis(250);

/// A color as its hue, how strong it is and how light (0 to 1 each), and back: as they're drawn, and not as light adds up.
fn hsv([r, g, b]: [u8; 3]) -> [f32; 3] {
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let d = most - least;
    let h = if d <= 0.0 {
        0.0
    } else if most == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if most == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    [h / 6.0, if most > 0.0 { d / most } else { 0.0 }, most]
}

fn rgb([h, s, v]: [f32; 3]) -> [u8; 3] {
    let f = |n: f32| {
        let k = (n + h.rem_euclid(1.0) * 6.0).rem_euclid(6.0);
        ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round().clamp(0.0, 255.0) as u8
    };
    [f(5.0), f(3.0), f(1.0)]
}

/// Every other color in keeping with the one the buttons have: each as far from it in hue as Pyr's own are from Pyr's, and as strong and as light as those. What says
/// something by its color (online, LIVE, the owner's crown) says it still.
pub fn matched(ember: [u8; 3]) -> [[u8; 3]; 25] {
    let at = |k: &str| skin::COLORS.iter().position(|(n, _)| *n == k).unwrap_or(0);
    let (own, now) = (hsv(skin::CAMPFIRE[at("ember")]), hsv(ember));
    // (One that's nearly grey has hardly a hue to go by: the rest is as grey.)
    let strong = (now[1] / own[1]).min(1.0);
    std::array::from_fn(|i| {
        let was = skin::CAMPFIRE[i];
        match skin::COLORS[i].0 {
            "ember" => ember,
            "online" | "live" | "owner" => was,
            _ => {
                let [h, s, v] = hsv(was);
                rgb([now[0] + h - own[0], s * strong, v])
            }
        }
    })
}

/// A color to pick: how strong and how light it is on a square, every hue there is on a strip under it, and how it's written. Whether it's another now.
fn pick(ui: &mut egui::Ui, c: &mut [u8; 3]) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(38.0, 22.0), Sense::click());
    ui.painter().rect_filled(r, theme::r(6), ink(*c));
    ui.painter().rect_stroke(r, theme::r(6), Stroke::new(1.0f32, theme::mix(theme::SIDE(), theme::TEXT(), if resp.hovered() { 0.9 } else { 0.32 })), StrokeKind::Inside);
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ColorButton, true, color_hex(*c)));
    let was = *c;
    egui::Popup::from_toggle_button_response(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        const W: f32 = 228.0;
        ui.set_width(W);
        let at = |r: Rect, p: egui::Pos2| (((p.x - r.left()) / r.width()).clamp(0.0, 1.0), ((p.y - r.top()) / r.height()).clamp(0.0, 1.0));
        // (Its hue is kept while it's grey or black: there's none in it then, and the square would go red under the hand.)
        let id = ui.id().with("hsv");
        let mut k: [f32; 3] = ui.data(|d| d.get_temp(id)).filter(|k| rgb(*k) == *c).unwrap_or_else(|| hsv(*c));
        let (sq, s) = ui.allocate_exact_size(vec2(W, 140.0), Sense::click_and_drag());
        if let Some(p) = s.interact_pointer_pos() {
            let (x, y) = at(sq, p);
            (k[1], k[2]) = (x, 1.0 - y);
            *c = rgb(k);
        }
        let shade = |a: Color32, b: Color32, across: bool| {
            let mut m = egui::Mesh::default();
            for (p, far) in [(sq.left_top(), false), (sq.right_top(), across), (sq.right_bottom(), true), (sq.left_bottom(), !across)] {
                m.colored_vertex(p, if far { b } else { a });
            }
            m.add_triangle(0, 1, 2);
            m.add_triangle(0, 2, 3);
            m
        };
        let p = ui.painter().clone();
        // (A little within what's over it: its edge was a bright line beside the black.)
        p.rect_filled(sq.shrink(0.6), 0.0, ink(rgb([k[0], 1.0, 1.0])));
        p.add(shade(Color32::WHITE, Color32::TRANSPARENT, true));
        p.add(shade(Color32::TRANSPARENT, Color32::BLACK, false));
        let dot = pos2(sq.left() + k[1] * sq.width(), sq.top() + (1.0 - k[2]) * sq.height());
        p.circle(dot, 7.0, ink(*c), Stroke::new(2.0f32, Color32::WHITE));
        p.circle_stroke(dot, 8.5, Stroke::new(1.0f32, Color32::from_black_alpha(120)));
        ui.add_space(8.0);
        let (st, s) = ui.allocate_exact_size(vec2(W, 16.0), Sense::click_and_drag());
        if let Some(p) = s.interact_pointer_pos() {
            // (Just short of the end, which is the beginning again.)
            k[0] = at(st, p).0.min(0.9999);
            *c = rgb(k);
        }
        let mut m = egui::Mesh::default();
        const PARTS: u32 = 36;
        for i in 0..=PARTS {
            let t = i as f32 / PARTS as f32;
            for y in [st.top(), st.bottom()] {
                m.colored_vertex(pos2(st.left() + t * st.width(), y), ink(rgb([t, 1.0, 1.0])));
            }
            if i > 0 {
                let n = i * 2;
                m.add_triangle(n - 2, n - 1, n);
                m.add_triangle(n - 1, n + 1, n);
            }
        }
        p.add(m);
        let x = st.left() + k[0] * st.width();
        p.rect(Rect::from_center_size(pos2(x, st.center().y), vec2(7.0, st.height() + 6.0)), 3.0, ink(rgb([k[0], 1.0, 1.0])), Stroke::new(2.0f32, Color32::WHITE), StrokeKind::Inside);
        ui.add_space(8.0);
        // How it's written: typed or pasted, it's that.
        let typed = ui.id().with("typed");
        let mut t: String = ui.data(|d| d.get_temp(typed)).unwrap_or_else(|| color_hex(*c));
        let e = ui.add(egui::TextEdit::singleline(&mut t).font(theme::mono(13.5)).desired_width(W).char_limit(9));
        if e.changed()
            && let Some(n) = skin::parse_color(&if t.trim().starts_with('#') { t.clone() } else { format!("#{}", t.trim()) })
        {
            (*c, k) = (n, hsv(n));
        }
        let writes = e.has_focus();
        ui.data_mut(|d| {
            d.insert_temp(id, k);
            if writes {
                d.insert_temp(typed, t);
            } else {
                d.remove_temp::<String>(typed);
            }
        });
    });
    *c != was
}

fn ink([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// skin.json with one color changed, and nothing else in it: whoever wrote it finds it as it was.
pub fn with_color(text: &str, key: &str, c: [u8; 3]) -> Result<String> {
    let (named, hex) = (format!("\"{key}\""), color_hex(c));
    let put = || -> Option<String> {
        let open = text.find("\"colors\"").and_then(|at| Some(at + text[at..].find('{')?))?;
        let close = open + text[open..].find('}')?;
        Some(match text[open..close].find(&named) {
            Some(i) => {
                let after = open + i + named.len();
                let from = after + text[after..close].find('"')?;
                let to = from + 1 + text[from + 1..close].find('"')?;
                format!("{}\"{hex}\"{}", &text[..from], &text[to + 1..])
            }
            None => {
                let more = if text[open + 1..].trim_start().starts_with('}') { "\n  " } else { "," };
                format!("{}\n    {named}: \"{hex}\"{more}{}", &text[..=open], &text[open + 1..])
            }
        })
    };
    let is = |t: &String| serde_json::from_str::<Manifest>(t).is_ok_and(|m| m.colors.get(key) == Some(&hex));
    put().filter(is).map_or_else(|| set(text, |v| v["colors"][key] = hex.clone().into()), Ok)
}

/// One that's just been started has these colors to begin with.
pub fn begins_with(p: &Project, colors: &[[u8; 3]; 25]) -> Result<()> {
    let mut text = String::from_utf8(p.read(skin::MANIFEST)?).context("skin.json isn't text")?;
    for ((key, _), c) in skin::COLORS.iter().zip(colors) {
        text = with_color(&text, key, *c)?;
    }
    p.write(skin::MANIFEST, text.as_bytes())
}

/// skin.json with another picture behind the chat (or none), and nothing else changed.
pub fn with_background(text: &str, b: Option<&Background>) -> Result<String> {
    let words = b.map(|b| format!("{{ \"file\": {}, \"show\": {:.2}, \"under\": {} }}", serde_json::json!(b.file), b.show, serde_json::json!(b.under)));
    let put = || -> Option<String> {
        let named = "\"background\"";
        match (text.find(named), &words) {
            (Some(at), Some(w)) => {
                let open = at + text[at..].find('{')?;
                let close = open + text[open..].find('}')?;
                Some(format!("{}{w}{}", &text[..open], &text[close + 1..]))
            }
            (None, Some(w)) => {
                let end = text.rfind('}')?;
                let before = text[..end].trim_end();
                let comma = if before.ends_with('{') { "" } else { "," };
                Some(format!("{before}{comma}\n  {named}: {w}\n{}", &text[end..]))
            }
            (Some(at), None) => {
                let close = at + text[at..].find('}')?;
                let (before, after) = (text[..at].trim_end(), &text[close + 1..]);
                // (With the comma that parted it from what's before it, or after it.)
                Some(match before.strip_suffix(',') {
                    Some(b) => format!("{b}{after}"),
                    None => format!("{before}{}", after.trim_start().strip_prefix(',').unwrap_or(after)),
                })
            }
            (None, None) => Some(text.to_string()),
        }
    };
    let is = |t: &String| serde_json::from_str::<Manifest>(t).is_ok_and(|m| m.background.as_ref().map(|m| &m.file) == b.map(|b| &b.file));
    put().filter(is).map_or_else(|| set(text, |v| v["background"] = b.map_or(serde_json::Value::Null, |b| serde_json::json!(b))), Ok)
}

/// The same for one that's written in a way of its own: by what's in it, whatever order that then comes in.
fn set(text: &str, what: impl FnOnce(&mut serde_json::Value)) -> Result<String> {
    let mut v: serde_json::Value = serde_json::from_str(text).map_err(|e| anyhow!("skin.json can't be read: {e}"))?;
    if !v.is_object() {
        bail!("skin.json isn't what it should be.");
    }
    what(&mut v);
    Ok(serde_json::to_string_pretty(&v)? + "\n")
}

/// The most a picture may take in memory as it's read: a photo of 200 million dots does.
const IN_MEMORY: u64 = 900_000_000;

/// A picture, the right way up. (What it'd take is asked first: a file of a few KB may say it's a million dots wide and high, and there's no Pyr left after that's been asked of the
/// PC.)
fn read_whole(bytes: &[u8]) -> Result<image::DynamicImage> {
    use image::ImageDecoder;
    let no = "That picture can't be read";
    let mut r = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(IN_MEMORY);
    r.limits(limits.clone());
    let mut d = r.into_decoder().context(no)?;
    limits.reserve(d.total_bytes()).map_err(|_| anyhow!("That picture is far too big ({} × {} dots).", d.dimensions().0, d.dimensions().1))?;
    let up = d.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut i = image::DynamicImage::from_decoder(d).context(no)?;
    i.apply_orientation(up);
    Ok(i)
}

/// A picture as a skin can have one: no bigger than the Library takes, whatever came off the camera. (What it's called then ends in, if it's another kind now.)
pub fn fitted(bytes: Vec<u8>) -> Result<(Vec<u8>, Option<&'static str>)> {
    let fits = |b: &[u8]| b.len() <= skin::MAX_FILE && pyr_proto::control::image_size(b).is_some_and(|(w, h)| w.max(h) <= skin::MAX_PICTURE_SIDE);
    // (A photo says where it was taken, and which way up it is, beside its picture: it's made anew, with neither, however small it is. It went into the Library with both.)
    let photo = image::guess_format(&bytes).is_ok_and(|f| f == image::ImageFormat::Jpeg) || bytes.windows(4).any(|w| w == b"EXIF" || w == b"eXIf" || w == b"Exif");
    if fits(&bytes) && !photo {
        return Ok((bytes, None));
    }
    let img = read_whole(&bytes)?;
    // (One that fits but for that is made anew as good as it was, with what's see-through in it: a mouse pointer had a black box around it.)
    if photo && pyr_proto::control::image_size(&bytes).is_some_and(|(w, h)| w.max(h) <= skin::MAX_PICTURE_SIDE) && !matches!(image::guess_format(&bytes), Ok(image::ImageFormat::Jpeg)) {
        for (kind, ends) in [(image::ImageFormat::Png, "png"), (image::ImageFormat::WebP, "webp")] {
            let mut out = std::io::Cursor::new(Vec::new());
            if img.to_rgba8().write_to(&mut out, kind).is_ok() && fits(out.get_ref()) {
                return Ok((out.into_inner(), Some(ends)));
            }
        }
    }
    for (side, good) in [(2560, 86), (2560, 76), (1920, 80), (1920, 70), (1600, 70), (1280, 65)] {
        let small = if img.width().max(img.height()) > side { img.resize(side, side, image::imageops::FilterType::CatmullRom) } else { img.clone() };
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, good).encode_image(&small.to_rgb8()).context("That picture couldn't be made smaller")?;
        if fits(&out) {
            return Ok((out, Some("jpg")));
        }
    }
    bail!("That picture is too big, however small it's made.")
}

/// The file that's in it and that nothing in skin.json names, if that's what's wrong.
pub fn unused(problem: &str) -> Option<&str> {
    problem.split_once(": skin.json doesn't use it").map(|p| p.0)
}

/// How that begins (`over_its_picture`).
const HARD: &str = "Over the lightest or the darkest of its picture";

/// What it says of the picture behind its chat, and that. (Not one the Library wouldn't take either: it's as big in memory as it says it is.)
fn its_picture(files: &[(String, Vec<u8>)]) -> Option<(Manifest, Background, image::RgbImage)> {
    let of = |name: &str| files.iter().find(|(p, _)| p == name).map(|(_, b)| b);
    let m: Manifest = serde_json::from_slice(of(skin::MANIFEST)?).ok()?;
    // (One with "show": 1e39 was looked for a better one for good.)
    let b = m.background.clone().filter(|b| Background::SHOW.contains(&b.show))?;
    let bytes = of(&b.file)?;
    pyr_proto::control::image_size(bytes).filter(|(w, h)| *w.max(h) <= skin::MAX_PICTURE_SIDE)?;
    // (Where it's see-through the window has `main` under it. Without that, a soft white glow was a white box.)
    let i = over(image::load_from_memory(bytes).ok()?, color(&m.palette(), "main"));
    Some((m, b, i))
}

/// A picture on a ground of this color.
fn over(i: image::DynamicImage, under: [u8; 3]) -> image::RgbImage {
    if !i.color().has_alpha() {
        return i.to_rgb8();
    }
    let i = i.to_rgba8();
    image::RgbImage::from_fn(i.width(), i.height(), |x, y| {
        let [r, g, b, a] = i.get_pixel(x, y).0;
        image::Rgb(between([r, g, b], under, f32::from(a) / 255.0))
    })
}

fn color(palette: &[[u8; 3]; 25], k: &str) -> [u8; 3] {
    skin::COLORS.iter().position(|(n, _)| *n == k).map_or([0; 3], |i| palette[i])
}

/// So much of one, and the other for the rest.
fn between(a: [u8; 3], b: [u8; 3], much: f32) -> [u8; 3] {
    std::array::from_fn(|i| (a[i] as f32 * much + b[i] as f32 * (1.0 - much)).round() as u8)
}

/// How long the longer side of a picture of it is, and how high one is at the most, in dots.
const LONG: f32 = 1600.0;
const HIGH: f32 = 1200.0;

/// It as Pyr wears it, in a window this big (points): the servers, the channels, the chat and who's there, with a bit of everything in them. It's drawn for whoever asks, and not on the
/// person's screen: they may have any page of Pyr before them. (The little Pyr beside an AI's work is taller than it's wide: one that had drawn a street never saw the shops at both
/// ends of it, and another's submarine was behind the words.) `part`: so much of that picture (from where, how wide and how high, in its own dots), nearer. How big it is, and itself.
pub fn as_worn(ctx: &egui::Context, files: &[(String, Vec<u8>)], window: (u32, u32), part: Option<[f32; 4]>) -> ([u32; 2], Vec<u8>) {
    // (As the door says which it was.)
    let (w, h) = pyr_engine::studio::door::a_window(window);
    let window = vec2(w as f32, h as f32);
    let scale = (LONG / window.x).min(HIGH / window.y).min(1.5);
    let whole = window * scale;
    let [x, y, w, h] = part.map_or([0.0, 0.0, whole.x, whole.y], |[x, y, w, h]| {
        let (w, h) = (w.clamp(40.0, whole.x), h.clamp(40.0, whole.y));
        [x.clamp(0.0, whole.x - w), y.clamp(0.0, whole.y - h), w, h]
    });
    let near = (LONG / w).min(HIGH / h).clamp(1.0, 6.0);
    // (Its picture as it is, and not as big as the window has it.)
    let its_own = its_picture(files);
    let show = its_own.as_ref().map_or((0.0, false), |(_, b, _)| (b.show, b.whole_window()));
    let panel = |c: Color32, chat: bool| if show.0 > 0.0 && (chat || show.1) { c.gamma_multiply(1.0 - show.0) } else { c };
    let behind = its_own.map(|(.., i)| egui::ColorImage::from_rgb([i.width() as usize, i.height() as usize], i.as_raw()));
    let (its, size) = (egui::TextureId::User(1), behind.as_ref().map(|b| vec2(b.size[0] as f32, b.size[1] as f32)));
    // (Somebody who's in the middle of a word.)
    let voice = crate::meter::of_the_skin().map(|_| {
        let mut m = crate::meter::Meters::default();
        (0..40).map(|n| m.demo(0.4 + n as f64 / 30.0)).last().unwrap_or_default()
    });
    let still = super::still::drawn(ctx, window, scale * near, behind.map(|b| (its, b)).into_iter().collect(), |ui| {
        let r = Rect::from_min_size(egui::Pos2::ZERO, window);
        little(ui, r, size.map(|s| (its, s)), voice.as_ref(), &panel, true);
    });
    let dots = |v: f32| (v * near).round() as u32;
    let of = [dots(w).max(1), dots(h).max(1)];
    (of, still.picture([dots(x), dots(y)], of).into_raw())
}

/// The middle of the biggest patch of these that are together, across and down (of 1).
fn patch(is: &[bool], wide: usize) -> (f32, f32) {
    let (mut seen, mut best) = (vec![false; is.len()], (0, (0.5, 0.5)));
    for from in (0..is.len()).filter(|i| is[*i]) {
        let (mut stack, mut n, mut x, mut y) = (vec![from], 0usize, 0usize, 0usize);
        while let Some(i) = stack.pop() {
            if !is[i] || std::mem::replace(&mut seen[i], true) {
                continue;
            }
            (n, x, y) = (n + 1, x + i % wide, y + i / wide);
            stack.extend([(i % wide > 0).then(|| i - 1), (i % wide + 1 < wide).then_some(i + 1), i.checked_sub(wide), Some(i + wide).filter(|i| *i < is.len())].into_iter().flatten());
        }
        if n > best.0 {
            let of = |sum: usize, all: usize| (sum as f32 / n as f32 + 0.5) / all as f32;
            best = (n, (of(x, wide), of(y, is.len() / wide)));
        }
    }
    best.1
}

/// What of its words can hardly be read over its picture.
#[derive(Debug)]
struct Hard {
    /// Which color, where ("" or " in the lists"), its contrast there and what's wanted, and what it could be instead.
    words: Vec<(&'static str, &'static str, f32, f32, Option<[u8; 3]>)>,
    /// It's the lightest of the picture that's to blame, or the darkest; and where in it that is (of 1).
    lightest: bool,
    at: (f32, f32),
    /// With so much of it showing all of them can be read as they are.
    less: Option<f32>,
}

fn hard_to_read(files: &[(String, Vec<u8>)]) -> Option<Hard> {
    const WIDE: usize = 96;
    const PLACES: [(&str, &str, &[(&str, f32)]); 2] = [("main", "", &[("body", 4.5), ("text", 4.5), ("muted", 3.0), ("dim", 2.0)]), ("side", " in the lists", &[("text", 4.5), ("muted", 3.0), ("dim", 2.0)])];
    let (m, b, i) = its_picture(files)?;
    let small: Vec<[u8; 3]> = image::imageops::thumbnail(&i, WIDE as u32, 60).pixels().map(|p| p.0).collect();
    let palette = m.palette();
    let light = |c: [u8; 3]| skin::contrast(c, [0; 3]);
    // (As they're drawn: so much of the picture, and the panel's own color for the rest. Not a star or two, but what there's a patch of.)
    let ends = |under: &str, show: f32| {
        let mut seen: Vec<(f32, [u8; 3])> = small.iter().map(|p| between(*p, color(&palette, under), show)).map(|c| (light(c), c)).collect();
        seen.sort_by(|a, b| a.0.total_cmp(&b.0));
        [seen[seen.len() * 3 / 100].1, seen[seen.len() * 97 / 100].1]
    };
    let least = |c: [u8; 3], ends: &[[u8; 3]; 2]| ends.iter().map(|e| skin::contrast(c, *e)).fold(f32::MAX, f32::min);
    let places = || PLACES.into_iter().filter(|p| p.0 == "main" || b.whole_window());
    let fine = |show: f32| places().all(|(under, _, words)| {
        let e = ends(under, show);
        words.iter().all(|(k, needs)| least(color(&palette, k), &e) >= *needs)
    });
    let now: Vec<_> = places().map(|p| (p, ends(p.0, b.show))).collect();
    let (mut words, mut to_blame) = (Vec::new(), None);
    for ((under, wher, its), e) in &now {
        for (k, needs) in *its {
            let (c, is) = (color(&palette, k), least(color(&palette, k), e));
            if is >= *needs {
                continue;
            }
            let over = if skin::contrast(c, e[0]) < skin::contrast(c, e[1]) { e[0] } else { e[1] };
            // (As little lighter or darker as it takes, till it can be read in every place it's in.)
            let can = |c: [u8; 3]| now.iter().all(|((_, _, its), e)| its.iter().filter(|w| w.0 == *k).all(|(_, needs)| least(c, e) >= *needs));
            let better = (1..=20).flat_map(|n| [255, 0].map(|to| between([to; 3], c, n as f32 / 20.0))).find(|c| can(*c));
            words.push((*k, *wher, is, *needs, better));
            to_blame.get_or_insert((over == e[1], light(over), color(&palette, under)));
        }
    }
    let (lightest, edge, panel) = to_blame?;
    let there: Vec<bool> = small.iter().map(|p| light(between(*p, panel, b.show))).map(|l| if lightest { l >= edge } else { l <= edge }).collect();
    // (The most of it that all of them can be read over.)
    let (mut low, mut high) = (*Background::SHOW.start(), b.show);
    let less = fine(low).then(|| {
        while high - low > 0.005 {
            let mid = (low + high) / 2.0;
            if fine(mid) { low = mid } else { high = mid }
        }
        (low * 100.0).floor() / 100.0
    });
    Some(Hard { words, lightest, at: patch(&there, WIDE), less })
}

/// What can hardly be read where its picture is lightest, or darkest: its colors alone are judged against the chat's own, with nothing behind it. (Over an AI's northern lights
/// the name of somebody offline all but went, and nothing said so.) And where that is, and what would do: told only how hard it was, another drew its street anew, calmer, and it was as
/// hard as before.
pub fn over_its_picture(files: &[(String, Vec<u8>)]) -> Option<String> {
    let h = hard_to_read(files)?;
    let each: Vec<String> = h.words.iter().map(|(k, wher, is, needs, better)| {
        let better = better.map(|c| format!("; {} would do", color_hex(c))).unwrap_or_default();
        // (Never rounded up: "4.5 (4.5 is wanted)" looked like a pass.)
        format!("{k}{wher} {:.2} ({needs} is wanted{better})", (is * 100.0).floor() / 100.0)
    }).collect();
    let less = h.less.map(|l| format!(" With background.show at {l:.2} they can all be read as they are.")).unwrap_or_default();
    let which = if h.lightest { "lightest" } else { "darkest" };
    Some(format!("{HARD} these are hard to read, by their contrast: {}. It's {which} around {:.0}% across and {:.0}% down: calmer there, it'd do too.{less}", each.join(", "), h.at.0 * 100.0, h.at.1 * 100.0))
}

/// Puts a picture behind its chat, made to fit. (What it was called on the PC, as it can be called here.)
fn behind(p: &Project, name: &str, bytes: Vec<u8>) -> Result<()> {
    let (bytes, ends) = fitted(bytes)?;
    let name = match ends {
        Some(e) => format!("{}.{e}", name.rsplit_once('.').map_or(name, |n| n.0)),
        None => name.to_string(),
    };
    p.keep()?;
    p.write(&name, &bytes)?;
    let text = String::from_utf8(p.read(skin::MANIFEST)?).context("skin.json isn't text")?;
    let was = serde_json::from_str::<Manifest>(&text).ok().and_then(|m| m.background).unwrap_or_default();
    let old = was.file.clone();
    p.write(skin::MANIFEST, with_background(&text, Some(&Background { file: name.clone(), ..was }))?.as_bytes())?;
    // (The one it takes the place of isn't used by anything any more, and the Library takes no skin with a file in it that isn't.)
    if !old.is_empty() && old != name && p.look().problems.iter().any(|w| w.starts_with(&old)) {
        p.remove(&old)?;
    }
    Ok(())
}

/// A picture from the PC, for a skin's project. (`first`: it's put behind the chat only if there's none there yet.)
pub fn add_picture(stage: &Arc<Stage>, name: String, bytes: impl FnOnce() -> Result<Vec<u8>> + Send + 'static, first: bool) {
    stage.change(move |p| if first { put_in(p, &name, bytes()?) } else { behind(p, &name, bytes()?) });
}

/// One that was dropped on it: behind its chat if there's none there, or only among its files.
fn put_in(p: &Project, name: &str, bytes: Vec<u8>) -> Result<()> {
    if p.read(skin::MANIFEST).ok().and_then(|b| serde_json::from_slice::<Manifest>(&b).ok()).is_none_or(|m| m.background.is_none()) {
        return behind(p, name, bytes);
    }
    let (bytes, ends) = fitted(bytes)?;
    let name = ends.map_or(name.to_string(), |e| format!("{}.{e}", name.rsplit_once('.').map_or(name, |n| n.0)));
    // (Another of its name goes, and can be come back to.)
    if p.read(&name).is_ok_and(|was| was != bytes) {
        p.keep()?;
    }
    p.write(&name, &bytes)
}

impl super::Studio {
    /// Writes what's been picked for a skin, if anything has and isn't written yet.
    pub(super) fn write_picks(&mut self, stage: &Arc<Stage>) {
        let p = &mut self.picks;
        if p.at.take().is_none() {
            return;
        }
        p.written = Some(stage.now().has_started());
        let (color, behind) = (p.color.clone(), p.behind.clone());
        stage.change(move |p| {
            let mut text = String::from_utf8(p.read(skin::MANIFEST)?).context("skin.json isn't text")?;
            if let Some((k, c)) = &color {
                text = with_color(&text, k, *c)?;
            }
            if let Some(b) = &behind {
                text = with_background(&text, Some(b))?;
            }
            p.write(skin::MANIFEST, text.as_bytes())
        });
    }

    /// The picture that's behind it, and what it goes by: gone through once for each start of it (`of`), and not in every frame.
    fn behind_is(&mut self, of: (String, u64), files: &[(String, Vec<u8>)], path: &str) -> Option<(String, Arc<Vec<u8>>)> {
        if self.behind.as_ref().is_none_or(|(was, p, ..)| *was != of || p != path) {
            let b = &files.iter().find(|(p, _)| p == path)?.1;
            self.behind = Some((of, path.to_string(), format!("studio-behind:{path}:{}", &pyr_proto::release::sha256_hex(b)[..12]), Arc::new(b.clone())));
        }
        self.behind.as_ref().map(|(_, _, k, b)| (k.clone(), b.clone()))
    }
}

/// See `behind_is`: which start of which project, its name there, what it goes by, and itself.
pub type Behind = Option<((String, u64), String, String, Arc<Vec<u8>>)>;

impl PyrApp {
    /// All of Pyr wears the skin that's open in the Studio, as it is now, for as long as it's open there and its switch is on.
    pub(super) fn studio_wears(&mut self) {
        let want = self.studio.stage.as_ref().filter(|_| self.studio.wear).and_then(|s| {
            let n = s.now();
            (n.project.sort == Sort::Skin).then(|| (n.project.dir.clone(), n.project.name.clone(), n.skin.clone(), n.has_started()))
        });
        let on = matches!(self.looks.trying_name(), Some((.., Trial::Studio { .. })));
        if self.studio.wore.is_some() && !on {
            // (Taken off by its banner, or another's being tried.)
            (self.studio.wore, self.studio.wear) = (None, false);
            return;
        }
        // (Handed over in the frame before this, it's on by now.)
        if let Some(s) = &self.studio.stage {
            let on = self.studio.wore.as_ref().filter(|(d, _)| want.as_ref().is_some_and(|w| w.0 == *d)).map(|w| w.1);
            let mut n = s.now();
            (n.worn, n.wears) = (on, self.studio.wear);
        }
        match want {
            Some((dir, name, Some(files), start)) if self.studio.wore != Some((dir.clone(), start)) => {
                self.looks.wear_made(dir.clone(), name, files.to_vec());
                self.studio.wore = Some((dir, start));
            }
            // (While it isn't right what was worn of it stays on.)
            Some(_) => {}
            None => {
                if self.studio.wore.take().is_some() {
                    self.looks.stop_trying();
                }
            }
        }
    }

    /// Whether the one that's open is among my skins, and whether it's there as it is now.
    fn skin_there(&mut self, stage: &Arc<Stage>) -> (bool, bool) {
        let (id, files, start) = {
            let n = stage.now();
            (n.project.id.clone(), n.skin.clone(), n.has_started())
        };
        let there = self.plugins.skins.get(&format!("{}{id}", crate::plugins::skins::OWN));
        let same = there.zip(files.as_ref()).is_some_and(|(s, f)| {
            let of = (start, s.installed_at);
            // (Its files are gone through once for each change, and not for each frame.)
            match self.studio.kept.filter(|k| k.0 == of) {
                Some((_, same)) => same,
                None => {
                    let same = s.is_of(f);
                    self.studio.kept = Some((of, same));
                    same
                }
            }
        });
        (there.is_some(), same)
    }

    /// What all of Pyr has on as it's being made is what I wear for good, just as it is: there's no other to come back.
    pub(crate) fn wears_its_own(&mut self, st: &AppState) -> bool {
        let Some(stage) = self.studio.stage.clone() else { return false };
        let id = format!("{}{}", crate::plugins::skins::OWN, stage.now().project.id);
        st.settings.skin == id && !st.settings.skin_changes.contains_key(&id) && self.skin_there(&stage).1
    }

    /// It's mine to wear for good, with nobody having read it: a button that puts it among my skins, or puts it there anew once it's another than the one that's there.
    pub(super) fn skin_kept(&mut self, ui: &mut egui::Ui, stage: &Arc<Stage>) {
        let (id, files) = {
            let n = stage.now();
            (n.project.id.clone(), n.skin.clone())
        };
        let (there, same) = self.skin_there(stage);
        let words = if same { "In your skins" } else if there { "Update my skins" } else { "Add to my skins" };
        let b = egui::Button::new(RichText::new(words).font(theme::bold_font(14.5)).color(if same { theme::MUTED() } else { theme::TEXT() })).fill(theme::ELEV2()).corner_radius(theme::r(8)).min_size(vec2(158.0, 38.0));
        let resp = ui.add_enabled(!same && files.is_some(), b).on_hover_text("Wear it for good, as it is now").on_disabled_hover_text(if same { "It's there as it is now: Skins, Yours" } else { "There's something to put right first" });
        if resp.clicked()
            && let Some(f) = files
        {
            self.plugins.keep_skin(&id, f);
        }
    }

    /// What's been picked is written once the hand's still, and let go of once it's been read again.
    fn skin_picks(&mut self, ui: &egui::Ui, stage: &Arc<Stage>, now: bool) {
        let start = {
            let n = stage.now();
            if Stage::starting(&n) { None } else { Some(n.has_started()) }
        };
        let p = &mut self.studio.picks;
        if let Some(w) = p.written {
            if start.is_some_and(|s| s > w) && p.at.is_none() {
                *p = Picks::default();
            }
        }
        let Some(at) = p.at else { return };
        let held = ui.input(|i| i.pointer.any_down());
        if !now && (held || at.elapsed() < STILL) {
            ui.ctx().request_repaint_after(STILL);
            return;
        }
        self.studio.write_picks(stage);
    }

    /// Its picture and its colors, to be picked: Pyr has them as they're picked.
    pub(super) fn skin_side(&mut self, ui: &mut egui::Ui, stage: &Arc<Stage>) {
        let (m, files, problems, of, hard) = {
            let n = stage.now();
            (n.skin_is.clone(), n.skin.clone(), n.looked.problems.clone(), (n.project.id.clone(), n.has_started()), n.looked.notes.iter().find(|w| w.starts_with(HARD)).cloned())
        };
        self.skin_picks(ui, stage, false);
        // (Under all its colors nobody would see them. A picture an AI has only just put there is about to be named, and it says so to nobody but that one.)
        let writes = self.studio.guests().iter().any(super::desk::at_work);
        let problems: Vec<String> = problems.into_iter().filter(|p| !writes || unused(p).is_none()).collect();
        if !problems.is_empty() {
            egui::Frame::new().fill(theme::mix(theme::SIDE(), theme::LIVE(), 0.16)).corner_radius(theme::r(10)).inner_margin(12.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                problems.iter().take(4).for_each(|p| _ = ui.add(egui::Label::new(RichText::new(p).color(theme::BODY())).wrap()));
            });
            ui.add_space(14.0);
        }
        let Some(mut m) = m else {
            ui.add(egui::Label::new(RichText::new("skin.json can't be read as it is now. Its colors are here once it can.").color(theme::MUTED())).wrap());
            ui.add_space(18.0);
            return;
        };
        if let Some((k, c)) = &self.studio.picks.color {
            m.colors.insert(k.clone(), color_hex(*c));
        }
        if let Some(b) = &self.studio.picks.behind {
            m.background = Some(b.clone());
        }
        let mut changed = false;
        ui.label(small("Its picture"));
        ui.add_space(6.0);
        let w = ui.available_width();
        let (r, _) = ui.allocate_exact_size(vec2(w, (w * 0.42).min(110.0)), Sense::hover());
        let its = m.background.as_ref().zip(files.as_ref()).and_then(|(b, f)| self.studio.behind_is(of, f, &b.file));
        let ctx = ui.ctx().clone();
        match its.and_then(|(k, b)| self.images.get(&ctx, &k, Some(b), 512).frame(0.0)) {
            Some((tex, size)) => _ = ui.painter().add(egui::epaint::RectShape::filled(r, theme::r(9), Color32::WHITE).with_texture(tex, crate::plugins::ui::cover_uv(size, r.size()))),
            None => {
                ui.painter().rect_filled(r, theme::r(9), theme::ELEV());
                ui.painter().text(r.center(), Align2::CENTER_CENTER, if m.background.is_some() { "On its way" } else { "None behind the chat" }, theme::font(13.5), theme::DIM());
            }
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let b = |words: &str| egui::Button::new(RichText::new(words).font(theme::font(13.5)).color(theme::TEXT())).fill(theme::ELEV2()).corner_radius(theme::r(7)).min_size(vec2(0.0, 30.0));
            if ui.add(b(if m.background.is_some() { "Another…" } else { "Choose a picture…" })).on_hover_text("From your PC. A big one is made to fit").clicked() {
                crate::images::pick_async(crate::images::PickFor::StudioPicture, false, ui.ctx());
            }
            if m.background.is_some() && ui.add(b("Take it out")).clicked() {
                self.studio.picks = Picks::default();
                stage.change(|p| {
                    let text = String::from_utf8(p.read(skin::MANIFEST)?).context("skin.json isn't text")?;
                    p.keep()?;
                    p.write(skin::MANIFEST, with_background(&text, None)?.as_bytes())?;
                    match serde_json::from_str::<Manifest>(&text).ok().and_then(|m| m.background) {
                        Some(b) if p.look().problems.iter().any(|w| w.starts_with(&b.file)) => p.remove(&b.file),
                        _ => Ok(()),
                    }
                });
            }
        });
        if let Some(b) = &mut m.background {
            let was = b.clone();
            ui.add_space(6.0);
            ui.label(RichText::new("How much of it shows").font(theme::font(13.5)).color(theme::BODY()));
            ui.scope(|ui| {
                ui.spacing_mut().slider_width = (w - 8.0).max(60.0);
                ui.visuals_mut().widgets.inactive.bg_fill = theme::mix(theme::SIDE(), theme::TEXT(), 0.22);
                ui.visuals_mut().selection.bg_fill = theme::EMBER();
                ui.add(egui::Slider::new(&mut b.show, Background::SHOW).show_value(false).trailing_fill(true));
            });
            let (row, resp) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click());
            let whole = b.whole_window();
            ui.painter().text(pos2(row.left(), row.center().y), Align2::LEFT_CENTER, "Behind the lists too", theme::font(14.0), theme::BODY());
            paint_switch(ui, Rect::from_min_size(pos2(row.right() - 42.0, row.center().y - 12.0), vec2(42.0, 24.0)), whole, resp.hovered(), resp.id.with("switch"));
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                b.under = if whole { "chat".into() } else { "window".into() };
            }
            if *b != was {
                self.studio.picks.behind = Some(b.clone());
                changed = true;
            }
            // (Said here too, where there's something to do about it: with the rest it's under all its colors.)
            if let Some(why) = &hard {
                let words = RichText::new("Some words are hard to read over it: show less of it, or make them lighter.").font(theme::font(13.0)).color(theme::readable(super::desk::AMBER, theme::SIDE(), 4.5));
                ui.add(egui::Label::new(words).wrap()).on_hover_text(why);
            }
        }
        ui.add_space(16.0);
        ui.label(small("Its colors"));
        ui.add_space(6.0);
        let palette = m.palette();
        let mut picked = None;
        for (key, label) in NAMED {
            let i = skin::COLORS.iter().position(|(k, _)| *k == key).unwrap_or(0);
            let mut c = palette[i];
            ui.horizontal(|ui| {
                ui.set_height(30.0);
                let is = ui.push_id(key, |ui| pick(ui, &mut c)).inner;
                ui.add_space(4.0);
                ui.add(egui::Label::new(RichText::new(label).font(theme::font(14.0)).color(theme::BODY())).truncate().selectable(false));
                if is {
                    picked = Some((key.to_string(), c));
                }
            });
            if key == "ember" && palette != matched(palette[i]) {
                let b = egui::Button::new(RichText::new("Match the rest to it").font(theme::font(13.5)).color(theme::TEXT())).fill(theme::ELEV2()).corner_radius(theme::r(7)).min_size(vec2(w, 28.0));
                if ui.add_sized(vec2(w, 28.0), b).on_hover_text("Every other color, in keeping with this one").clicked() {
                    self.studio.picks = Picks::default();
                    let all = matched(palette[i]);
                    skin::COLORS.iter().zip(all).for_each(|((k, _), c)| _ = m.colors.insert(k.to_string(), color_hex(c)));
                    if self.studio.wore.is_some() {
                        self.looks.recolor(&m);
                    }
                    // (Undo has it as it was: it may have been an hour's work.)
                    stage.change(move |p| {
                        p.keep()?;
                        begins_with(p, &all)
                    });
                }
                ui.add_space(6.0);
            }
        }
        if let Some((key, c)) = picked {
            // (One that's waiting yet is written first.)
            if self.studio.picks.color.as_ref().is_some_and(|(k, _)| *k != key) {
                self.skin_picks(ui, stage, true);
            }
            m.colors.insert(key.clone(), color_hex(c));
            self.studio.picks.color = Some((key, c));
            changed = true;
        }
        if changed {
            self.studio.picks.at = Some(Instant::now());
            if self.studio.wore.is_some() {
                self.looks.recolor(&m);
            }
            ui.ctx().request_repaint();
        }
        ui.add_space(18.0);
    }

    /// A little Pyr, with a bit of everything that has a color of its own.
    pub(super) fn little_skin(&mut self, ui: &mut egui::Ui, r: Rect) {
        if self.studio.wore.is_none() {
            ui.painter().rect_filled(r, theme::r(10), theme::SIDE());
            let words = if self.studio.wear { "It'll be on once skin.json is right." } else { "Pyr's in your own skin just now." };
            ui.painter().text(r.center(), Align2::CENTER_CENTER, words, theme::font(14.5), theme::MUTED());
            return;
        }
        let picture = self.looks.picture().map(|t| (t.id(), t.size_vec2()));
        // (A voice moves, if this skin has a way of its own to show one.)
        let voice = crate::meter::of_the_skin().map(|_| self.meters.demo(ui.input(|i| i.time)));
        if voice.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }
        little(ui, r, picture, voice.as_ref(), &theme::panel, false);
    }
}

/// Pyr with the skin on that all of it has on now, and a bit of everything that has a color of its own. `picture`: what's behind it, and how big that is; `voice`: what somebody in the
/// call is saying; `panel`: a panel's color, with as much of the picture as it lets through (the chat's, or not). (`real`: as wide as its panels are in the real one, and with a chat that goes down to its box.)
fn little(ui: &mut egui::Ui, r: Rect, picture: Option<(egui::TextureId, egui::Vec2)>, voice: Option<&crate::meter::Track>, panel: &dyn Fn(Color32, bool) -> Color32, real: bool) {
    {
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        // (Its corners are the card's.)
        let c = if real { 0 } else { 10 };
        let (left, right) = (CornerRadius { nw: c, sw: c, ne: 0, se: 0 }, CornerRadius { nw: 0, sw: 0, ne: c, se: c });
        let all = if real { CornerRadius::ZERO } else { theme::r(10) };
        p.rect_filled(r, all, theme::MAIN());
        // (Its picture goes behind all of it, as in the real one, and the panels let it through as they do there.)
        if let Some((tex, size)) = picture {
            p.add(egui::epaint::RectShape::filled(r, all, Color32::WHITE).with_texture(tex, crate::plugins::ui::cover_uv(size, r.size())));
        }
        // (Where it's narrow whoever's there goes first, and then the channels: what there is most of is the chat.)
        let slim = r.width() < if real { 860.0 } else { 560.0 };
        let list_w = if r.width() < 380.0 { 0.0 } else if real { 240.0 } else if slim { 140.0 } else { 178.0 };
        let (rail_w, people_w) = (if real { 72.0 } else { 54.0 }, if slim { 0.0 } else if real { 240.0 } else { 150.0 });
        let rail = Rect::from_min_size(r.min, vec2(rail_w, r.height()));
        let list = Rect::from_min_size(pos2(rail.right(), r.top()), vec2(list_w, r.height()));
        let people = Rect::from_min_max(pos2(r.right() - people_w, r.top()), r.max);
        let chat = Rect::from_min_max(pos2(list.right(), r.top()), pos2(people.left(), r.bottom()));
        p.rect_filled(rail, left, panel(theme::RAIL(), false));
        p.rect_filled(list, 0.0, panel(theme::SIDE(), false));
        p.rect_filled(people, right, panel(theme::SIDE(), false));
        p.rect_filled(chat, if slim { right } else { CornerRadius::ZERO }, if picture.is_some() { panel(theme::MAIN(), true) } else { theme::MAIN() });
        let round = CornerRadius::same(255);
        // The servers.
        let (big, step) = if real { (48.0, 62.0) } else { (38.0, 48.0) };
        for (i, (word, on)) in [("C", true), ("P", false), ("G", false)].into_iter().enumerate() {
            let c = pos2(rail.center().x, r.top() + 34.0 + i as f32 * step);
            let b = Rect::from_center_size(c, vec2(big, big));
            p.rect_filled(b, if on { CornerRadius::same(12) } else { round }, if on { theme::EMBER() } else { theme::ELEV() });
            p.text(c, Align2::CENTER_CENTER, word, theme::bold_font(15.0), if on { theme::on_ember() } else { theme::TEXT() });
            if on {
                p.rect_filled(Rect::from_center_size(pos2(rail.left() + 2.0, c.y), vec2(4.0, 24.0)), 2.0, theme::TEXT());
            } else if i == 1 {
                p.circle_filled(b.right_bottom() - vec2(5.0, 5.0), 8.0, theme::LIVE());
                p.text(b.right_bottom() - vec2(5.0, 5.0), Align2::CENTER_CENTER, "2", theme::bold_font(11.0), Color32::WHITE);
            }
        }
        // The channels, with somebody speaking in one.
        if list_w > 0.0 {
            let (x, mut y) = (list.left() + 14.0, r.top() + 24.0);
            p.text(pos2(x, y), Align2::LEFT_CENTER, "Campfire", theme::bold_font(15.0), theme::TEXT());
            p.hline(list.x_range(), y + 18.0, Stroke::new(1.0f32, theme::SHADOW_LINE()));
            y += 38.0;
            for (name, is) in [("general", 0), ("clips", 1), ("game-night", 2)] {
                let row = Rect::from_min_size(pos2(list.left() + 8.0, y - 14.0), vec2(list.width() - 16.0, 28.0));
                match is {
                    0 => theme::selected(&p, row, 7, theme::ELEV2()),
                    2 => _ = p.rect_filled(row, theme::r(7), theme::HOVER()),
                    _ => {}
                }
                p.text(pos2(x, y), Align2::LEFT_CENTER, format!("# {name}"), if is == 0 { theme::bold_font(14.0) } else { theme::font(14.0) }, if is == 0 { theme::TEXT() } else { theme::MUTED() });
                y += 30.0;
            }
            y += 8.0;
            icons::speaker(&p, Rect::from_center_size(pos2(x + 7.0, y), vec2(14.0, 14.0)), theme::MUTED());
            p.text(pos2(x + 20.0, y), Align2::LEFT_CENTER, "Lounge", theme::font(14.0), theme::MUTED());
            y += 26.0;
            for (name, speaks) in [("Mara", true), ("Theo", false)] {
                face(&p, pos2(x + 18.0, y), 9.0, name, speaks);
                p.text(pos2(x + 34.0, y), Align2::LEFT_CENTER, name, theme::font(13.5), if speaks { theme::TEXT() } else { theme::MUTED() });
                // (And what she says, as this skin has voices look, if it does.)
                if let Some((t, style)) = voice.zip(crate::meter::of_the_skin()).filter(|(_, s)| speaks && *s != crate::meter::Style::Glow) {
                    crate::meter::paint(&p, Rect::from_min_max(pos2((x + 78.0).max(list.right() - 92.0), y - 7.0), pos2(list.right() - 12.0, y + 7.0)), style, t, true);
                }
                y += 26.0;
            }
            let live = Rect::from_min_size(pos2(x + 74.0, y - 34.0), vec2(34.0, 16.0));
            p.rect_filled(live, theme::r(5), theme::LIVE());
            p.text(live.center(), Align2::CENTER_CENTER, "LIVE", theme::bold_font(10.0), Color32::WHITE);
            // Who I am, at the foot of them.
            let me = Rect::from_min_max(pos2(list.left(), list.bottom() - 52.0), list.max);
            p.rect_filled(me, 0.0, panel(theme::SIDE_DARK(), false));
            face(&p, pos2(x + 12.0, me.center().y), 13.0, "Blue", false);
            p.circle_filled(pos2(x + 22.0, me.center().y + 9.0), 4.5, theme::ONLINE());
            p.text(pos2(x + 34.0, me.center().y - 7.0), Align2::LEFT_CENTER, "You", theme::bold_font(13.5), theme::TEXT());
            p.text(pos2(x + 34.0, me.center().y + 9.0), Align2::LEFT_CENTER, "Online", theme::font(12.0), theme::DIM());
        }
        // The chat.
        let mut c = ui.new_child(UiBuilder::new().id_salt("little-skin").max_rect(chat.shrink2(vec2(18.0, 14.0))).layout(Layout::top_down(Align::Min)));
        // (What there's no room for ends over the message box, and doesn't come out under it.)
        c.set_clip_rect(chat.with_max_y(chat.bottom() - 62.0).intersect(ui.clip_rect()));
        c.label(RichText::new("# general").font(theme::bold_font(15.0)).color(theme::TEXT()));
        p.hline(chat.x_range(), c.cursor().top() + 4.0, Stroke::new(1.0f32, theme::SHADOW_LINE()));
        c.add_space(16.0);
        // (In the real one what's said last is over the box: how high all of it is is known from the time it was drawn before.)
        let high = egui::Id::new("little-pyr-high");
        if real {
            let its: f32 = ui.ctx().data(|d| d.get_temp(high)).unwrap_or(0.0);
            c.add_space((chat.bottom() - 74.0 - its - c.cursor().top()).max(0.0));
        }
        let from = c.cursor().top();
        let me = ["You".to_string()];
        let word = |ui: &mut egui::Ui, who: &str, ink: Color32, text: &str| {
            // (Somebody means me: that row's lit, as the chat has it.)
            let (top, lit) = (ui.cursor().top(), text.contains("@You").then(|| ui.painter().add(egui::Shape::Noop)));
            let row = ui.horizontal_top(|ui| {
                let (f, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
                face(ui.painter(), f.center(), 16.0, who, false);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(who).font(theme::bold_font(14.5)).color(ink));
                        ui.label(RichText::new("9:41 PM").font(theme::font(11.5)).color(theme::DIM()));
                    });
                    crate::markdown::show(ui, text, theme::BODY(), &me, &mut |_| None);
                });
            });
            if let Some(at) = lit {
                let r = Rect::from_min_max(pos2(chat.left(), top - 3.0), pos2(chat.right(), row.response.rect.bottom() + 3.0));
                ui.painter().set(at, egui::Shape::rect_filled(r, 0, theme::means_me()));
                ui.painter().line_segment([r.left_top(), r.left_bottom()], Stroke::new(2.0f32, theme::GLOW()));
            }
            ui.add_space(8.0);
        };
        if real {
            for (who, ink, text) in [
                ("Theo", theme::ADMIN(), "Cards or a movie tonight?"),
                ("Juno", theme::TEXT(), "Cards. I still owe Mara a rematch from the last time, and the time before that, and she's been far too nice about it."),
                ("Mara", theme::OWNER(), "Three rematches. I'm keeping score."),
                ("Wren", theme::TEXT(), "I'm away till Thursday. Have fun, and don't let him pick the music!"),
            ] {
                word(&mut c, who, ink, text);
            }
        }
        word(&mut c, "Mara", theme::OWNER(), "Game night on Friday? The list's here: https://pyr.gg");
        // (In a small one he makes room for the buttons: those are what a skin's seen by first.)
        if list_w > 0.0 {
            word(&mut c, "Theo", theme::ADMIN(), "I'm in. `/roll 2d6` says so too.");
        }
        word(&mut c, "Juno", theme::TEXT(), "@You bring the snacks!");
        c.horizontal(|ui| {
            ui.add_space(42.0);
            for (e, n, mine) in [("🍕", 3, true), ("🔥", 1, false)] {
                crate::emoji_picker::reaction_pill(ui, e, n, mine, &mut |_| None);
            }
        });
        c.add_space(14.0);
        c.horizontal(|ui| {
            ui.add_space(42.0);
            // (One that goes on to the next line is under the first, and not out at the edge.)
            ui.vertical(|ui| {
                ui.horizontal_wrapped(|ui| {
                    _ = ui.add(theme::primary_button("Join the call"));
                    _ = ui.button("Later");
                    _ = ui.add(egui::Button::new(RichText::new("Leave").color(theme::LIVE())));
                })
            });
        });
        c.add_space(6.0);
        c.horizontal(|ui| {
            ui.add_space(42.0);
            let (s, resp) = ui.allocate_exact_size(vec2(42.0, 24.0), Sense::hover());
            paint_switch(ui, s, true, false, resp.id);
            ui.label(RichText::new("Tell me when it starts").font(theme::font(14.0)).color(theme::MUTED()));
        });
        let its = c.cursor().top() - from;
        ui.ctx().data_mut(|d| d.insert_temp(high, its));
        let b = Rect::from_min_max(pos2(chat.left() + 14.0, chat.bottom() - 56.0), chat.max - vec2(14.0, 14.0));
        p.rect_filled(b, theme::r(10), theme::ELEV());
        p.rect_stroke(b, theme::r(10), Stroke::new(1.0f32, theme::LINE()), StrokeKind::Inside);
        icons::plus(&p, Rect::from_center_size(pos2(b.left() + 20.0, b.center().y), vec2(14.0, 14.0)), theme::MUTED(), 2.0);
        p.text(pos2(b.left() + 40.0, b.center().y), Align2::LEFT_CENTER, "Message #general", theme::font(14.0), theme::DIM());
        // Who's here.
        if people_w > 0.0 {
            let (x, mut y) = (people.left() + 14.0, r.top() + 26.0);
            for (head, them) in [("OWNER — 1", vec![("Mara", theme::OWNER(), true)]), ("ONLINE — 2", vec![("Theo", theme::ADMIN(), true), ("Juno", theme::TEXT(), true)]), ("OFFLINE — 1", vec![("Wren", theme::DIM(), false)])] {
                p.text(pos2(x, y), Align2::LEFT_CENTER, head, theme::bold_font(11.0), theme::MUTED());
                y += 24.0;
                for (name, ink, here) in them {
                    face(&p, pos2(x + 12.0, y), 12.0, name, false);
                    if here {
                        p.circle_filled(pos2(x + 21.0, y + 8.0), 4.0, theme::ONLINE());
                    }
                    p.text(pos2(x + 32.0, y), Align2::LEFT_CENTER, name, theme::font(14.0), ink);
                    y += 32.0;
                }
                y += 8.0;
            }
        }
        if !real {
            ui.painter().rect_stroke(r, theme::r(10), Stroke::new(1.0f32, theme::LINE()), StrokeKind::Inside);
        }
    }
}

/// Somebody's picture, in the shape the skin has for those, and in the color they have in Pyr. (In one made up from the skin's own, a letter was gone in the sea an AI had made.)
fn face(p: &egui::Painter, c: egui::Pos2, half: f32, name: &str, speaks: bool) {
    crate::app::avatar(p, c, half, name, name, speaks, theme::SIDE(), None);
}

/// Where the skin that's worn is from, and at which start of it.
pub type Wore = Option<(PathBuf, u64)>;

#[cfg(test)]
mod tests {
    use super::*;

    /// A color's changed, or a picture's put behind the chat, with nothing else in skin.json touched: not its order, nor how it's written.
    #[test]
    fn whats_picked_changes_that_alone() {
        let was = "{\n  \"summary\": \"by hand\", \"name\": \"Night\",\n  \"colors\": { \"ember\": \"#FF0000\", \"ember2\": \"#00ff00\" },\n  \"zzz\": 1\n}\n";
        assert_eq!(with_color(was, "ember", [1, 2, 255]).unwrap(), was.replace("#FF0000", "#0102ff"));
        assert_eq!(with_color(was, "ember2", [0, 0, 0]).unwrap(), was.replace("#00ff00", "#000000"));
        let new = with_color(was, "main", [16, 16, 16]).unwrap();
        assert!(new.contains("\"main\": \"#101010\"") && new.contains("\"ember\": \"#FF0000\"") && new.ends_with("\"zzz\": 1\n}\n"), "{new}");
        // One with no colors yet, or an empty lot of them.
        for bare in ["{ \"name\": \"A\", \"version\": \"1\" }", "{ \"name\": \"A\", \"colors\": {} }", "{\"name\":\"A\",\"colors\":{\n}}"] {
            let m: Manifest = serde_json::from_str(&with_color(bare, "side", [9, 8, 7]).unwrap()).unwrap();
            assert_eq!((m.name.as_str(), m.colors["side"].as_str()), ("A", "#090807"), "{bare}");
        }
        let b = Background { file: "back.jpg".into(), show: 0.4, under: "window".into() };
        let with = with_background(was, Some(&b)).unwrap();
        assert!(with.starts_with(was.trim_end().trim_end_matches('}').trim_end()) && serde_json::from_str::<Manifest>(&with).unwrap().background == Some(b.clone()), "{with}");
        let other = Background { file: "b.png".into(), ..b };
        let with = with_background(&with, Some(&other)).unwrap();
        assert_eq!(serde_json::from_str::<Manifest>(&with).unwrap().background, Some(other.clone()));
        assert_eq!(with_background(&with, None).unwrap().split_whitespace().collect::<String>(), was.split_whitespace().collect::<String>(), "and out again");
        let first = "{ \"background\": { \"file\": \"a.png\" }, \"name\": \"A\" }";
        let m: Manifest = serde_json::from_str(&with_background(first, None).unwrap()).unwrap();
        assert!(m.background.is_none() && m.name == "A");
        assert!(with_color("{ \"name\": ", "main", [0; 3]).is_err());
    }

    /// Opened, dragged about in and typed in. (Its box was asked whether it was being written in with egui's data in hand: all of Pyr stood still for good as the first one was
    /// opened.)
    #[test]
    fn a_color_is_picked_by_hand() {
        use egui::{Event, Modifiers, PointerButton, Pos2};
        let (done, came) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let mut c = [255u8, 0, 0];
            let mut frame = |events: Vec<Event>| {
                let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 600.0))), events, ..Default::default() };
                let _ = ctx.run(raw, |ctx| _ = egui::CentralPanel::default().show(ctx, |ui| pick(ui, &mut c)));
                c
            };
            let press = |pos: Pos2, pressed: bool| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            let click = |pos: Pos2, frame: &mut dyn FnMut(Vec<Event>) -> [u8; 3]| {
                frame(vec![Event::PointerMoved(pos)]);
                frame(vec![press(pos, true)]);
                frame(vec![press(pos, false)]);
                frame(vec![])
            };
            frame(vec![]);
            assert_eq!(click(pos2(20.0, 18.0), &mut frame), [255, 0, 0], "it's only open");
            // In the middle of the square: half as strong, and half as light.
            let half = click(pos2(128.0, 112.0), &mut frame);
            let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) < 26);
            assert!(near(half, [128, 64, 64]), "{half:?}");
            // Along the strip: another hue, as strong and as light. (Wherever on it, it isn't red any more.)
            let blue = click(pos2(170.0, 201.0), &mut frame);
            assert!(near([*blue.iter().max().unwrap(), *blue.iter().min().unwrap(), 0], [half[0], half[1], 0]) && blue[2] > blue[0], "{blue:?} {half:?}");
            // And written.
            click(pos2(60.0, 228.0), &mut frame);
            frame(vec![Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND }]);
            assert_eq!(frame(vec![Event::Text("#00ff88".into())]), [0, 255, 136]);
            done.send(()).unwrap();
        });
        came.recv_timeout(Duration::from_secs(30)).expect("it stood still, or it wasn't right");
    }

    /// A color goes into its hue, its strength and its lightness and comes out of them as it was; and every other color in keeping with one is as light as Pyr's own is, so what
    /// could be read can be.
    #[test]
    fn the_rest_goes_with_the_one_thats_picked() {
        for c in [[0, 0, 0], [255, 255, 255], [255, 122, 61], [12, 200, 199], [90, 90, 91], [1, 0, 255], [138, 64, 28]] {
            assert_eq!(rgb(hsv(c)), c);
        }
        assert_eq!((rgb([0.0, 1.0, 1.0]), rgb([1.0 / 3.0, 1.0, 1.0]), rgb([2.0 / 3.0, 1.0, 0.5])), ([255, 0, 0], [0, 255, 0], [0, 0, 128]));
        let at = |p: &[[u8; 3]; 25], k: &str| p[skin::COLORS.iter().position(|(n, _)| *n == k).unwrap()];
        let own = matched(at(&skin::CAMPFIRE, "ember"));
        assert!(own.iter().zip(skin::CAMPFIRE).all(|(a, b)| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1)), "Pyr's own is in keeping with itself");
        let blue = matched([61, 196, 255]);
        assert_eq!((at(&blue, "ember"), at(&blue, "live"), at(&blue, "online"), at(&blue, "owner")), ([61, 196, 255], at(&skin::CAMPFIRE, "live"), at(&skin::CAMPFIRE, "online"), at(&skin::CAMPFIRE, "owner")));
        for (k, _) in skin::COLORS {
            let (a, b) = (at(&blue, k), at(&skin::CAMPFIRE, k));
            assert!(*k == "ember" || a.iter().max().unwrap().abs_diff(*b.iter().max().unwrap()) <= 1, "{k}: {a:?} {b:?}");
        }
        let [r, _, b] = at(&blue, "main");
        assert!(b > r, "its chat is a blue dark");
        assert!(matched([128, 128, 128]).iter().zip(skin::COLORS).all(|(c, (k, _))| ["online", "live", "owner"].contains(k) || c.iter().max().unwrap() - c.iter().min().unwrap() <= 1), "grey goes with grey");
    }

    /// A new one begins with the colors that are worn, each where it was.
    #[test]
    fn a_new_one_begins_as_it_is() {
        let d = std::env::temp_dir().join(format!("pyr-skin-begins-{}-{}", std::process::id(), pyr_proto::now_ms()));
        std::fs::create_dir_all(&d).unwrap();
        let p = pyr_engine::studio::start(&d, Sort::Skin, "Night", "Rae").unwrap();
        let mine: [[u8; 3]; 25] = std::array::from_fn(|i| [i as u8 * 9, 255 - i as u8, 40]);
        begins_with(&p, &mine).unwrap();
        let text = String::from_utf8(p.read(skin::MANIFEST).unwrap()).unwrap();
        let m: Manifest = serde_json::from_str(&text).unwrap();
        assert_eq!((m.palette(), m.name.as_str(), m.author.as_str()), (mine, "Night", "Rae"));
        assert_eq!(text.lines().count(), skin::starter("Night", "Rae").lines().count());
        let _ = std::fs::remove_dir_all(d);
    }

    /// A picture that's dropped on a skin with none goes behind its chat, made to fit, in the settings the skin has for one; the next is only put in, and one that's chosen for it
    /// takes its place. Undo has it as it was.
    #[test]
    fn a_picture_goes_behind_the_chat() {
        let d = std::env::temp_dir().join(format!("pyr-skin-picture-{}-{}", std::process::id(), pyr_proto::now_ms()));
        std::fs::create_dir_all(&d).unwrap();
        let p = pyr_engine::studio::start(&d, Sort::Skin, "Night", "Rae").unwrap();
        let first = p.all().unwrap();
        let big = {
            let i = image::RgbImage::from_fn(2600, 1500, |x, y| image::Rgb([(x * 7 + y * 13) as u8 ^ (x / 3) as u8, (x * y / 7) as u8, (y * 5) as u8 ^ x as u8]));
            let mut out = std::io::Cursor::new(Vec::new());
            i.write_to(&mut out, image::ImageFormat::Png).unwrap();
            out.into_inner()
        };
        let is = || serde_json::from_slice::<Manifest>(&p.read(skin::MANIFEST).unwrap()).unwrap().background;
        behind(&p, "Our-lake.png", big.clone()).unwrap();
        assert_eq!(is(), Some(Background { file: "Our-lake.jpg".into(), ..Default::default() }));
        assert!(p.look().problems.is_empty(), "{:?}", p.look().problems);
        let text = String::from_utf8(p.read(skin::MANIFEST).unwrap()).unwrap();
        p.write(skin::MANIFEST, with_background(&text, Some(&Background { show: 0.5, under: "window".into(), ..is().unwrap() })).unwrap().as_bytes()).unwrap();
        behind(&p, "another.png", big).unwrap();
        assert_eq!(is(), Some(Background { file: "another.jpg".into(), show: 0.5, under: "window".into() }), "as much of it shows, and where it did");
        // Dropped on it with one there already, it's among its files; and another by the same name after it can be come back from.
        let small = |v: u8| {
            let mut out = std::io::Cursor::new(Vec::new());
            image::RgbImage::from_pixel(8, 8, image::Rgb([v; 3])).write_to(&mut out, image::ImageFormat::Png).unwrap();
            out.into_inner()
        };
        let n = p.ways_back().len();
        put_in(&p, "icon.png", small(9)).unwrap();
        put_in(&p, "icon.png", small(9)).unwrap();
        assert!(is().unwrap().file == "another.jpg" && p.ways_back().len() == n);
        put_in(&p, "icon.png", small(200)).unwrap();
        assert_eq!((p.ways_back().len(), p.read("icon.png").unwrap()), (n + 1, small(200)));
        assert!(p.back(|| ()).unwrap().went && p.read("icon.png").unwrap() == small(9));
        assert!(p.back(|| ()).unwrap().went && is().unwrap().file == "Our-lake.jpg");
        assert!(p.back(|| ()).unwrap().went && p.all().unwrap() == first);
        let _ = std::fs::remove_dir_all(d);
    }

    /// A file of a few KB that says it's a picture a million dots wide and high isn't read, and nothing's asked of the PC for it: that ended Pyr, in the middle of a call. And a mouse
    /// pointer that says more of itself than its picture (many a program's do) is as see-through as it was, and says nothing of that any more.
    #[test]
    fn a_picture_that_says_more_than_it_is() {
        let crc = |b: &[u8]| !b.iter().fold(!0u32, |c, b| (0..8).fold(c ^ *b as u32, |c, _| if c & 1 == 1 { (c >> 1) ^ 0xedb8_8320 } else { c >> 1 }));
        let chunk = |kind: &[u8], data: &[u8]| {
            let its = [kind, data].concat();
            [&(data.len() as u32).to_be_bytes()[..], &its, &crc(&its).to_be_bytes()].concat()
        };
        let mut own = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_fn(32, 32, |x, _| image::Rgba([255, 80, 160, if x < 16 { 0 } else { 255 }])).write_to(&mut own, image::ImageFormat::Png).unwrap();
        let own = own.into_inner();
        // (What's before its picture: the eight bytes every one begins with, and its size and kind.)
        let (head, rest) = own.split_at(8 + 25);
        let huge = |side: u32| [&own[..8], &chunk(b"IHDR", &[&side.to_be_bytes()[..], &side.to_be_bytes(), &[8, 6, 0, 0, 0]].concat()), rest].concat();
        assert!(read_whole(&own).is_ok());
        for side in [1_000_000, 60_000, 16_000] {
            let e = fitted(huge(side)).unwrap_err().to_string();
            assert!(e.contains("far too big") || e.contains("can't be read"), "{side}: {e}");
        }
        let says = [head, &chunk(b"eXIf", b"MM\0*\0\0\0\x08\0\0\0\0\0\0"), rest].concat();
        let (now, ends) = fitted(says).unwrap();
        assert_eq!(ends, Some("png"));
        assert!(!now.windows(4).any(|w| w == b"eXIf"));
        let i = image::load_from_memory(&now).unwrap().to_rgba8();
        assert_eq!((i.get_pixel(2, 2).0[3], i.get_pixel(30, 2).0), (0, [255, 80, 160, 255]));
        assert_eq!(fitted(own.clone()).unwrap(), (own, None), "one that says nothing is left as it is");
    }

    /// Its words are read over its picture, not over the chat's own color alone: what can't be is said, with how hard it is. Where nothing of that shows, or it's calm, there's nothing
    /// to say; and the lists only count where it's behind them.
    #[test]
    fn whats_hard_to_read_over_a_picture_is_said() {
        let files = |show: f32, under: &str, light: u8| {
            let mut out = std::io::Cursor::new(Vec::new());
            image::RgbImage::from_fn(400, 250, |x, _| image::Rgb([if x > 300 { light } else { 10 }; 3])).write_to(&mut out, image::ImageFormat::Png).unwrap();
            let text = with_background(&skin::starter("Night", "Rae"), Some(&Background { file: "a.png".into(), show, under: under.into() })).unwrap();
            vec![(skin::MANIFEST.to_string(), text.into_bytes()), ("a.png".to_string(), out.into_inner())]
        };
        assert_eq!(over_its_picture(&files(0.6, "window", 40)), None);
        assert_eq!(over_its_picture(&files(0.1, "window", 255)), None);
        let said = over_its_picture(&files(0.6, "chat", 255)).unwrap();
        assert!(said.contains("body ") && said.contains("dim ") && !said.contains("in the lists"), "{said}");
        assert!(over_its_picture(&files(0.6, "window", 255)).unwrap().contains("muted in the lists"));
        assert_eq!(over_its_picture(&files(0.6, "chat", 255)[..1]), None, "its picture isn't there");
        // Where that is; and what's said would do does: so much of it and no more, or other colors.
        let h = hard_to_read(&files(0.6, "chat", 255)).unwrap();
        assert!(h.lightest && (h.at.0 - 0.875).abs() < 0.02 && (h.at.1 - 0.5).abs() < 0.02, "{h:?}");
        let less = h.less.unwrap();
        assert!((0.1..0.6).contains(&less) && said.contains(&format!("background.show at {less:.2}")) && said.contains("88% across and 50% down"), "{said}");
        assert!(over_its_picture(&files(less, "chat", 255)).is_none() && over_its_picture(&files(less + 0.02, "chat", 255)).is_some());
        // (With more of it than this nothing could be: neither white nor black.)
        let mut other = files(0.3, "window", 255);
        let mut text = String::from_utf8(other[0].1.clone()).unwrap();
        for (k, .., better) in hard_to_read(&other).unwrap().words {
            text = with_color(&text, k, better.unwrap()).unwrap();
        }
        other[0].1 = text.into_bytes();
        assert_eq!(over_its_picture(&other), None);
        // Nor is one looked for where there's no such much. (That never came to an end.)
        let mut endless = files(0.6, "chat", 255);
        endless[0].1 = String::from_utf8(endless[0].1.clone()).unwrap().replace("0.60", "1e39").replace("#f2ebe3", "#101010").into_bytes();
        assert!(String::from_utf8_lossy(&endless[0].1).contains("1e39"));
        assert_eq!(over_its_picture(&endless), None);
        // A picture too big for the Library isn't opened for that.
        let mut huge = files(0.6, "chat", 255);
        huge[1].1[16..20].copy_from_slice(&9_000u32.to_be_bytes());
        assert_eq!(over_its_picture(&huge), None);
    }

    /// An AI sees it as Pyr wears it, at any shape, with words on it: its picture cut as a window of that shape cuts it, and as much of that as each part lets through. A part of it's the
    /// same, nearer.
    #[test]
    fn its_seen_as_its_worn() {
        let files = |under: &str| {
            let mut out = std::io::Cursor::new(Vec::new());
            // (Red on the left, blue on the right, and green in between.)
            image::RgbImage::from_fn(400, 250, |x, _| image::Rgb(if x < 100 { [255, 0, 0] } else if x >= 300 { [0, 0, 255] } else { [0, 255, 0] })).write_to(&mut out, image::ImageFormat::Png).unwrap();
            let text = with_background(&skin::starter("Night", "Rae"), Some(&Background { file: "a.png".into(), show: 0.5, under: under.into() })).unwrap();
            vec![(skin::MANIFEST.to_string(), text.into_bytes()), ("a.png".to_string(), out.into_inner())]
        };
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let _ = ctx.run(Default::default(), |_| {});
        let seen = |under: &str, window: (u32, u32), part: Option<[f32; 4]>| {
            let (size, dots) = as_worn(&ctx, &files(under), window, part);
            image::RgbaImage::from_raw(size[0], size[1], dots).unwrap()
        };
        let most = |i: &image::RgbaImage, x: u32, y: u32| { let p = i.get_pixel(x, y).0; (0..3).max_by_key(|n| p[*n]).unwrap() };
        let i = seen("window", (1600, 1000), None);
        assert_eq!(i.dimensions(), (1600, 1000));
        assert_eq!((most(&i, 5, 700), most(&i, 800, 60), most(&i, 1590, 700)), (0, 1, 2));
        // (There are words on it, and more of them than a few: in the chat, over its box, and in the lists.)
        let light = |i: &image::RgbaImage, x: std::ops::Range<u32>, y: std::ops::Range<u32>| y.flat_map(|y| x.clone().map(move |x| (x, y))).filter(|(x, y)| i.get_pixel(*x, *y).0[..3].iter().all(|v| *v > 170)).count();
        assert!(light(&i, 320..1350, 500..900) > 2000 && light(&i, 80..310, 0..260) > 300 && light(&i, 1365..1600, 0..260) > 200, "{} {} {}", light(&i, 320..1350, 500..900), light(&i, 80..310, 0..260), light(&i, 1365..1600, 0..260));
        // In a tall one its sides are cut off.
        let i = seen("window", (600, 800), None);
        assert_eq!((i.dimensions(), most(&i, 5, 800), most(&i, 895, 800)), ((900, 1200), 1, 1));
        // Only behind the chat, the lists are in their own color alone.
        let i = seen("chat", (1600, 1000), None);
        let side = color(&serde_json::from_slice::<Manifest>(&files("chat")[0].1).unwrap().palette(), "side");
        assert_eq!((&i.get_pixel(200, 700).0[..3], most(&i, 800, 60)), (&side[..], 1));
        // The left end of the chat, four times as near.
        let whole = seen("window", (1600, 1000), None);
        let part = seen("window", (1600, 1000), Some([320.0, 600.0, 400.0, 250.0]));
        assert_eq!(part.dimensions(), (1600, 1000));
        let of = |i: &image::RgbaImage, x: u32, y: u32, n: u32| (0..n * n).map(|k| i.get_pixel(x + k % n, y + k / n).0[1] as u32).sum::<u32>() / (n * n);
        assert!((0..20).all(|k| of(&part, k * 80, k * 45, 64).abs_diff(of(&whole, 320 + k * 20, 600 + k * 45 / 4, 16)) < 22));
        assert_eq!(seen("window", (100, 9000), Some([-5.0, 9e9, 1.0, f32::MAX])).dimensions(), (40, 1200), "whatever's asked for");
        // One that's all but a line is as big as it is, and no bigger: made as wide as the window first, it took seventeen gigabytes, and there was no Pyr.
        for (w, h) in [(1, 4096), (4096, 1), (1, 1)] {
            let mut out = std::io::Cursor::new(Vec::new());
            image::RgbImage::from_pixel(w, h, image::Rgb([0, 255, 0])).write_to(&mut out, image::ImageFormat::Png).unwrap();
            let mut f = files("window");
            f[1].1 = out.into_inner();
            let (size, dots) = as_worn(&ctx, &f, (1600, 1000), None);
            assert_eq!((size, dots[..3].iter().max()), ([1600, 1000], Some(&dots[1])));
        }
    }

    /// Where its picture's see-through there's the skin's own color under it, in what an AI's shown and in what's said of its words, as in the window.
    #[test]
    fn whats_see_through_is_on_its_own_color() {
        let glow = image::DynamicImage::ImageRgba8(image::RgbaImage::from_fn(4, 1, |x, _| image::Rgba([255, 255, 255, [0, 51, 255, 0][x as usize]])));
        let i = over(glow, [10, 20, 30]);
        assert_eq!(i.pixels().map(|p| p.0).collect::<Vec<_>>(), [[10, 20, 30], [59, 67, 75], [255, 255, 255], [10, 20, 30]]);
        assert_eq!(over(image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(1, 1, image::Rgb([1, 2, 3]))), [9, 9, 9]).get_pixel(0, 0).0, [1, 2, 3]);
    }

    /// What came off a camera is made to fit; what fits is left as it is.
    #[test]
    fn a_big_picture_is_made_to_fit() {
        let noise = |w: u32, h: u32| image::RgbImage::from_fn(w, h, |x, y| image::Rgb([(x * 7 + y * 13) as u8 ^ (x / 3) as u8, (x * y / 7) as u8, (y * 5) as u8 ^ x as u8]));
        let png = |i: &image::RgbImage| {
            let mut out = std::io::Cursor::new(Vec::new());
            i.write_to(&mut out, image::ImageFormat::Png).unwrap();
            out.into_inner()
        };
        let small = png(&noise(64, 40));
        assert_eq!(fitted(small.clone()).unwrap(), (small, None));
        let (made, ends) = fitted(png(&noise(3000, 1700))).unwrap();
        assert!(made.len() <= skin::MAX_FILE && ends == Some("jpg"), "{} {ends:?}", made.len());
        let long = pyr_proto::control::image_size(&made).unwrap();
        assert!(long.0 <= 2560 && long.0 > long.1);
        assert!(fitted(vec![7; skin::MAX_FILE + 1]).is_err());
        // One off a phone, held upright: it says so beside its picture, and where it was. It's upright, and says neither.
        let mut jpg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut jpg).encode_image(&noise(40, 20)).unwrap();
        let mut says = b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0".to_vec();
        says.extend_from_slice(b"59.9139 N 10.7522 E");
        let mut photo = jpg[..2].to_vec();
        photo.extend_from_slice(&[0xff, 0xe1]);
        photo.extend_from_slice(&(says.len() as u16 + 2).to_be_bytes());
        photo.extend_from_slice(&says);
        photo.extend_from_slice(&jpg[2..]);
        let (made, ends) = fitted(photo).unwrap();
        assert_eq!((pyr_proto::control::image_size(&made), ends), (Some((20, 40)), Some("jpg")));
        assert!(!made.windows(4).any(|w| w == b"Exif" || w == b"59.9"));
    }

    /// A color that's picked as the project's closed is written all the same.
    #[test]
    fn whats_picked_last_is_written() {
        let d = std::env::temp_dir().join(format!("pyr-skin-picked-{}-{}", std::process::id(), pyr_proto::now_ms()));
        std::fs::create_dir_all(&d).unwrap();
        let p = pyr_engine::studio::start(&d, Sort::Skin, "Night", "Rae").unwrap();
        let mut s = super::super::Studio::new(&d);
        let around = crate::studio::running::Around { me: crate::studio::running::Person { id: "a".into(), name: "Rae".into(), talking: false, host: true }, call: Vec::new(), theme: Vec::new() };
        s.stage = Some(Stage::open(&egui::Context::default(), p.clone(), p.about(), around, Default::default()));
        s.picks = Picks { color: Some(("ember".into(), [1, 2, 3])), at: Some(Instant::now()), ..Default::default() };
        s.close();
        let t = Instant::now();
        while serde_json::from_slice::<Manifest>(&p.read(skin::MANIFEST).unwrap()).unwrap().colors.get("ember").map(String::as_str) != Some("#010203") {
            assert!(t.elapsed() < Duration::from_secs(10), "it's lost");
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn every_color_there_is_can_be_picked_once() {
        let mut a: Vec<&str> = NAMED.iter().map(|n| n.0).collect();
        let mut b: Vec<&str> = skin::COLORS.iter().map(|n| n.0).collect();
        (a.sort(), b.sort());
        assert_eq!(a, b);
    }
}
