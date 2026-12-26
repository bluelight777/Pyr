//! Pyr's own mouse pointers, 24 to choose from (0.16.28; Blue, with a picture of the cursor's Swap, which had nothing in
//! it but "No other skin you have brings a cursor": "add 24 cursor presets to choose from").
//!
//! Each is an arrow, a hand (seen from behind, as my own is), a text bar and a closed hand, painted together. One's worn
//! as a piece borrowed from a skin that's always here: it's called `cursor:<key>`, which no skin that's installed can be,
//! and [`files`] is that skin, read as any other (looks.rs).
//!
//! (0.16.29) And every other pointer Pyr shows, which were the system's: the open hand, the arrow both ways (turned for the other
//! three), the one every way, no entry, the hourglass and the crosshair. Blue: "when I put the cursor over the 100% I see a double
//! sided arrow that doesn't follow the theme of the cursor, please add all those to the cursor designs". A set's three hands are
//! one hand, open, pointing and closed: as wide and as long in the finger as each other, with a thumb.

/// How big they are, at a screen's 100%.
const SIZE: u32 = 32;
const KINDS: [&str; 10] = ["normal", "pointing", "typing", "open", "dragging", "resizing", "moving", "not_allowed", "waiting", "aiming"];
/// The arrow both ways' other three, for a set that has them drawn (pixels don't turn well).
const WAYS: [&str; 3] = ["resizing_vertical", "resizing_nwse", "resizing_nesw"];
const PREFIX: &str = "cursor:";

