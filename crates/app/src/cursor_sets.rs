//! Pyr's own mouse pointers, 24 to choose from (0.16.28; Blue, with a picture of the cursor's Swap, which had nothing in
//! it but "No other skin you have brings a cursor": "add 24 cursor presets to choose from").
//!
//! Each is an arrow, a hand (seen from behind, as my own is), a text bar and a closed hand, painted together. One's worn
//! as a piece borrowed from a skin that's always here: it's called `cursor:<key>`, which no skin that's installed can be,
//! and [`files`] is that skin, read as any other (looks.rs).

/// How big they are, at a screen's 100%.
const SIZE: u32 = 32;
const KINDS: [&str; 4] = ["normal", "pointing", "typing", "dragging"];
const PREFIX: &str = "cursor:";

pub struct Set {
    key: &'static str,
    pub name: &'static str,
    /// Its four pictures, in [`KINDS`]' order, and the pixel of each that clicks.
    pictures: [&'static [u8]; 4],
    at: [[u32; 2]; 4],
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
                include_bytes!(concat!("../assets/cursors/", $key, "/dragging.webp")),
            ],
            at: $at,
        }
    };
}

/// As they're shown to choose from, [`ACROSS`] a row, and as they are on [`ALL_PICTURE`].
pub static ALL: [Set; 24] = [
    painted!("fire", "Fire", [[17, 3], [44, 6], [64, 64], [63, 64]]),
    painted!("midnight", "Midnight", [[5, 4], [48, 5], [63, 64], [64, 64]]),
    painted!("crystal", "Crystal", [[5, 4], [47, 5], [64, 64], [64, 64]]),
    painted!("chrome", "Chrome", [[5, 4], [47, 6], [63, 64], [64, 64]]),
    painted!("gold", "Gold", [[5, 4], [47, 6], [63, 64], [64, 64]]),
    painted!("neon", "Neon", [[9, 7], [48, 9], [63, 64], [63, 63]]),
    painted!("aurora", "Aurora", [[6, 4], [48, 5], [64, 64], [64, 63]]),
    painted!("galaxy", "Galaxy", [[6, 4], [47, 5], [64, 64], [63, 64]]),
    painted!("ice", "Ice", [[5, 4], [46, 6], [64, 64], [63, 64]]),
    painted!("lava", "Lava", [[8, 5], [47, 6], [63, 63], [63, 64]]),
    painted!("storm", "Storm", [[13, 4], [48, 8], [63, 63], [64, 63]]),
    painted!("emerald", "Emerald", [[5, 4], [46, 5], [64, 64], [64, 63]]),
    painted!("ruby", "Ruby", [[5, 4], [46, 6], [63, 63], [63, 64]]),
    painted!("obsidian", "Obsidian", [[8, 5], [47, 5], [64, 64], [64, 64]]),
    painted!("slime", "Slime", [[9, 4], [48, 5], [63, 63], [64, 63]]),
    painted!("sakura", "Sakura", [[5, 4], [46, 6], [64, 63], [64, 64]]),
    painted!("knight", "Knight", [[3, 3], [46, 6], [64, 64], [64, 63]]),
    painted!("dragon", "Dragon", [[4, 3], [51, 5], [63, 63], [64, 63]]),
    painted!("wizard", "Wizard", [[18, 13], [48, 10], [64, 63], [64, 64]]),
    painted!("bones", "Bones", [[5, 4], [46, 6], [64, 64], [64, 64]]),
    painted!("cat", "Cat", [[9, 4], [48, 5], [63, 64], [64, 64]]),
    painted!("steampunk", "Steampunk", [[5, 4], [46, 6], [64, 64], [64, 64]]),
    painted!("candy", "Candy", [[5, 4], [47, 5], [64, 64], [63, 64]]),
    // (gorpnostic's, from his skin of them.)
    Set {
        key: "pixel",
        name: "Pixel",
        pictures: [
            include_bytes!("../../../skins/pixel-cursors/cursors/normal.png"),
            include_bytes!("../../../skins/pixel-cursors/cursors/pointing.png"),
            include_bytes!("../../../skins/pixel-cursors/cursors/typing.png"),
            include_bytes!("../../../skins/pixel-cursors/cursors/dragging.png"),
        ],
        at: [[0, 0], [5, 0], [7, 7], [8, 8]],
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
        let path = |i: usize| format!("cursors/{}.{}", KINDS[i], ext(self.pictures[i]));
        let mut cursors = serde_json::json!({ "size": SIZE });
        for (i, kind) in KINDS.iter().enumerate() {
            cursors[kind] = serde_json::json!({ "file": path(i), "at": self.at[i] });
        }
        let says = serde_json::json!({ "name": self.name, "version": "1", "author": "Pyr", "cursors": cursors });
        let mut files = vec![(pyr_proto::skin::MANIFEST.to_string(), says.to_string().into_bytes())];
        files.extend((0..KINDS.len()).map(|i| (path(i), self.pictures[i].to_vec())));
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

    /// Every one of them can be put on: a skin that checks out, all four of its pointers there, each clicking on what's
    /// drawn, the arrow at its tip.
    #[test]
    fn every_one_of_them_can_be_worn() {
        assert_eq!(ALL.len(), 24);
        for s in &ALL {
            let files = files(&s.id()).unwrap();
            let r = pyr_engine::skins::check(&files);
            assert!(r.ok(), "{}: {:?}", s.name, r.problems);
            assert_eq!(r.manifest.cursors.each().count(), 4, "{}", s.name);
            for (kind, c) in r.manifest.cursors.each() {
                let bytes = &files.iter().find(|(p, _)| *p == c.file).unwrap().1;
                let img = image::load_from_memory(bytes).unwrap().to_rgba8();
                assert_eq!(img.width(), img.height(), "{} {kind}", s.name);
                assert!(crate::looks::can_be_seen(&img, c.at), "{} {kind}", s.name);
                // Within a point of something solid, and for an arrow or a finger, nothing much further up.
                let near = (img.width() / SIZE).max(1) as i64;
                let solid = |x: i64, y: i64| x >= 0 && y >= 0 && x < img.width() as i64 && y < img.height() as i64 && img.get_pixel(x as u32, y as u32)[3] > 140;
                let (x, y) = (c.at[0] as i64, c.at[1] as i64);
                assert!((-near..=near).any(|dx| (-near..=near).any(|dy| solid(x + dx, y + dy))), "{} {kind} clicks where there's nothing", s.name);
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