pub struct Set {
    key: &'static str,
    pub name: &'static str,
    /// Its pictures, in [`KINDS`]' order, and the pixel of each that clicks.
    pictures: [&'static [u8]; KINDS.len()],
    at: [[u32; 2]; KINDS.len()],
    /// And in [`WAYS`]', if it has them.
    ways: Option<[(&'static [u8], [u32; 2]); WAYS.len()]>,
}

/// One painted for Pyr (`assets/cursors/<key>`).
macro_rules! painted {
    ($key:literal, $name:literal, $at:expr) => {
        Set {
            key: $key,
            name: $name,
            pictures: [
                include_bytes!(concat!("../assets/cursors/", $key, "/normal.webp")),
                include_bytes!(concat!("../assets/cursors/", $key, "/pointing.webp")),
                include_bytes!(concat!("../assets/cursors/", $key, "/typing.webp")),
                include_bytes!(concat!("../assets/cursors/", $key, "/open.webp")),
                include_bytes!(concat!("../assets/cursors/", $key, "/dragging.webp")),
                include_bytes!(concat!("../assets/cursors/", $key, "/resizing.webp")),
                include_bytes!(concat!("../assets/cursors/", $key, "/moving.webp")),
                include_bytes!(concat!("../assets/cursors/", $key, "/not_allowed.webp")),
                include_bytes!(concat!("../assets/cursors/", $key, "/waiting.webp")),
                include_bytes!(concat!("../assets/cursors/", $key, "/aiming.webp")),
            ],
            at: $at,
            ways: None,
        }
    };
}

/// As they're shown to choose from, [`ACROSS`] a row, and as they are on [`ALL_PICTURE`].
pub static ALL: [Set; 24] = [
    painted!("fire", "Fire", [[17, 3], [50, 11], [64, 64], [71, 76], [64, 63], [64, 68], [64, 68], [65, 66], [64, 69], [64, 64]]),
    painted!("midnight", "Midnight", [[5, 4], [55, 9], [63, 64], [70, 82], [64, 64], [63, 64], [63, 63], [63, 63], [63, 64], [64, 64]]),
    painted!("crystal", "Crystal", [[5, 4], [54, 10], [64, 64], [72, 81], [64, 63], [63, 64], [64, 63], [64, 64], [64, 64], [64, 64]]),
    painted!("chrome", "Chrome", [[5, 4], [54, 10], [63, 64], [71, 80], [64, 63], [63, 64], [64, 63], [64, 64], [64, 64], [64, 64]]),
    painted!("gold", "Gold", [[5, 4], [53, 12], [63, 64], [71, 82], [64, 63], [64, 64], [64, 63], [64, 64], [64, 64], [64, 64]]),
    painted!("neon", "Neon", [[9, 7], [54, 13], [63, 64], [70, 78], [63, 63], [64, 63], [64, 63], [64, 63], [56, 64], [64, 63]]),
    painted!("aurora", "Aurora", [[6, 4], [53, 9], [64, 64], [73, 83], [63, 64], [64, 64], [64, 64], [64, 64], [64, 64], [63, 63]]),
    painted!("galaxy", "Galaxy", [[6, 4], [53, 10], [64, 64], [71, 82], [64, 64], [63, 64], [64, 64], [64, 64], [64, 64], [64, 64]]),
    painted!("ice", "Ice", [[5, 4], [52, 12], [64, 64], [71, 81], [64, 64], [64, 64], [64, 64], [64, 64], [64, 64], [63, 64]]),
    painted!("lava", "Lava", [[8, 5], [53, 12], [63, 63], [71, 82], [64, 63], [63, 63], [63, 63], [63, 64], [64, 64], [64, 63]]),
    painted!("storm", "Storm", [[13, 4], [53, 13], [63, 63], [69, 84], [64, 63], [64, 63], [64, 63], [65, 64], [64, 64], [63, 63]]),
    painted!("emerald", "Emerald", [[5, 4], [51, 10], [64, 64], [72, 81], [64, 63], [64, 64], [63, 63], [64, 64], [64, 64], [64, 64]]),
    painted!("ruby", "Ruby", [[5, 4], [53, 13], [63, 63], [71, 80], [64, 63], [64, 64], [64, 63], [64, 64], [64, 64], [64, 64]]),
    painted!("obsidian", "Obsidian", [[8, 5], [52, 10], [64, 64], [72, 82], [64, 63], [64, 63], [64, 64], [64, 64], [64, 64], [64, 64]]),
    painted!("slime", "Slime", [[9, 4], [52, 10], [63, 63], [75, 81], [63, 64], [64, 64], [64, 64], [64, 59], [64, 58], [63, 64]]),
    painted!("sakura", "Sakura", [[5, 4], [51, 13], [64, 63], [71, 80], [64, 64], [64, 63], [64, 64], [64, 63], [64, 63], [63, 64]]),
    painted!("knight", "Knight", [[3, 3], [52, 12], [64, 64], [67, 80], [64, 64], [63, 64], [63, 63], [64, 64], [64, 64], [64, 64]]),
    painted!("dragon", "Dragon", [[4, 3], [53, 11], [63, 63], [67, 88], [64, 63], [63, 64], [63, 63], [64, 63], [63, 64], [64, 64]]),
    painted!("wizard", "Wizard", [[18, 13], [52, 26], [64, 63], [69, 86], [64, 63], [64, 66], [63, 67], [64, 67], [68, 70], [64, 67]]),
    painted!("bones", "Bones", [[5, 4], [51, 10], [64, 64], [68, 82], [64, 64], [64, 64], [64, 64], [64, 64], [64, 64], [64, 64]]),
    painted!("cat", "Cat", [[9, 4], [48, 5], [63, 64], [73, 74], [64, 64], [63, 64], [63, 63], [63, 64], [65, 64], [64, 64]]),
    painted!("steampunk", "Steampunk", [[5, 4], [54, 10], [64, 64], [68, 85], [64, 64], [64, 64], [64, 63], [64, 64], [64, 63], [64, 64]]),
    painted!("candy", "Candy", [[5, 4], [53, 13], [64, 64], [70, 79], [64, 63], [64, 64], [64, 64], [64, 64], [64, 64], [64, 64]]),
    // (gorpnostic's arrow and text bar, from his skin of them; the hands and the rest drawn to go with them.)
    Set {
        key: "pixel",
        name: "Pixel",
        pictures: [
            include_bytes!("../../../skins/pixel-cursors/cursors/normal.png"),
            include_bytes!("../assets/cursors/pixel/pointing.png"),
            include_bytes!("../../../skins/pixel-cursors/cursors/typing.png"),
            include_bytes!("../assets/cursors/pixel/open.png"),
            include_bytes!("../assets/cursors/pixel/dragging.png"),
            include_bytes!("../assets/cursors/pixel/resizing.png"),
            include_bytes!("../assets/cursors/pixel/moving.png"),
            include_bytes!("../assets/cursors/pixel/not_allowed.png"),
            include_bytes!("../assets/cursors/pixel/waiting.png"),
            include_bytes!("../assets/cursors/pixel/aiming.png"),
        ],
        at: [[0, 0], [13, 4], [7, 7], [18, 20], [18, 20], [8, 8], [8, 8], [8, 8], [8, 8], [8, 8]],
        ways: Some([
            (include_bytes!("../assets/cursors/pixel/resizing_vertical.png"), [8, 8]),
            (include_bytes!("../assets/cursors/pixel/resizing_nwse.png"), [8, 8]),
            (include_bytes!("../assets/cursors/pixel/resizing_nesw.png"), [8, 8]),
        ]),
    },
];

pub const ACROSS: usize = 6;
/// All their arrows and hands on one picture, to choose from: a set's two side by side.
pub static ALL_PICTURE: &[u8] = include_bytes!("../assets/cursors/all.webp");

impl Set {
    /// What it's called where a skin's name goes (`PieceChange::from`).
    pub fn id(&self) -> String {
        format!("{PREFIX}{}", self.key)
    }

    fn skin(&self) -> Vec<(String, Vec<u8>)> {
        let ext = |b: &[u8]| if b.starts_with(b"\x89PNG") { "png" } else { "webp" };
        let mut all: Vec<(&str, &[u8], [u32; 2])> = (0..KINDS.len()).map(|i| (KINDS[i], self.pictures[i], self.at[i])).collect();
        all.extend(self.ways.iter().flatten().enumerate().map(|(i, (b, at))| (WAYS[i], *b, *at)));
        let mut cursors = serde_json::json!({ "size": SIZE });
        let mut files = vec![(pyr_proto::skin::MANIFEST.to_string(), Vec::new())];
        for (kind, picture, at) in all {
            let path = format!("cursors/{kind}.{}", ext(picture));
            cursors[kind] = serde_json::json!({ "file": path, "at": at });
            files.push((path, picture.to_vec()));
        }
        files[0].1 = serde_json::json!({ "name": self.name, "version": "1", "author": "Pyr", "cursors": cursors }).to_string().into_bytes();
        files
    }
}

/// The one that's called `id`, if it's one of these and not a skin's.
pub fn find(id: &str) -> Option<&'static Set> {
    let key = id.strip_prefix(PREFIX)?;
    ALL.iter().find(|s| s.key == key)
}

/// Its files, as a skin's.
pub fn files(id: &str) -> Option<Vec<(String, Vec<u8>)>> {
    find(id).map(Set::skin)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui;

    /// Every one of them can be put on: a skin that checks out, all of its pointers there, each clicking on what's
    /// drawn, the arrow at its tip.
    #[test]
    fn every_one_of_them_can_be_worn() {
        assert_eq!(ALL.len(), 24);
        for s in &ALL {
            let files = files(&s.id()).unwrap();
            let r = pyr_engine::skins::check(&files);
            assert!(r.ok(), "{}: {:?}", s.name, r.problems);
            assert_eq!(r.manifest.cursors.each().count(), KINDS.len() + s.ways.map_or(0, |w| w.len()), "{}", s.name);
            for (kind, c) in r.manifest.cursors.each() {
                let bytes = &files.iter().find(|(p, _)| *p == c.file).unwrap().1;
                let img = image::load_from_memory(bytes).unwrap().to_rgba8();
                assert_eq!(img.width(), img.height(), "{} {kind}", s.name);
                assert!(crate::looks::can_be_seen(&img, c.at), "{} {kind}", s.name);
                // Within a point of something solid, and for an arrow or a finger, nothing much further up.
                let near = (img.width() / SIZE).max(1) as i64;
                let solid = |x: i64, y: i64| x >= 0 && y >= 0 && x < img.width() as i64 && y < img.height() as i64 && img.get_pixel(x as u32, y as u32)[3] > 140;
                let (x, y) = (c.at[0] as i64, c.at[1] as i64);
                if kind == "aiming" {
                    // (A cross may be open at its middle, to see what's aimed at: then it's all round it.)
                    let r = 5 * near;
                    let all_round = [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().all(|(dx, dy)| (0..=r).any(|k| (-near..=near).any(|j| solid(x + dx * k + dy * j, y + dy * k + dx * j))));
                    assert!(all_round, "{} aims at nothing", s.name);
                } else {
                    assert!((-near..=near).any(|dx| (-near..=near).any(|dy| solid(x + dx, y + dy))), "{} {kind} clicks where there's nothing", s.name);
                }
                if kind == "pointing" {
                    assert!(!(0..img.width() as i64).any(|x| (0..y - 3 * near).any(|y| solid(x, y))), "{}: its hand clicks at the fingertip", s.name);
                }
                if kind == "normal" {
                    assert!(x < img.width() as i64 / 4 && y < img.height() as i64 / 4, "{}: its arrow clicks at the tip", s.name);
                }
            }
        }
        // Each by a name of its own, and none can be taken for a skin that's installed.
        let mut names: Vec<&str> = ALL.iter().map(|s| s.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), ALL.len());
        assert!(find("gold").is_none() && find("cursor:").is_none() && find("cursor:nothing").is_none() && find("cursor:gold").is_some_and(|s| s.name == "Gold"));
    }

    /// (0.16.29) Blue, over the size slider: "I see a double sided arrow that doesn't follow the theme of the cursor, please add all
    /// those to the cursor designs". Whatever pointer Pyr shows, it's the set's own: every one of egui's there is, but for none at all.
    #[test]
    fn no_pointer_is_left_to_the_system() {
        for s in &ALL {
            let all = crate::looks::pointers_of(&files(&s.id()).unwrap()).unwrap();
            for icon in egui::CursorIcon::ALL {
                let first = all.iter().find(|(_, icons, ..)| icons.contains(&icon));
                assert_eq!(first.is_some(), icon != egui::CursorIcon::None, "{}: {icon:?}", s.name);
            }
            let shows = |icon: egui::CursorIcon| all.iter().find(|(_, icons, ..)| icons.contains(&icon)).unwrap();
            // An open hand over what can be taken hold of, a closed one while it is, as big as each other across the palm; and the arrow
            // both ways turned each way it goes, longest that way.
            assert_eq!((shows(egui::CursorIcon::Grab).0, shows(egui::CursorIcon::Grabbing).0), ("open", "dragging"), "{}", s.name);
            let solid = |img: &image::RgbaImage| {
                let on: Vec<(f32, f32)> = img.enumerate_pixels().filter(|(.., p)| p[3] > 128).map(|(x, y, _)| (x as f32, y as f32)).collect();
                let far = |k: (f32, f32)| {
                    let v = on.iter().map(|p| p.0 * k.0 + p.1 * k.1);
                    v.clone().fold(f32::MIN, f32::max) - v.fold(f32::MAX, f32::min)
                };
                [far((1.0, 0.0)), far((0.0, 1.0)), far((0.707, 0.707)), far((0.707, -0.707))]
            };
            for (icon, along) in [(egui::CursorIcon::ResizeHorizontal, 0), (egui::CursorIcon::ResizeVertical, 1), (egui::CursorIcon::ResizeNwSe, 2), (egui::CursorIcon::ResizeNeSw, 3)] {
                let (name, _, img, at, _) = shows(icon);
                let d = solid(img);
                let across = d[[1, 0, 3, 2][along]];
                assert!(d[along] > across * 1.35, "{} {name}: {d:?}", s.name);
                assert!(crate::looks::can_be_seen(img, *at), "{} {name}", s.name);
                // It clicks at its middle.
                let (w, h) = (img.width() as f32, img.height() as f32);
                assert!((at[0] as f32 / w - 0.5).abs() < 0.12 && (at[1] as f32 / h - 0.5).abs() < 0.16, "{} {name}: at {at:?} of {w} by {h}", s.name);
            }
        }
    }

    /// A set's three hands are one hand: Blue, of the first ones, "make sure it's all the same hand, just different poses". The pointing
    /// finger's as long as the open hand's own first finger, and the palm and the fist are as wide.
    #[test]
    fn a_sets_hands_are_one_hand() {
        for s in ALL.iter().filter(|s| s.key != "cat") {
            let img = |kind: &str| image::load_from_memory(s.pictures[KINDS.iter().position(|k| *k == kind).unwrap()]).unwrap().to_rgba8();
            let rows = |img: &image::RgbaImage| -> Vec<(u32, u32, u32)> {
                (0..img.height())
                    .filter_map(|y| {
                        let on: Vec<u32> = (0..img.width()).filter(|x| img.get_pixel(*x, y)[3] > 140).collect();
                        Some((y, *on.first()?, *on.last()?))
                    })
                    .collect()
            };
            let (open, point, fist) = (rows(&img("open")), rows(&img("pointing")), rows(&img("dragging")));
            let tall = |r: &[(u32, u32, u32)]| (r.last().unwrap().0 - r[0].0) as f32;
            // (Fire and lightning lick past the fingertips, and a star shines at one.)
            let first = tall(&point) / tall(&open);
            assert!((0.84..=1.0).contains(&first), "{}: the pointing finger's {first:.2} of the open hand", s.name);
            // As wide, a quarter of the way up from the wrist.
            let wide = |r: &[(u32, u32, u32)], of: f32| {
                let y = r.last().unwrap().0 as f32 - of * tall(&open);
                r.iter().filter(|(q, ..)| (*q as f32 - y).abs() < 0.035 * tall(&open) + 0.6).map(|(_, a, b)| (b - a) as f32).fold(0.0, f32::max)
            };
            let (o, p, f) = (wide(&open, 0.25), wide(&point, 0.25), wide(&fist, 0.25));
            for (w, name) in [(p, "pointing"), (f, "closed")] {
                assert!((0.80..=1.24).contains(&(w / o)), "{}: {name} is {:.2} as wide as open", s.name, w / o);
            }
        }
    }

    /// The picture they're chosen from has a place for each: two squares wide, [`ACROSS`] to a row, something in every one.
    #[test]
    fn they_are_all_on_the_picture() {
        let img = image::load_from_memory(ALL_PICTURE).unwrap().to_rgba8();
        let side = img.width() / (2 * ACROSS as u32);
        assert_eq!((img.width(), img.height()), (side * 2 * ACROSS as u32, side * ALL.len().div_ceil(ACROSS) as u32));
        for i in 0..2 * ALL.len() as u32 {
            let (x, y) = (i % (2 * ACROSS as u32) * side, i / (2 * ACROSS as u32) * side);
            let n = image::imageops::crop_imm(&img, x, y, side, side).to_image().pixels().filter(|p| p[3] > 128).count();
            assert!(n > (side * side / 14) as usize, "{}: {n}", ALL[i as usize / 2].name);
        }
    }
}
