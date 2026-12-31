//! Pyr Casino's slots on their stage (0.18; Blue, Dec 26: "remake all Pyr Casino's slots so they are massively improved").
//!
//! The rules are `pyr_poker::casino::show`'s: a round is a list of beats, and what's here only shows them. A game is given a round's beats, a place to be drawn in and the
//! time, and says when it has something to ask or is done. It knows nothing of the app round it ([`House`] is all it has of that), so a game can be drawn by itself, at
//! any moment of any round (examples/lab.rs).

use pyr_poker::casino::show::Beats;

pub mod actor;
pub mod art;
pub mod asgard;
pub mod bluff;
pub mod brush;
pub mod candy;
pub mod crossing;
pub mod double;
pub mod fish;
pub mod frost;
pub mod ember;
pub mod files;
pub mod fx;
pub mod garden;
pub mod grind;
pub mod high;
pub mod kit;
pub mod light;
pub mod lives;
pub mod mole;
pub mod moon;
pub mod num;
mod put;
pub mod reels;
pub mod ronin;
pub mod slab;
pub mod sticky;
pub mod zeus;

/// A film that can be seen through, one picture after another, round and round.
pub trait Film {
    /// How big its pictures are.
    fn size(&self) -> [usize; 2];
    /// How many there are, and how many a second.
    fn pictures(&self) -> u64;
    fn rate(&self) -> f64;
    /// Picture `n` (counting on from round to round) is wanted: it's there to be taken in a moment.
    fn want(&mut self, n: u64);
    /// If one's been made since this was last asked, `show` has it: four bytes a dot, its colours dimmed by how much of it is there. Which it is.
    fn take(&mut self, show: &mut dyn FnMut(&[u8])) -> Option<u64>;
}

/// A sound: which, how loud (1 as it's made), how far to the left (−1) or right (1), and how much higher, in hundredths of a halftone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sound {
    pub name: &'static str,
    pub loud: f32,
    pub pan: f32,
    pub cents: i32,
}

/// All a game on the stage has from the casino it's in.
pub trait House {
    /// One of the game's films, by name.
    fn film(&mut self, name: &'static str) -> Option<Box<dyn Film>>;
    fn sound(&mut self, s: Sound);
    /// What music there's to be: which, or none.
    fn music(&mut self, name: Option<&'static str>);
    /// Words in the house's own letters: how big, and how heavy.
    fn font(&self, size: f32, bold: bool) -> egui::FontId;
}

/// Whether a round's going on, at any of the games.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Is {
    /// Nothing's going on.
    Still,
    /// It's been asked for, or it's being shown.
    Going,
    /// Something's to be said before it goes on.
    Asks,
}

/// A machine on its stage, as the page it's on has it.
pub trait Game {
    fn is(&self) -> Is;
    /// A spin's been asked for (what's on the reels goes at once); or a way in that has no spin before it.
    fn spins(&mut self, house: &mut dyn House);
    /// (`cost`: what's paid for it, in hundredths of the bet.)
    fn buys(&mut self, cost: u64, house: &mut dyn House);
    /// The house said no: things are as they were.
    fn refused(&mut self);
    /// What came of it, or of what I said.
    fn comes(&mut self, beats: Beats);
    /// One of the ways to go on is picked, as by a press of its card.
    fn picks(&mut self, way: usize, house: &mut dyn House);
    /// Which way I've just said it goes on, once.
    fn said(&mut self) -> Option<u8>;
    /// All of it goes faster till this beat's over; a celebration is over.
    fn hurries(&mut self);
    /// Chips a spin; what the machine has kept for me at that, and played like that (which of the ways to spin); and whether every spin's a quick one.
    fn sets(&mut self, bet: u64, kept: u64, play: u8, quick: bool);
    /// What this round's paid of what's been shown, in hundredths of the bet.
    fn paid(&self) -> u64;
    /// The bonus is on.
    fn seated(&self) -> bool;
    /// Draws it, and hears what's clicked in it. Whether there's something to see yet (its pictures take a moment, the first time).
    fn show(&mut self, ui: &mut egui::Ui, area: egui::Rect, now: f64, house: &mut dyn House) -> bool;
    /// The graphics card was opened again with nothing on it: what there was of the machine's pictures there is made again as it's next shown.
    fn forgets(&mut self);
    /// The name of its music as things are.
    fn music(&self) -> &'static str;
    /// The colour that goes with it.
    fn accent(&self) -> egui::Color32;
    /// One of its symbols by itself, so many dots a side: whose texture, and where in that.
    fn symbol(&mut self, ctx: &egui::Context, cell: usize, dots: u32) -> Option<(egui::TextureId, egui::Rect)>;
    /// The picture that goes with one of its ways to play, the same.
    fn badge(&mut self, ctx: &egui::Context, way: u8, dots: u32) -> Option<(egui::TextureId, egui::Rect)>;
    /// What there is to say with nothing going on.
    fn quip(&self, now: f64) -> &'static str;
    /// The spins go by themselves, or they don't: what's asked in the middle of them may then be answered by itself, after a while (a flight lands).
    fn alone(&mut self, _on: bool) {}
    /// What the big button says while it's asked how it goes on, and which of the ways that is. None: it's only to be picked on the machine.
    fn button(&self) -> Option<(&'static str, usize)> {
        None
    }
    /// Where it has jackpots that grow: how many spins there have been at this bet since each was last taken, or had been when I set out for them, while I'm on my way.
    fn pots(&mut self, _since: [u64; 3]) {}
    /// Whoever's been taken out of the casino's cast, by their keys there (`pyr_poker::roster`): nothing's said of them here, and somebody else comes where they were a guest.
    fn away(&mut self, _who: &[&'static str]) {}
    /// Which of the ways to spin I've just picked on the machine itself, once.
    fn calls(&mut self) -> Option<u8> {
        None
    }
    /// Its lever's just been pulled, once: that's as good as the button.
    fn pulled(&mut self) -> bool {
        false
    }
}

/// The round button the app has beside a page's foot: its middle, and how far round. (It's the bar's, that's under the page, but it stands up into that a little way.)
pub fn button(page: egui::Rect) -> (egui::Pos2, f32) {
    // (The bar's .115 of the two together, within reason; and its things are as big as it is high, or as it is long.)
    let high = (page.height() * 0.115 / 0.885).clamp(66.0, 108.0).min(page.width() * 0.115).max(52.0);
    let k = (high / 92.0).min(page.width() / 636.0);
    (egui::pos2(page.right() - 74.0 * k, page.bottom() + high / 2.0 - 15.0 * k), 58.0 * k)
}

/// How far to the right there's room at the foot of a page: what's to be read there ends before that button.
pub fn beside_the_button(page: egui::Rect) -> f32 {
    let (c, r) = button(page);
    let under = (c.y - page.bottom()).clamp(0.0, r);
    c.x - (r * r - under * under).sqrt()
}

/// Machine `n` (as the rules number them), on its stage.
pub fn open(n: u8) -> Option<Box<dyn Game>> {
    match n {
        ZEUS => Some(Box::new(zeus::Zeus::new())),
        CANDY => Some(Box::new(kit::Show::<candy::Candy>::new())),
        MOLE => Some(Box::new(kit::Show::<mole::Mole>::new())),
        FISH => Some(Box::new(kit::Show::<fish::Fish>::new())),
        RONIN => Some(Box::new(kit::Show::<ronin::Ronin>::new())),
        LIVES => Some(Box::new(kit::Show::<lives::Lives>::new())),
        FROST => Some(Box::new(kit::Show::<frost::Frost>::new())),
        LIGHT => Some(Box::new(kit::Show::<light::LastLight>::new())),
        DOUBLE => Some(Box::new(kit::Show::<double::Double>::new())),
        MOON => Some(Box::new(kit::Show::<moon::Moon>::new())),
        HIGH => Some(Box::new(kit::Show::<high::High>::new())),
        GRIND => Some(Box::new(kit::Show::<grind::Grind>::new())),
        STICKY => Some(Box::new(kit::Show::<sticky::Sticky>::new())),
        ASGARD => Some(Box::new(kit::Show::<asgard::Asgard>::new())),
        GARDEN => Some(Box::new(kit::Show::<garden::Garden>::new())),
        EMBER => Some(Box::new(kit::Show::<ember::Ember>::new())),
        BLUFF => Some(Box::new(kit::Show::<bluff::Bluff>::new())),
        _ => None,
    }
}

/// Its film of that name, as a file.
pub fn film(n: u8, name: &str) -> Option<&'static [u8]> {
    match n {
        ZEUS => zeus::film(name),
        CANDY => candy::film(name),
        MOLE => mole::film(name),
        FISH => fish::film(name),
        RONIN => ronin::film(name),
        LIVES => lives::film(name),
        FROST => frost::film(name),
        LIGHT => light::film(name),
        DOUBLE => double::film(name),
        MOON => moon::film(name),
        HIGH => high::film(name),
        GRIND => grind::film(name),
        STICKY => sticky::film(name),
        ASGARD => asgard::film(name),
        GARDEN => garden::film(name),
        EMBER => ember::film(name),
        BLUFF => bluff::film(name),
        _ => None,
    }
}

/// Its sound of that name, as a file: the one that's nearest in pitch, and how much higher it still has to be (hundredths of a halftone).
pub fn heard(n: u8, name: &str, cents: i32) -> Option<(&'static [u8], i32)> {
    let all = match n {
        ZEUS => zeus::SOUNDS,
        CANDY => candy::SOUNDS,
        MOLE => mole::SOUNDS,
        FISH => fish::SOUNDS,
        RONIN => ronin::SOUNDS,
        LIVES => lives::SOUNDS,
        FROST => frost::SOUNDS,
        LIGHT => light::SOUNDS,
        DOUBLE => double::SOUNDS,
        MOON => moon::SOUNDS,
        HIGH => high::SOUNDS,
        GRIND => grind::SOUNDS,
        STICKY => sticky::SOUNDS,
        ASGARD => asgard::SOUNDS,
        GARDEN => garden::SOUNDS,
        EMBER => ember::SOUNDS,
        BLUFF => bluff::SOUNDS,
        _ => return None,
    };
    all.iter().chain(SHARED).filter(|s| s.0 == name).min_by_key(|s| (s.1 - cents).abs()).map(|s| (files::kept(s.2), cents - s.1))
}

/// What's heard in every one of them: a firework that bursts. (Made by sound/shared.py.)
const SHARED: &[(&str, i32, &str)] = &[
    ("burst", 0, "sound/burst.0.opus"),
    ("burst", 300, "sound/burst.300.opus"),
    ("burst", -300, "sound/burst.-300.opus"),
];

const ZEUS: u8 = pyr_poker::casino::show::FIRST;
const CANDY: u8 = ZEUS + 1;
const MOLE: u8 = ZEUS + 2;
const FISH: u8 = ZEUS + 3;
const RONIN: u8 = ZEUS + 4;
const LIVES: u8 = ZEUS + 5;
const FROST: u8 = ZEUS + 6;
const LIGHT: u8 = ZEUS + 7;
const DOUBLE: u8 = ZEUS + 8;
const MOON: u8 = ZEUS + 9;
const HIGH: u8 = ZEUS + 10;
const GRIND: u8 = ZEUS + 11;
const STICKY: u8 = ZEUS + 12;
const ASGARD: u8 = ZEUS + 13;
const GARDEN: u8 = ZEUS + 14;
const EMBER: u8 = ZEUS + 15;
const BLUFF: u8 = ZEUS + 16;

#[cfg(test)]
mod tests {
    use super::*;

    /// Every machine there is has a stage, and whatever it plays is there.
    #[test]
    fn every_machine_has_its_stage() {
        for (i, m) in pyr_poker::casino::show::MACHINES.iter().enumerate() {
            let n = pyr_poker::casino::show::FIRST + i as u8;
            let g = open(n).unwrap_or_else(|| panic!("{} has no stage", m.name));
            assert_eq!(g.is(), Is::Still);
            assert!(heard(n, &format!("music-{}", g.music()), 0).is_some(), "{}", m.name);
        }
        assert!(open(200).is_none() && film(200, "him").is_none() && heard(200, "win", 0).is_none());
    }

    /// Every film there is, and what its packer wrote down of it. (There are two of the dragon: he stands there, and he sits on the reels.)
    fn films() -> [(u8, &'static str, &'static str); 18] {
        let all = [
            (ZEUS, "him", include_str!("../assets/zeus/him.json")),
            (CANDY, "him", include_str!("../assets/candy/him.json")),
            (MOLE, "him", include_str!("../assets/mole/him.json")),
            (FISH, "him", include_str!("../assets/fish/him.json")),
            (RONIN, "him", include_str!("../assets/ronin/him.json")),
            (LIVES, "him", include_str!("../assets/lives/him.json")),
            (FROST, "him", include_str!("../assets/frost/him.json")),
            (LIGHT, "him", include_str!("../assets/light/him.json")),
            (DOUBLE, "him", include_str!("../assets/double/him.json")),
            (MOON, "him", include_str!("../assets/moon/him.json")),
            (HIGH, "him", include_str!("../assets/high/him.json")),
            (GRIND, "him", include_str!("../assets/grind/him.json")),
            (STICKY, "him", include_str!("../assets/sticky/him.json")),
            (ASGARD, "him", include_str!("../assets/asgard/him.json")),
            (GARDEN, "him", include_str!("../assets/garden/him.json")),
            (EMBER, "him", include_str!("../assets/ember/him.json")),
            (BLUFF, "him", include_str!("../assets/bluff/him.json")),
            (EMBER, "baby", include_str!("../assets/ember/baby.json")),
        ];
        assert_eq!(all.len(), pyr_poker::casino::show::MACHINES.len() + 1);
        all
    }

    /// Wherever a piece of a film begins, and wherever whoever's in it can set out for home from, there's a picture that's whole by itself: or else the player has all of what's before it to run through, and
    /// they stand still for that long. (Blue, Dec 26: "sometimes it looked like Zeus was skipping in the animation". A third of those were one picture late, and Zeus stood still for a fifth of a second as he
    /// calmed down.)
    #[test]
    fn a_film_can_be_taken_up_wherever_its_pieces_begin() {
        for (n, which, pieces) in films() {
            let f = film(n, which).unwrap();
            // (The file's own list of them, which counts from one.)
            let list = f.windows(4).position(|w| w == b"stss").unwrap() + 8;
            let word = |i: usize| u32::from_be_bytes(f[list + 4 * i..][..4].try_into().unwrap()) as u64;
            let whole: Vec<u64> = (1..=word(0) as usize).map(|i| word(i) - 1).collect();
            let v: serde_json::Value = serde_json::from_str(pieces).unwrap();
            let num = |v: &serde_json::Value| v.as_u64().unwrap();
            for (name, p) in v["pieces"].as_object().unwrap() {
                assert!(whole.contains(&num(&p[0])), "{n}: {name} begins at {}, and that isn't whole", p[0]);
            }
            for (name, h) in v["homes"].as_object().unwrap() {
                for way in h.as_array().unwrap() {
                    assert!(whole.contains(&num(&way[1])), "{n}: {name}: the way home from {} isn't whole", way[0]);
                }
            }
        }
    }

    /// Nobody's hand flies: on the way home from how they stand, from one picture to the next, the quickest of them goes no further than [`actor::HOMEWARD`] dots of their film, as its packer measured it; and
    /// nothing they do is quicker than an arm can be seen to go. (Zeus went 94 on his way back from his fury, once.)
    #[test]
    fn they_go_no_faster_than_can_be_seen() {
        let all = [
            ("zeus", include_str!("../assets/zeus/him.json")),
            ("candy", include_str!("../assets/candy/him.json")),
            ("mole", include_str!("../assets/mole/him.json")),
            ("fish", include_str!("../assets/fish/him.json")),
            ("ronin", include_str!("../assets/ronin/him.json")),
            ("lives", include_str!("../assets/lives/him.json")),
            ("frost", include_str!("../assets/frost/him.json")),
            ("light", include_str!("../assets/light/him.json")),
            ("double", include_str!("../assets/double/him.json")),
            ("moon", include_str!("../assets/moon/him.json")),
            ("high", include_str!("../assets/high/him.json")),
            ("grind", include_str!("../assets/grind/him.json")),
            ("sticky", include_str!("../assets/sticky/him.json")),
            ("asgard", include_str!("../assets/asgard/him.json")),
            ("garden", include_str!("../assets/garden/him.json")),
            ("ember", include_str!("../assets/ember/him.json")),
            ("the dragon on the reels", include_str!("../assets/ember/baby.json")),
            ("the phoenix", include_str!("../assets/bluff/him.json")),
        ];
        // (There are two of the dragon: he stands there, and he sits on the reels.)
        assert_eq!(all.len(), pyr_poker::casino::show::MACHINES.len() + 1);
        for (n, pieces) in all {
            let v: serde_json::Value = serde_json::from_str(pieces).unwrap();
            let moves = v["moves"].as_object().unwrap_or_else(|| panic!("{n}: it doesn't say how far it goes (pack_cast.py writes that)"));
            for (name, far) in moves {
                let far = far.as_f64().unwrap();
                let most = if name.ends_with(" home") { actor::HOMEWARD } else { 85.0 };
                assert!(far <= most, "{n}: {name} goes {far} dots from one picture to the next");
            }
            // (Dec 29: "it's too frantic looking". What they did was over in the time it takes to say so.) Sixty pictures a second: a third of a second at least till it comes to what it's about, and one and a
            // half for all of it (the shark's bite is the quickest); and none of them's off home from how they stand there in under an eighth.
            for (name, at) in v["keys"].as_object().into_iter().flatten() {
                let (at, long) = (at.as_u64().unwrap(), v["pieces"][name][1].as_u64().unwrap());
                assert!((20..long).contains(&at) && (long >= 88 || name.contains("to")), "{n}: {name} comes to it after {at} pictures, and is over after {long}");
            }
            for way in v["homes"].as_object().unwrap().values().flat_map(|h| h.as_array().unwrap()) {
                assert!(way[2].as_u64().unwrap() >= 8, "{n}: home from {} in {} pictures", way[0], way[2]);
            }
            for name in v["homes"].as_object().unwrap().keys() {
                assert!(moves.contains_key(&format!("{name} home")), "{n}: {name}");
            }
        }
    }

    /// A film's pictures as they lie in its file (where, and how long), and what a decoder's told before the first of them.
    fn pictures(f: &[u8]) -> (Vec<(usize, usize)>, Vec<u8>) {
        // (What a box of the file says begins after its name.)
        let says = |name: &[u8; 4]| f.windows(4).position(|w| w == name).unwrap() + 4;
        let word = |i: usize| u32::from_be_bytes(f[i..i + 4].try_into().unwrap()) as usize;
        let (sizes, runs, chunks) = (says(b"stsz") + 8, says(b"stsc") + 4, says(b"stco") + 4);
        let mut all = Vec::new();
        for chunk in 0..word(chunks) {
            let mut at = word(chunks + 4 + 4 * chunk);
            let run = (0..word(runs)).map(|i| runs + 4 + 12 * i).take_while(|i| word(*i) <= chunk + 1).last().unwrap();
            for _ in 0..word(run + 4) {
                let long = word(sizes + 4 + 4 * all.len());
                all.push((at, long));
                at += long;
            }
        }
        assert_eq!(all.len(), word(sizes));
        // (Two lists of them, each with its own count: how big the pictures are, and how they're written.)
        let (mut at, mut first) = (says(b"avcC") + 5, Vec::new());
        for _ in 0..2 {
            let many = f[at] & 31;
            at += 1;
            for _ in 0..many {
                let long = u16::from_be_bytes([f[at], f[at + 1]]) as usize;
                first.extend_from_slice(&[0, 0, 0, 1]);
                first.extend_from_slice(&f[at + 2..at + 2 + long]);
                at += 2 + long;
            }
        }
        (all, first)
    }

    /// Whoever's in a film stays on the line they stand on as they begin anything they do: from one picture to the next their soles go up or down by next to nothing. (Dec 31: fourteen of the hosts' moves had
    /// been cut without the edge the others have, and the packer drew them out to the others' size, 0.7% wider and 1.5% higher. Seven of the hosts dropped by 4 to 16 dots as they began to cheer: all of them
    /// from their second picture to their third. By the tenth somebody may well be on their way up.)
    #[test]
    fn nobody_leaves_their_line_as_a_move_begins() {
        use openh264::formats::YUVSource;
        let off = std::sync::Mutex::new(Vec::new());
        let next = std::sync::atomic::AtomicUsize::new(0);
        let films = films();
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    while let Some((n, which, pieces)) = films.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        let f = film(*n, which).unwrap();
                        let (all, first) = pictures(f);
                        let v: serde_json::Value = serde_json::from_str(pieces).unwrap();
                        for (name, p) in v["pieces"].as_object().unwrap() {
                            let mut dec = openh264::decoder::Decoder::new().unwrap();
                            let mut lines = Vec::new();
                            for (i, (at, long)) in all[p[0].as_u64().unwrap() as usize..][..10].iter().enumerate() {
                                let (mut at, end) = (*at, at + long);
                                let mut now = if i == 0 { first.clone() } else { Vec::new() };
                                while at < end {
                                    let long = u32::from_be_bytes(f[at..at + 4].try_into().unwrap()) as usize;
                                    now.extend_from_slice(&[0, 0, 0, 1]);
                                    now.extend_from_slice(&f[at + 4..at + 4 + long]);
                                    at += 4 + long;
                                }
                                let Some(yuv) = dec.decode(&now).unwrap() else { continue };
                                // (The picture's lower half says where there's anybody at all. The soles are the lowest there is that's as wide as a sole: a spark on the floor isn't.)
                                let ((w, h), wide) = (yuv.dimensions(), yuv.strides().0);
                                let sole = |j: &usize| yuv.y()[j * wide..][..w].split(|a| *a <= 128).any(|run| run.len() >= 24);
                                lines.push((h / 2..h).rev().find(sole).map_or(0, |j| j - h / 2));
                            }
                            assert!(lines.len() >= 9, "machine {n}, {which}: {name}: {} pictures", lines.len());
                            if lines.windows(2).any(|w| w[0].abs_diff(w[1]) > 3) {
                                off.lock().unwrap().push(format!("machine {n}, {which}: {name}: {lines:?}"));
                            }
                        }
                    }
                });
            }
        });
        let off = off.into_inner().unwrap();
        assert!(off.is_empty(), "{}", off.join("\n"));
    }

    /// A symbol by itself (on a card, or on a button) is the sheet the reels have, whatever size it's asked for in. (There's one of each picture: the cards of what can be bought asked for another size of it,
    /// the reels asked for their own again, and the whole stage was gone for as long as the cards were there.)
    #[test]
    fn a_symbol_by_itself_leaves_the_reels_theirs() {
        let ctx = egui::Context::default();
        let mut all: Vec<_> = (0..pyr_poker::casino::show::MACHINES.len() as u8).map(|i| (i, open(pyr_poker::casino::show::FIRST + i).unwrap())).collect();
        // (For all seventeen of them, one after another behind what the other tests have read: a busy PC takes its time.)
        let by = std::time::Instant::now() + std::time::Duration::from_secs(240);
        let mut first = vec![None; all.len()];
        while first.iter().any(Option::is_none) {
            assert!(std::time::Instant::now() < by, "{first:?}");
            for (i, g) in &mut all {
                first[*i as usize] = first[*i as usize].or(g.symbol(&ctx, 0, 64));
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        for (i, g) in &mut all {
            let was = first[*i as usize].unwrap().0;
            for dots in [16, 200, 512, 64] {
                assert_eq!(g.symbol(&ctx, 0, dots).map(|t| t.0), Some(was), "machine {i}, {dots} dots");
                assert_eq!(g.badge(&ctx, 1, dots).map(|t| t.0), Some(was), "machine {i}, {dots} dots");
            }
        }
    }

    /// The letters Pyr writes with (`app/src/theme.rs`): they're wider than egui's own.
    fn letters(ctx: &egui::Context) {
        let mut fonts = egui::FontDefinitions::default();
        for (name, family, file) in [
            ("inter", egui::FontFamily::Proportional, &include_bytes!("../../app/assets/fonts/Inter-Regular.otf")[..]),
            ("inter-semibold", egui::FontFamily::Name("bold".into()), &include_bytes!("../../app/assets/fonts/Inter-SemiBold.otf")[..]),
        ] {
            fonts.font_data.insert(name.into(), std::sync::Arc::new(egui::FontData::from_static(file)));
            let others = fonts.families[&egui::FontFamily::Proportional].clone();
            fonts.families.entry(family).or_insert(others).insert(0, name.into());
        }
        ctx.set_fonts(fonts);
    }

    /// Nobody's there to see it; and what's heard is written down. (The other: whether it's written with Pyr's letters: [`letters`].)
    #[derive(Default)]
    struct Ears(Vec<&'static str>, bool);
    impl House for Ears {
        fn film(&mut self, _name: &'static str) -> Option<Box<dyn Film>> {
            None
        }
        fn sound(&mut self, s: Sound) {
            self.0.push(s.name);
        }
        fn music(&mut self, _name: Option<&'static str>) {}
        fn font(&self, size: f32, bold: bool) -> egui::FontId {
            egui::FontId::new(size, if bold && self.1 { egui::FontFamily::Name("bold".into()) } else { egui::FontFamily::Proportional })
        }
    }

    /// (Dec 28) A win's celebrated as what it is, whether a bonus paid it or only the reels did: and a small one isn't. What's shown at the end is what was paid. (Fortune of Asgard celebrated its bonuses
    /// and its jackpots, and nothing at all that was won in an ordinary spin, were it 13,000 times the bet.)
    #[test]
    fn a_big_win_is_celebrated() {
        use pyr_poker::casino::show::{Bet, Open, Stand, round, to_hex};
        fn plays<S: kit::Scene>(n: u8) {
            let name = pyr_poker::casino::show::machine(n).unwrap().name;
            let bet = Bet { machine: n, bet: 100, play: 0, kept: 0 };
            // The best of so many spins that are over with it (or the first that's worth a hundred bets), and the first that pays a little.
            let (mut best, mut small): (Option<(u64, Stand)>, Option<(u64, Stand)>) = (None, None);
            let seed = |i: u64| {
                let mut s = [n; 32];
                s[..8].copy_from_slice(&i.to_le_bytes());
                s
            };
            for i in 0..100_000 {
                let s = round(&bet, &pyr_poker::casino::show::part_seed(&seed(i), 7), &[]).unwrap();
                if s.asks > 0 {
                    continue;
                }
                if (1..1_400).contains(&s.paid) && small.is_none() {
                    small = Some((i, s));
                } else if best.as_ref().is_none_or(|b| b.1.paid < s.paid) {
                    best = Some((i, s));
                }
                if s.paid >= 10_000 && small.is_some() {
                    break;
                }
            }
            for (i, s) in [small.unwrap(), best.unwrap()] {
                let all = pyr_poker::casino::show::part_seed(&seed(i), 7);
                let open = Open { bet, nonce: 0, commit: [0; 32], client_seed: [0; 32], seeds: vec![to_hex(&pyr_poker::casino::show::part_seed(&all, 0))], said: Vec::new(), since: None };
                let (beats, told) = open.told().unwrap();
                assert_eq!(told, s, "{name}");
                let (mut g, mut ears) = (kit::Show::<S>::new(), Ears::default());
                let lay = g.scene.lays(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1288.0, 813.0)));
                g.spins(&mut ears);
                beats.into_iter().for_each(|b| g.comes(b));
                let mut now = 0.0;
                while g.is() != Is::Still {
                    now += 1.0 / 30.0;
                    g.steps(now, &lay, &mut ears);
                    assert!(now < 240.0, "{name}: {} hundredths, and it's never over", s.paid);
                }
                assert_eq!(g.paid(), s.paid, "{name}");
                // (Three phoenixes are the Phoenix Jackpot: that's as big as it gets, whatever's in it.)
                let level = if n == BLUFF && s.tale == 1 { 5 } else { kit::party_level(s.paid) };
                let heard = (1..6).filter(|l| ears.0.contains(&["", "big1", "big2", "big3", "big4", "big5"][*l])).collect::<Vec<_>>();
                assert_eq!(heard, if level > 0 { vec![level] } else { Vec::new() }, "{name}: {} hundredths of the bet", s.paid);
                println!("{name}: {} hundredths, {now:.1} s, celebrated as {heard:?}", s.paid);
            }
        }
        plays::<candy::Candy>(CANDY);
        plays::<mole::Mole>(MOLE);
        plays::<fish::Fish>(FISH);
        plays::<ronin::Ronin>(RONIN);
        plays::<lives::Lives>(LIVES);
        plays::<frost::Frost>(FROST);
        plays::<light::LastLight>(LIGHT);
        plays::<double::Double>(DOUBLE);
        plays::<moon::Moon>(MOON);
        plays::<high::High>(HIGH);
        plays::<grind::Grind>(GRIND);
        plays::<sticky::Sticky>(STICKY);
        plays::<asgard::Asgard>(ASGARD);
        plays::<garden::Garden>(GARDEN);
        plays::<ember::Ember>(EMBER);
        plays::<bluff::Bluff>(BLUFF);
    }

    /// (Dec 29) The graphics card's driver was started again, and there's nothing on the card any more: whatever a machine draws from then on it has put there since. (It drew what was gone: a page of
    /// bright patches with a bar under it, till another machine was opened.)
    #[test]
    fn a_card_thats_opened_again_has_its_pictures_anew() {
        for i in 0..pyr_poker::casino::show::MACHINES.len() as u8 {
            let (n, ctx) = (ZEUS + i, egui::Context::default());
            let (mut g, mut ears, mut now) = (open(n).unwrap(), Ears::default(), 0.0);
            let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(640.0, 420.0));
            // What it puts there till it's to be seen, and what it's drawn with then.
            let mut comes = |g: &mut Box<dyn Game>| {
                let (mut put, by) = (std::collections::HashSet::new(), std::time::Instant::now() + std::time::Duration::from_secs(60));
                loop {
                    assert!(std::time::Instant::now() < by, "machine {n}: its pictures don't come");
                    now += 1.0 / 60.0;
                    let mut there = false;
                    let out = ctx.run(egui::RawInput { screen_rect: Some(area), time: Some(now), max_texture_side: Some(8192), ..Default::default() }, |ctx| {
                        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| there = g.show(ui, area, now, &mut ears));
                    });
                    put.extend(out.textures_delta.set.iter().map(|t| t.0));
                    if there {
                        let with = ctx.tessellate(out.shapes, 1.0).into_iter().filter_map(|p| if let egui::epaint::Primitive::Mesh(m) = p.primitive { Some(m.texture_id) } else { None });
                        return (put, with.filter(|t| *t != egui::TextureId::default()).collect::<std::collections::HashSet<_>>());
                    }
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            };
            let (put, with) = comes(&mut g);
            assert!(with.len() > 2 && with.is_subset(&put), "machine {n}: {with:?}");
            g.forgets();
            let (anew, with) = comes(&mut g);
            assert!(with.len() > 2 && with.is_subset(&anew), "machine {n}: it's drawn with {:?}, and that's gone", with.difference(&anew).collect::<Vec<_>>());
        }
    }

    /// The page nobody sees it on, about as big as Pyr's own window has it.
    const PAGE: egui::Rect = egui::Rect { min: egui::Pos2::ZERO, max: egui::pos2(1288.0, 813.0) };

    /// A machine that's told of a round with nobody there to see it.
    trait Goes: Game {
        /// A moment of it, on a page that big.
        fn goes_in(&mut self, page: egui::Rect, now: f64, ears: &mut Ears);
        fn goes(&mut self, now: f64, ears: &mut Ears) {
            self.goes_in(PAGE, now, ears);
        }
        /// So many hundredths of its round's bet, in chips.
        fn sum(&self, x100: u64) -> u64;
        /// It's won so much already; and what it shows of that, as soon as that's stopped counting.
        fn had(&mut self, x100: u64);
        fn shown(&self) -> u64;
        /// Whoever stands beside it.
        fn who(&self) -> &actor::Actor;
    }

    impl<S: kit::Scene> Goes for kit::Show<S> {
        fn goes_in(&mut self, page: egui::Rect, now: f64, ears: &mut Ears) {
            let lay = self.scene.lays(page);
            self.steps(now, &lay, ears);
        }
        fn sum(&self, x100: u64) -> u64 {
            self.kit.chips(x100)
        }
        fn had(&mut self, x100: u64) {
            self.kit.paid += x100;
        }
        fn shown(&self) -> u64 {
            self.kit.counted()
        }
        fn who(&self) -> &actor::Actor {
            &self.kit.actor
        }
    }

    impl Goes for zeus::Zeus {
        fn goes_in(&mut self, page: egui::Rect, now: f64, ears: &mut Ears) {
            zeus::Zeus::goes(self, page, now, ears);
        }
        fn sum(&self, x100: u64) -> u64 {
            self.chips(x100)
        }
        fn had(&mut self, x100: u64) {
            self.paid += x100;
        }
        fn shown(&self) -> u64 {
            self.counted()
        }
        fn who(&self) -> &actor::Actor {
            &self.actor
        }
    }

    fn unseen(n: u8) -> Box<dyn Goes> {
        fn on<S: kit::Scene + 'static>() -> Box<dyn Goes> {
            Box::new(kit::Show::<S>::new())
        }
        match n {
            ZEUS => Box::new(zeus::Zeus::new()),
            CANDY => on::<candy::Candy>(),
            MOLE => on::<mole::Mole>(),
            FISH => on::<fish::Fish>(),
            RONIN => on::<ronin::Ronin>(),
            LIVES => on::<lives::Lives>(),
            FROST => on::<frost::Frost>(),
            LIGHT => on::<light::LastLight>(),
            DOUBLE => on::<double::Double>(),
            MOON => on::<moon::Moon>(),
            HIGH => on::<high::High>(),
            GRIND => on::<grind::Grind>(),
            STICKY => on::<sticky::Sticky>(),
            ASGARD => on::<asgard::Asgard>(),
            GARDEN => on::<garden::Garden>(),
            EMBER => on::<ember::Ember>(),
            BLUFF => on::<bluff::Bluff>(),
            _ => panic!("there's no machine {n}"),
        }
    }

    /// (Dec 29) How a round goes on may be known before the stage has asked, or while it's asking: it was said on another page of mine, or it was heard as my connection went. Then it goes on by itself,
    /// on every machine, however it was come by. It ends with what it paid; and that stays what it is, whatever's set for the next one.
    #[test]
    fn a_round_goes_on_wherever_it_was_said() {
        use pyr_poker::casino::show::{Bet, FIRST, MACHINES, Open, part_seed, round, to_hex};
        for (m, n) in MACHINES.iter().zip(FIRST..) {
            let (mut told, mut longest) = (0, 0.0f64);
            for (play, way) in m.plays.iter().enumerate() {
                let bet = Bet { machine: n, bet: 100, play: play as u8, kept: 0 };
                let seed = |i: u64| {
                    let mut s = [n ^ 0x5a; 32];
                    s[..8].copy_from_slice(&i.to_le_bytes());
                    s
                };
                // (A few that wait for a word: every one that's bought does, and one in a hundred spins or so.)
                let rounds = (0..if way.spins { 6_000 } else { 4 }).filter(|i| round(&bet, &seed(*i), &[]).unwrap().asks > 0).take(3);
                for i in rounds {
                    let mut said: Vec<u8> = Vec::new();
                    let end = loop {
                        let s = round(&bet, &seed(i), &said).unwrap();
                        if s.asks == 0 {
                            break s;
                        }
                        said.push((i as usize + said.len()) as u8 % s.asks);
                    };
                    let seeds = (0..=said.len() as u32).map(|k| to_hex(&part_seed(&seed(i), k))).collect();
                    let open = Open { bet, nonce: 0, commit: [0; 32], client_seed: [0; 32], seeds, said: said.clone(), since: None };
                    let (parts, stand) = open.told().unwrap();
                    assert_eq!(stand, end, "{}", m.name);
                    // As I say it, a part at a time; all of it at once; and with the rest of it there while it's asking.
                    for how in 0..3 {
                        let (mut g, mut ears, mut left) = (unseen(n), Ears::default(), parts.clone().into_iter());
                        g.sets(100, 0, if way.spins { play as u8 } else { 0 }, false);
                        if way.spins { g.spins(&mut ears) } else { g.buys(way.price, &mut ears) }
                        let mut words = said.iter();
                        left.by_ref().take(if how == 1 { parts.len() } else { 1 }).for_each(|p| g.comes(p));
                        let (mut now, mut asked) = (0.0, 0);
                        while g.is() != Is::Still {
                            if g.is() == Is::Asks {
                                asked += 1;
                                if how == 0 {
                                    let way = *words.next().unwrap();
                                    g.picks(way as usize, &mut ears);
                                    assert_eq!((g.said(), g.said(), g.is()), (Some(way), None, Is::Going), "{}", m.name);
                                    g.comes(left.next().unwrap());
                                } else {
                                    left.by_ref().for_each(|p| g.comes(p));
                                }
                            }
                            now += 1.0 / 30.0;
                            g.goes(now, &mut ears);
                            assert!(now < 1_500.0, "{} {}: {i}: it's never over", m.name, way.name);
                        }
                        assert_eq!((asked, left.len()), ([said.len(), 0, 1][how], 0), "{} {}: {i}, {said:?}, told as {how}", m.name, way.name);
                        assert_eq!(g.paid(), end.paid, "{} {}: {i}, told as {how}", m.name, way.name);
                        // (Another bet's set: what's there is the round's. The next one's is what's set then.)
                        g.sets(5_000, 0, 0, false);
                        g.goes(now + 0.1, &mut ears);
                        assert_eq!(g.sum(250), 250, "{}", m.name);
                        g.spins(&mut ears);
                        assert_eq!(g.sum(250), 12_500, "{}", m.name);
                        (told, longest) = (told + 1, longest.max(now));
                    }
                }
            }
            assert!(told >= 9, "{}: only {told}", m.name);
            println!("{}: {told} told, the longest of them {longest:.0} s", m.name);
        }
    }

    /// What came of so many rounds on a machine, one right after another.
    struct Played {
        all: f64,
        /// It stood still for whoever stands there: so long in all, and at the most at once.
        stood: f64,
        held: f64,
        /// In which beat, and how long in that.
        stands: std::collections::HashMap<u64, f64>,
        /// What was theirs to do; and what they did of it (in which beat, how much later than it was wanted, what, and whether it's waited for).
        asked: Vec<actor::Asked>,
        hits: Vec<(u64, f64, &'static str, bool)>,
        /// The big wins that were celebrated, and at how many of them they were glad: a moment before it, or while it was on.
        big: usize,
        joined: usize,
        /// What the beats were called, one after another (the first is the first).
        beats: Vec<String>,
        /// How long before each of theirs they heard of it, how long they'd have needed, and what they were at.
        told: Vec<(u64, f64, f64, String)>,
        /// How long each of them took, by what's reckoned and by the clock.
        took: Vec<(f32, f32)>,
    }

    /// How a machine's played.
    #[derive(Clone, Copy)]
    struct How {
        /// Every spin's quick. Or it is, and then it isn't, in the middle of it all: the button's held, and let go.
        quick: bool,
        turns: bool,
        /// Somebody presses on every now and then.
        presses: bool,
        /// Whoever stands there is waited for.
        waits: bool,
        page: egui::Rect,
        /// How long a frame is, in seconds; and now and then one takes ages.
        frame: f64,
        stops: bool,
    }

    /// As it comes.
    const PLAIN: How = How { quick: false, turns: false, presses: false, waits: true, page: PAGE, frame: 1.0 / 60.0, stops: false };

    /// So many spins with a bonus among every forty, played like that.
    fn played(n: u8, rounds: u64, how: How) -> Played {
        use pyr_poker::casino::show::{Bet, FIRST, MACHINES, Open, part_seed, round, to_hex};
        let m = &MACHINES[(n - FIRST) as usize];
        // (Every way there is to spin, and every bonus there is to buy.)
        let (spins, bought): (Vec<usize>, Vec<usize>) = (0..m.plays.len()).partition(|p| m.plays[*p].spins);
        let seed = |i: u64| {
            let mut s = [n ^ 0x71; 32];
            s[..8].copy_from_slice(&i.to_le_bytes());
            s
        };
        actor::WAITS.set(how.waits);
        actor::HELD.take();
        actor::ASKED.take();
        actor::BEATS.take();
        actor::TOLD.take();
        actor::TOOK.take();
        actor::HITS.take();
        let (mut g, mut ears, mut now, mut kept) = (unseen(n), Ears::default(), 0.0, 0);
        let (mut heard, mut big, mut joined, mut dice, mut quick) = (0, 0, 0, 0x9e37_79b9_7f4a_7c15 ^ n as u64, how.quick);
        for i in 0..rounds {
            let nth = (i / 41) as usize;
            let play = if i % 41 == 40 { bought[nth % bought.len()] } else { spins[nth % spins.len()] };
            let bet = Bet { machine: n, bet: 100, play: play as u8, kept };
            let mut said = Vec::new();
            let end = loop {
                let s = round(&bet, &seed(i), &said).unwrap();
                if s.asks == 0 {
                    break s;
                }
                said.push((i as usize + said.len()) as u8 % s.asks);
            };
            let seeds = (0..=said.len() as u32).map(|k| to_hex(&part_seed(&seed(i), k))).collect();
            let parts = Open { bet, nonce: 0, commit: [0; 32], client_seed: [0; 32], seeds, said, since: None }.told().unwrap().0;
            g.sets(100, kept, spins[nth % spins.len()] as u8, quick);
            if m.plays[play].spins { g.spins(&mut ears) } else { g.buys(m.plays[play].price, &mut ears) }
            let from = now;
            let mut parts = Some(parts);
            let mut party: Option<(f64, bool)> = None;
            while g.is() != Is::Still {
                // (The house takes a moment to answer.)
                if now - from > 0.08 {
                    parts.take().into_iter().flatten().for_each(|p| g.comes(p));
                }
                dice ^= dice << 13;
                dice ^= dice >> 7;
                dice ^= dice << 17;
                if how.presses && dice % 40 == 0 {
                    g.hurries();
                }
                if how.turns && dice % 50 == 1 {
                    quick = !quick;
                    g.sets(100, kept, spins[nth % spins.len()] as u8, quick);
                }
                now += if how.stops && dice % 600 == 7 { 2.5 } else { how.frame };
                g.goes_in(how.page, now, &mut ears);
                assert!(now - from < 1_500.0, "{}: {i}: it's never over", m.name);
                if ears.0[heard..].iter().any(|s| s.starts_with("big")) {
                    party = Some((now, false));
                }
                heard = ears.0.len();
                if let Some((since, glad)) = &mut party {
                    *glad |= now - g.who().came_ago(now) > *since - 2.5;
                }
            }
            if let Some((_, glad)) = party {
                (big, joined) = (big + 1, joined + glad as usize);
            }
            kept = end.kept;
        }
        actor::WAITS.set(true);
        let (mut stood, mut held, mut since, mut last) = (0.0, 0.0f64, f64::NEG_INFINITY, f64::NEG_INFINITY);
        let mut stands = std::collections::HashMap::<u64, f64>::new();
        for (t, beat) in actor::HELD.take() {
            if t - last > 0.05 {
                since = t;
            }
            *stands.entry(beat).or_default() += how.frame;
            (last, stood) = (t, stood + how.frame);
            held = held.max(t - since);
        }
        Played { all: now, stood, stands, held, asked: actor::ASKED.take(), hits: actor::HITS.take(), big, joined, beats: actor::BEATS.take(), told: actor::TOLD.take(), took: actor::TOOK.take() }
    }

    /// (Dec 29) Whoever stands beside a machine moves at a pace of their own, and the machine hardly waits for them: they're told early, and set out sooner. So the same rounds take hardly longer than they
    /// would if nobody was waited for at all, and it never stands still for more than a moment. And what they do lands on what it's for: not a tenth of a second early, nor late, also where somebody presses on in
    /// the middle of it all. (Where it couldn't, they let it be.)
    #[test]
    fn the_reels_dont_wait_for_them() {
        use pyr_poker::casino::show::{FIRST, MACHINES};
        let mut wrong = Vec::new();
        for (m, n) in MACHINES.iter().zip(FIRST..) {
            // (Ember's young dragon is told of his bites by numbers of their own, and he's off as he likes: he comes down when he does.)
            let off = |p: &Played| p.hits.iter().filter(|h| (2..actor::OWN).contains(&h.0) && h.3).fold((0.0f64, 0.0f64), |(a, b), h| (a.min(h.1), b.max(h.1)));
            let sure = |p: &Played| (p.hits.iter().filter(|h| (2..actor::OWN).contains(&h.0) && h.3).count(), p.asked.iter().filter(|a| a.waits).count());
            // (What came before those that were off, and after.)
            let around = |p: &Played, by: f64| p.hits.iter().filter(|h| (2..actor::OWN).contains(&h.0) && h.3 && h.1.abs() > by).for_each(|h| println!("    OFF {:+.2} s, {} in the last of: {}", h.1, h.2, p.beats[(h.0 as usize).saturating_sub(6)..h.0 as usize].join(" ")));
            // (Each of their moves by itself: how often it was theirs to do, and how often they did it.)
            let moves = |p: &Played| {
                let did: std::collections::HashSet<u64> = p.hits.iter().map(|h| h.0).collect();
                let mut all = std::collections::BTreeMap::<(&'static str, &str, bool), (usize, usize)>::new();
                for a in &p.asked {
                    let e = all.entry((a.what, a.of.as_str(), a.waits)).or_default();
                    *e = (e.0 + 1, e.1 + did.contains(&a.beat) as usize);
                }
                all.into_iter().map(|((what, of, waits), (asked, there))| (format!("{what} at {of}"), (asked, there, waits))).collect::<Vec<_>>()
            };
            let mut waited = (0, 0.0);
            for quick in [false, true] {
                let (p, by_itself) = (played(n, 615, How { quick, ..PLAIN }), played(n, 615, How { quick, waits: false, ..PLAIN }));
                let (more, (early, late), (there, asked)) = (p.all / by_itself.all, off(&p), sure(&p));
                let what = format!("{:<18} {} {:6.0} s, {more:.3} times what it's with nobody waited for; it stood still for {:.1} s of that, {:.2} s at the most; they were there for {there} of {asked}, from {early:.2} to {late:.2} s after it was wanted; glad of {} of {} big wins", m.name, if quick { "quick" } else { "     " }, p.all, p.stood, p.held, p.joined, p.big);
                println!("{what}");
                around(&p, 0.1);
                if !quick {
                    let mut all = std::collections::BTreeMap::<&str, Vec<(f32, f32)>>::new();
                    by_itself.beats.iter().zip(&by_itself.took).for_each(|(b, t)| all.entry(b).or_default().push(*t));
                    for (of, t) in all {
                        let n = t.len() as f32;
                        let (said, took) = (t.iter().map(|t| t.0.min(9.9)).sum::<f32>() / n, t.iter().map(|t| t.1).sum::<f32>() / n);
                        let (less, more) = t.iter().fold((0.0f32, 0.0f32), |(a, b), t| (a.min(t.1 - t.0), b.max(t.1 - t.0)));
                        println!("    TOOK {} {of}: {} times, reckoned {said:.2}, took {took:.2} s ({less:+.2} to {more:+.2})", m.id, t.len());
                    }
                }
                if !quick {
                    let did: std::collections::HashSet<u64> = p.hits.iter().map(|h| h.0).collect();
                    for a in p.asked.iter().filter(|a| a.waits && !did.contains(&a.beat)) {
                        let told = p.told.iter().find(|t| t.0 == a.beat);
                        let told = told.map_or("never told".into(), |t| format!("told {:.2} s before, needing {:.2}, {}", t.1, t.2, t.3));
                        println!("    MISS {} {} at {}: {told}; after {}", m.id, a.what, a.of, p.beats[(a.beat as usize).saturating_sub(5)..a.beat as usize].join(" "));
                    }
                }
                let mut stands = std::collections::BTreeMap::<(&'static str, &str), Vec<f64>>::new();
                for a in p.asked.iter().filter(|a| a.waits) {
                    stands.entry((a.what, a.of.as_str())).or_default().push(p.stands.get(&a.beat).copied().unwrap_or(0.0));
                }
                for ((what, of), t) in stands {
                    let (n, all, most) = (t.len(), t.iter().sum::<f64>(), t.iter().fold(0.0f64, |a, b| a.max(*b)));
                    println!("    STOOD {} {} {what} at {of}: {:.2} s of {n} times, {most:.2} at the most; over a second {} times", m.id, if quick { "quick" } else { "plain" }, all / n as f64, t.iter().filter(|t| **t > 1.0).count());
                }
                for (name, (asked, there, waits)) in moves(&p) {
                    let what = format!("{} {} {name}: {there} of {asked}{}", m.id, if quick { "quick" } else { "plain" }, if waits { ", waited for" } else { "" });
                    println!("    MOVE {what}");
                    // (One that's hardly ever seen would be lost among all the others.)
                    if waits && asked >= 5 && (there as f64) < if quick { 0.35 } else { 0.5 } * asked as f64 {
                        wrong.push(what);
                    }
                }
                // (Where every spin's quick there isn't the time for all of it. And here one round comes right after another, with no breath between them: who's just blown on the embers is still at it when
                // the next of them lie there, and lets those be.)
                let (longer, all, merry) = if quick { (1.06, 0.40, 0.60) } else { (1.03, 0.75, 0.75) };
                // (Whoever cheers does it when a win's celebrated, if they aren't in the middle of something. Zeus is no friend of yours.)
                let glum = unseen(n).who().joys() && (p.joined as f64) < merry * p.big as f64;
                if more > longer || p.held > kit::MOMENT as f64 + 0.05 || early < -0.1 || late > 0.1 || (there as f64) < all * asked as f64 || glum {
                    wrong.push(what);
                }
                waited = (waited.0 + asked, waited.1 + p.stood);
            }
            for (name, how) in [
                ("pressed on", How { presses: true, ..PLAIN }),
                ("quick and pressed on", How { quick: true, presses: true, ..PLAIN }),
                ("quick now and then", How { turns: true, ..PLAIN }),
                ("at a hundred and forty-four", How { frame: 1.0 / 144.0, ..PLAIN }),
                ("at thirty-seven", How { frame: 1.0 / 37.0, ..PLAIN }),
                ("with stops", How { stops: true, presses: true, ..PLAIN }),
                ("on a narrow page", How { page: egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(700.0, 813.0)), ..PLAIN }),
            ] {
                let p = played(n, 246, how);
                let ((early, late), (there, asked)) = (off(&p), sure(&p));
                let far = p.hits.iter().filter(|h| (2..actor::OWN).contains(&h.0) && h.3 && h.1.abs() > 0.2).count();
                let what = format!("{:<18} {name}: {:6.0} s; it stood still for {:.1} s of that, {:.2} s at the most; they were there for {there} of {asked}, {far} of them more than .2 s off, from {early:.2} to {late:.2} s after it was wanted", m.name, p.all, p.stood, p.held);
                println!("{what}");
                around(&p, 0.2);
                // (It goes nearly three times as fast where it's pressed on, till the beat's over, and as fast as ever after it: nobody sees two tenths of a second in that. The blow itself goes as it goes: if
                // the button's let go just before it, that much of it's early. And where there's no room for them, it's all one.)
                let by = if how.turns { 0.32 } else { 0.2 };
                let room = how.page == PAGE;
                if p.held > kit::MOMENT as f64 + 0.05 || room && (early < -by || late > by) || !room && p.stood > 0.0 {
                    wrong.push(what);
                }
                waited = (waited.0 + asked, waited.1 + p.stood);
            }
            // (Who's never waited for, though the machine says that they are, isn't asked for in the right beat.)
            if waited.0 > 0 && waited.1 == 0.0 {
                wrong.push(format!("{}: they're never waited for", m.name));
            }
        }
        assert!(wrong.is_empty(), "the reels wait for them, or they aren't there:\n{}", wrong.join("\n"));
    }

    /// (Dec 29) Some moments are all about whoever stands there, and wait for them before they begin: Loki's trick, the phoenix, a sky that's full. A press while one's waited for is for the wait, and that's over
    /// as it begins: what was waited for is seen for as long as it's meant to be. (Three seconds of a phoenix went by in one, for somebody who'd only wanted the reels to hurry.)
    #[test]
    fn a_press_in_the_wait_is_for_the_wait() {
        use pyr_poker::casino::show::{Bet, asgard::Beat as asgard_beats, bluff as bluff_rules, bluff::Beat as bluff_beats, moon as moon_rules, moon::Beat as moon_beats};
        fn see<S: kit::Scene>(name: &str, beats: &[S::Beat], nth: usize, who: (u8, f64), quick: bool) {
            let (waited, took, came) = kit::held::<S>(beats, nth, who, quick, None);
            println!("{name}{}: held for {waited:.2} s, and then it takes {took:.2} s; they {} there", if quick { ", quick" } else { "" }, if came { "were" } else { "weren't" });
            assert!(waited > 0.15 && came, "{name}: it wasn't held for them, or they never came: this proves nothing");
            for of_it in [0.0, 0.3, 0.6, 0.9] {
                let (less, same, there) = kit::held::<S>(beats, nth, who, quick, Some(waited * of_it));
                println!("    pressed on after {:.2} s: held for {less:.2} s, it takes {same:.2} s; they {} there", waited * of_it, if there { "were" } else { "weren't" });
                assert!(less <= waited + 0.02 && (same - took).abs() < 0.06, "{name}: held for {less:.2} s where it's pressed on (else {waited:.2}), and then seen for {same:.2} s (else {took:.2})");
                // (Who's winding up already isn't stopped by that: and they are, by the end of it. A press as it begins lets them off, if they haven't begun.)
                assert!(there || of_it < 0.9, "{name}: they'd begun, and never came");
            }
        }
        // The first round of a machine that has one of those where they aren't ready for it, with every spin quick and without.
        fn find<S: kit::Scene>(name: &str, n: u8, play: u8, which: fn(&S::Beat) -> bool) {
            'paces: for quick in [false, true] {
                for i in 0u64..40_000 {
                    let mut seed = [n ^ 0x3c; 32];
                    seed[..8].copy_from_slice(&i.to_le_bytes());
                    let beats: Vec<S::Beat> = told(Bet { machine: n, bet: 100, play, kept: 0 }, seed).0.into_iter().flat_map(S::beats).collect();
                    let who = (play, 4.0 + (i % 32) as f64 * 0.25);
                    for nth in (0..beats.len()).filter(|b| which(&beats[*b])) {
                        if matches!(kit::held::<S>(&beats, nth, who, quick, None), (waited, _, true) if waited > 0.15) {
                            see::<S>(name, &beats, nth, who, quick);
                            continue 'paces;
                        }
                    }
                }
                panic!("{name}, quick {quick}: there's no such round");
            }
        }
        find::<asgard::Asgard>("Loki's trick", ASGARD, 1, |b| matches!(b, asgard_beats::Steps { .. }));
        let line = bluff_rules::Line { kind: bluff_rules::PHOENIX, on: 0b111, times: 1, pays: 100_000 };
        let phoenix = [bluff_beats::Pays { line, paid: 100_000 }, bluff_beats::Over { paid: 100_000 }];
        let sky = [moon_rules::Thing::default(); moon_rules::CELLS];
        let full = || moon_beats::Full { sky };
        let skies = [moon_beats::Floats { hot: false, at: 0 }, moon_beats::Sky { way: 0, hot: false, sky }, full(), full(), moon_beats::Over { won: 0 }];
        for quick in [false, true] {
            see::<bluff::Bluff>("the phoenix", &phoenix, 0, (0, 5.0), quick);
            see::<moon::Moon>("a full sky", &skies, 3, (0, 5.0), quick);
        }
    }

    /// (Dec 29) The god whose feast it is stands there all at once, a moment into it. They know what's theirs from then on: the first thing they've to do they do. (Now and then they'd let that pass: they were told
    /// of it as somebody else.)
    #[test]
    fn a_god_whos_just_come_knows_what_to_do() {
        use pyr_poker::casino::show::{Bet, FIRST, MACHINES, asgard::Beat};
        let m = &MACHINES[(ASGARD - FIRST) as usize];
        let (price, play) = m.plays.iter().zip(0u8..).filter(|p| !p.0.spins).map(|(p, i)| (p.price, i)).next().unwrap();
        for quick in [false, true] {
            let (mut asked, mut there) = ([0; 3], [0; 3]);
            for i in 0u64..240 {
                let god = (i % 3) as usize;
                let mut seed = [0x5d; 32];
                seed[..8].copy_from_slice(&i.to_le_bytes());
                let parts = told_so(Bet { machine: ASGARD, bet: 100, play, kept: 0 }, seed, god as u8).0;
                let beats: Vec<Beat> = parts.iter().cloned().flat_map(<asgard::Asgard as kit::Scene>::beats).collect();
                // (As they come right after it: later on there's time enough for all of it.)
                let Some(sits) = beats.iter().position(|b| matches!(b, Beat::Sits { .. })) else { continue };
                actor::ASKED.take();
                actor::HITS.take();
                let (mut g, mut ears, mut now) = (unseen(ASGARD), Ears::default(), 0.0);
                // (Somebody else stands there till then.)
                g.sets(100, 0, ((i + 1) % 3) as u8, quick);
                g.buys(price, &mut ears);
                parts.into_iter().for_each(|p| g.comes(p));
                while g.is() != Is::Still {
                    now += 1.0 / 60.0;
                    g.goes(now, &mut ears);
                }
                // (The beats are counted from one.)
                let first = actor::ASKED.take().into_iter().find(|a| a.waits && a.beat as usize > sits + 1);
                if let Some(a) = first.filter(|a| (a.beat as usize) < sits + 6) {
                    asked[god] += 1;
                    there[god] += actor::HITS.take().iter().any(|h| h.0 == a.beat) as usize;
                }
            }
            println!("quick {quick}: the first thing they've to do, they do {there:?} of {asked:?} times");
            assert!(asked.iter().zip(there).all(|(a, t)| *a >= 20 && t as f64 >= if quick { 0.8 } else { 0.95 } * *a as f64), "quick {quick}: {there:?} of {asked:?}");
        }
    }

    /// (Dec 29) Loki's picked while the spins go by themselves, and the very next one begins with his trick: the reels turn on for him till he's snapped his fingers. (He came just as they were held for whoever had
    /// stood there. So they were held for nobody, and he snapped them a second after they'd gone into step.)
    #[test]
    fn a_god_whos_called_between_two_spins_is_waited_for() {
        use pyr_poker::casino::show::{Bet, Beats, asgard::Beat};
        let spin = |play: u8, i: u64| {
            let mut seed = [0x77 ^ play; 32];
            seed[..8].copy_from_slice(&i.to_le_bytes());
            told(Bet { machine: ASGARD, bet: 100, play, kept: 0 }, seed)
        };
        let steps = |parts: &[Beats]| matches!(<asgard::Asgard as kit::Scene>::beats(parts[0].clone()).into_iter().next(), Some(Beat::Steps { .. }));
        let dry: Vec<Vec<Beats>> = (0..).map(|i| spin(0, i)).filter(|(_, end)| end.paid == 0 && end.asks == 0).map(|s| s.0).take(5).collect();
        let tricks: Vec<Vec<Beats>> = (0..).map(|i| spin(1, i)).filter(|(parts, end)| end.asks == 0 && steps(parts)).map(|s| s.0).take(5).collect();
        for quick in [false, true] {
            let (mut asked, mut off) = (0, Vec::new());
            for (before, trick) in dry.iter().zip(&tricks) {
                // (So long after the one before it's over the next one's there: he comes a tenth of a second after that.)
                for after in [0.0, 0.03, 0.06, 0.09, 0.12, 0.20] {
                    let (mut g, mut ears, mut now) = (unseen(ASGARD), Ears::default(), 0.0);
                    let mut goes = |g: &mut Box<dyn Goes>, play: u8| {
                        now += 1.0 / 60.0;
                        g.sets(100, 0, play, quick);
                        g.goes(now, &mut ears);
                        now
                    };
                    while goes(&mut g, 0) < 3.0 {}
                    g.spins(&mut Ears::default());
                    before.iter().cloned().for_each(|p| g.comes(p));
                    let mut over = goes(&mut g, 1);
                    while g.is() != Is::Still {
                        over = goes(&mut g, 1);
                    }
                    actor::ASKED.take();
                    actor::HITS.take();
                    while after > 0.0 && goes(&mut g, 1) < over + after {}
                    g.sets(100, 0, 1, quick);
                    g.spins(&mut Ears::default());
                    trick.iter().cloned().for_each(|p| g.comes(p));
                    while g.is() != Is::Still {
                        goes(&mut g, 1);
                    }
                    let his = actor::ASKED.take().into_iter().find(|a| a.of == "Steps").expect("his trick's the first thing in it");
                    asked += 1;
                    off.extend(actor::HITS.take().iter().find(|h| h.0 == his.beat).map(|h| h.1));
                }
            }
            let most = off.iter().fold(0.0f64, |a, b| a.max(b.abs()));
            let what = format!("quick {quick}: he snaps his fingers {} of {asked} times, {most:.2} s off at the most", off.len());
            println!("{what}");
            assert!(off.len() * 10 >= asked * 9 && most < 0.12, "{what}");
        }
    }

    /// (Dec 29) The graphics card begins anew in the middle of a spin, and for three seconds there's nothing to be seen of it. All of it stands still till its pictures are there again, and so does whoever stands
    /// beside it. (He went on without the reels: the sword was down three seconds before its duel.)
    #[test]
    fn nobody_goes_on_while_theres_nothing_to_see() {
        use pyr_poker::casino::show::{Bet, Beats, ronin::Beat};
        let seed = |i: u64| {
            let mut seed = [0x19; 32];
            seed[..8].copy_from_slice(&i.to_le_bytes());
            seed
        };
        let duels = |parts: &[Beats]| parts.iter().cloned().flat_map(<ronin::Ronin as kit::Scene>::beats).any(|b| matches!(b, Beat::Duel { .. }));
        let parts = (0..).map(|i| told(Bet { machine: RONIN, bet: 100, play: 0, kept: 0 }, seed(i)).0).find(|p| duels(p)).unwrap();
        // What's up of him at each moment of the game's own clock, with nothing to be seen for a while from one frame on.
        let film = |gone: Option<usize>| {
            let (mut g, mut ears, mut now) = (kit::Show::<ronin::Ronin>::new(), Ears::default(), 0.0);
            g.sets(100, 0, 0, false);
            g.spins(&mut ears);
            parts.iter().cloned().for_each(|p| g.comes(p));
            (0..420).map(|n| {
                for _ in 0..if gone == Some(n) { 180 } else { 0 } {
                    now += 1.0 / 60.0;
                    g.kit.unseen(now);
                }
                now += 1.0 / 60.0;
                g.goes(now, &mut ears);
                (g.kit.clock, g.kit.actor.picture(now))
            }).collect::<Vec<_>>()
        };
        let plain = film(None);
        assert!(plain.iter().map(|p| p.1).collect::<std::collections::HashSet<_>>().len() > 200, "he hardly moves: this proves nothing");
        for gone in [20, 60, 100, 140] {
            for (clock, is) in film(Some(gone)) {
                // (The frame it's back in counts for a tenth of a second; and a picture sooner or later is all one.)
                let near = plain.partition_point(|p| p.0 < clock - 0.03);
                let was: Vec<u64> = plain[near..].iter().take_while(|p| p.0 < clock + 0.03).map(|p| p.1).collect();
                assert!(was.is_empty() || was.iter().any(|p| p.abs_diff(is) <= 1), "gone from the {gone}th frame on: at {clock:.2} s it's picture {is} of him, and it's one of {was:?} if there's always something to see");
            }
        }
    }

    /// (Dec 29) A round that's come to the most there is pays that, and that's what every machine shows: not what its last win would have made it.
    #[test]
    fn the_most_there_is_is_the_most_thats_shown() {
        use pyr_poker::casino::show::{self as rules, Beats, FIRST, MACHINES};
        for (m, n) in MACHINES.iter().zip(FIRST..) {
            let most = match n {
                ZEUS => Beats::Zeus(vec![rules::zeus::Beat::Most]),
                CANDY => Beats::Candy(vec![rules::candy::Beat::Most]),
                MOLE => Beats::Mole(vec![rules::mole::Beat::Most]),
                FISH => Beats::Fish(vec![rules::fish::Beat::Most]),
                RONIN => Beats::Ronin(vec![rules::ronin::Beat::Most]),
                LIVES => Beats::Lives(vec![rules::lives::Beat::Most]),
                FROST => Beats::Frost(vec![rules::frost::Beat::Most]),
                LIGHT => Beats::Light(vec![rules::light::Beat::Most]),
                DOUBLE => Beats::Double(vec![rules::double::Beat::Most]),
                MOON => Beats::Moon(vec![rules::moon::Beat::Most]),
                HIGH => Beats::High(vec![rules::high::Beat::Most]),
                GRIND => Beats::Grind(vec![rules::grind::Beat::Most]),
                STICKY => Beats::Sticky(vec![rules::sticky::Beat::Most]),
                ASGARD => Beats::Asgard(vec![rules::asgard::Beat::Most]),
                GARDEN => Beats::Garden(vec![rules::garden::Beat::Most]),
                EMBER => Beats::Ember(vec![rules::ember::Beat::Most]),
                BLUFF => Beats::Bluff(vec![rules::bluff::Beat::Most]),
                _ => panic!("there's no machine {n}"),
            };
            let (mut g, mut ears) = (unseen(n), Ears::default());
            g.sets(100, 0, 0, false);
            g.spins(&mut ears);
            g.had(m.most * 100 + 777);
            g.comes(most);
            let mut now = 0.0;
            while g.is() != Is::Still {
                now += 1.0 / 30.0;
                g.goes(now, &mut ears);
                assert!(now < 240.0, "{}: it's never over", m.name);
            }
            assert_eq!((g.paid(), g.shown()), (m.most * 100, m.most * 100), "{}", m.name);
        }
    }

    /// (Dec 29) What a machine keeps for me is there as soon as I look at it, at every bet, and not only once I've spun; and as a bonus goes home it's what's kept since: what there was before that isn't
    /// there again for a moment. (The jar was empty till the first spin, the cat had all her lives.)
    #[test]
    fn whats_kept_is_seen_at_once() {
        use pyr_poker::casino::show::{Bet, Open, machine, part_seed, round, to_hex};
        fn on<S: kit::Scene>(n: u8, seen: fn(&S) -> u64) {
            let m = machine(n).unwrap();
            let seed = |i: u64| {
                let mut s = [n ^ 0x33; 32];
                s[..8].copy_from_slice(&i.to_le_bytes());
                s
            };
            // Two that are kept after a few spins, and that aren't the same.
            let mut kept: Vec<u64> = Vec::new();
            let mut last = 0;
            for i in 0..4_000 {
                let s = round(&Bet { machine: n, bet: 100, play: 0, kept: last }, &seed(i), &[]).unwrap();
                if s.asks == 0 {
                    last = s.kept;
                    if last > 0 && !kept.contains(&last) {
                        kept.push(last);
                    }
                }
                if kept.len() == 2 {
                    break;
                }
            }
            let [was, is] = kept[..] else { panic!("{}: {kept:?}", m.name) };
            let (mut g, mut ears) = (kit::Show::<S>::new(), Ears::default());
            let lay = g.scene.lays(PAGE);
            let mut now = 0.0;
            for k in [was, is, was] {
                now += 1.0 / 60.0;
                g.sets(100, k, 0, false);
                g.steps(now, &lay, &mut ears);
                assert_eq!(seen(&g.scene), k, "{}: at once", m.name);
            }
            // A bonus that's bought, to its end: the house has told what's kept since as it told of that.
            let (play, way) = m.plays.iter().enumerate().find(|p| !p.1.spins).unwrap();
            let bet = Bet { machine: n, bet: 100, play: play as u8, kept: was };
            let mut said = Vec::new();
            while round(&bet, &seed(9), &said).unwrap().asks > 0 {
                said.push(0);
            }
            let open = Open { bet, nonce: 0, commit: [0; 32], client_seed: [0; 32], seeds: (0..=said.len() as u32).map(|k| to_hex(&part_seed(&seed(9), k))).collect(), said, since: None };
            g.buys(way.price, &mut ears);
            open.told().unwrap().0.into_iter().for_each(|p| g.comes(p));
            // (Some look at it as their bonus goes off the page: once they're home, and what was in the air has landed. And Sticky Fingers' sack tears in its bonus, and hangs there torn for a moment more, till there's a new one.)
            let (from, tears) = (now, n == STICKY);
            let (mut still, mut home) = (0.0, 0);
            while still < if tears { 1.0 } else { 0.35 } || now - from < 0.5 {
                now += 1.0 / 60.0;
                g.sets(100, is, 0, false);
                g.steps(now, &lay, &mut ears);
                still = if g.is() == Is::Still { still + 1.0 / 60.0 } else { 0.0 };
                let there = seen(&g.scene);
                home = if g.is_home() { home + 1 } else { 0 };
                assert!(home < 20 || there == is || tears && there != was, "{}: {} s: what was there before the bonus is back ({there}, not {is})", m.name, now - from);
                assert!(now - from < 1_500.0, "{}: it's never over", m.name);
            }
            assert!(g.is_home() && seen(&g.scene) == is, "{}", m.name);
        }
        on(CANDY, candy::Candy::seen);
        on(MOLE, mole::Mole::seen);
        on(FISH, fish::Fish::seen);
        on(RONIN, ronin::Ronin::seen);
        on(LIVES, lives::Lives::seen);
        on(FROST, frost::Frost::seen);
        on(LIGHT, light::LastLight::seen);
        on(DOUBLE, double::Double::seen);
        on(MOON, moon::Moon::seen);
        on(HIGH, high::High::seen);
        on(GRIND, grind::Grind::seen);
        on(STICKY, sticky::Sticky::seen);
        on(ASGARD, asgard::Asgard::seen);
        on(GARDEN, garden::Garden::seen);
        on(EMBER, ember::Ember::seen);
        on(BLUFF, bluff::Bluff::seen);
        // (Zeus counts his thrones by himself.)
        let (mut g, mut ears) = (zeus::Zeus::new(), Ears::default());
        for (i, k) in [40, 260, 40].into_iter().enumerate() {
            g.sets(100, k, 0, false);
            Goes::goes(&mut g, (i + 1) as f64 / 60.0, &mut ears);
            assert_eq!(g.grudge as u64, k, "Zeus: at once");
        }
    }

    /// A round of this machine's that's said all of, the first way each time: what it's told as, and how it ends.
    fn told(bet: pyr_poker::casino::show::Bet, seed: [u8; 32]) -> (Vec<Beats>, pyr_poker::casino::show::Stand) {
        told_so(bet, seed, 0)
    }

    /// The same, and it's that way each time.
    fn told_so(bet: pyr_poker::casino::show::Bet, seed: [u8; 32], way: u8) -> (Vec<Beats>, pyr_poker::casino::show::Stand) {
        use pyr_poker::casino::show::{Open, part_seed, round, to_hex};
        let mut said = Vec::new();
        while round(&bet, &seed, &said).unwrap().asks > 0 {
            said.push(way);
        }
        let seeds = (0..=said.len() as u32).map(|k| to_hex(&part_seed(&seed, k))).collect();
        Open { bet, nonce: 0, commit: [0; 32], client_seed: [0; 32], seeds, said, since: None }.told().unwrap()
    }

    /// (Dec 29) The same machine is open on two pages of mine, and I've just asked for a round here as one of the other's comes, at its own bet: what had set out for mine shows that one, whole and at its bet.
    #[test]
    fn a_round_of_another_page_takes_the_place_of_mine() {
        use pyr_poker::casino::show::{Bet, FIRST, MACHINES};
        for (m, n) in MACHINES.iter().zip(FIRST..) {
            let (play, way) = m.plays.iter().enumerate().find(|p| !p.1.spins).unwrap();
            let (parts, end) = told(Bet { machine: n, bet: 5_000, play: play as u8, kept: 0 }, [n ^ 0x77; 32]);
            for (bought, long) in [(false, 1), (false, 90), (true, 1), (true, 90)] {
                let (mut g, mut ears, mut now) = (unseen(n), Ears::default(), 0.0);
                g.sets(100, 0, 0, false);
                if bought { g.buys(way.price, &mut ears) } else { g.spins(&mut ears) }
                for _ in 0..long {
                    now += 1.0 / 60.0;
                    g.goes(now, &mut ears);
                }
                g.refused();
                g.sets(5_000, 0, 0, false);
                g.buys(way.price, &mut ears);
                parts.iter().for_each(|p| g.comes(p.clone()));
                assert_eq!(g.sum(250), 12_500, "{}", m.name);
                while g.is() != Is::Still {
                    now += 1.0 / 30.0;
                    g.goes(now, &mut ears);
                    assert!(now < 1_500.0, "{}: it's never over", m.name);
                }
                assert_eq!((g.paid(), g.shown()), (end.paid, end.paid), "{}, {long} steps after mine", m.name);
            }
        }
    }

    /// (Dec 29) The house hasn't heard what I've said: it's asked again, on every machine, and what's picked then is what's said.
    #[test]
    fn a_word_that_isnt_heard_is_asked_again() {
        use pyr_poker::casino::show::{Bet, FIRST, MACHINES};
        for (m, n) in MACHINES.iter().zip(FIRST..) {
            let (play, way) = m.plays.iter().enumerate().rfind(|p| !p.1.spins).unwrap();
            let seed = (0u8..).map(|i| [i ^ n; 32]).find(|s| told(Bet { machine: n, bet: 100, play: play as u8, kept: 0 }, *s).0.len() > 1).unwrap();
            let (parts, end) = told(Bet { machine: n, bet: 100, play: play as u8, kept: 0 }, seed);
            let (mut g, mut ears, mut now, mut parts) = (unseen(n), Ears::default(), 0.0, parts.into_iter());
            g.sets(100, 0, 0, false);
            g.buys(way.price, &mut ears);
            g.comes(parts.next().unwrap());
            let mut refused = false;
            while g.is() != Is::Still {
                if g.is() == Is::Asks {
                    if !refused {
                        g.picks(1, &mut ears);
                        assert_eq!((g.said(), g.is()), (Some(1), Is::Going), "{}", m.name);
                        g.refused();
                        assert_eq!((g.said(), g.is()), (None, Is::Asks), "{}", m.name);
                        refused = true;
                    }
                    g.picks(0, &mut ears);
                    assert_eq!((g.said(), g.is()), (Some(0), Is::Going), "{}", m.name);
                    g.comes(parts.next().unwrap());
                }
                now += 1.0 / 30.0;
                g.goes(now, &mut ears);
                assert!(now < 1_500.0, "{}: it's never over", m.name);
            }
            assert_eq!((g.paid(), refused), (end.paid, true), "{}", m.name);
        }
    }

    /// (Dec 29) While the spins go by themselves, a flight of To the Moon's is landed by itself after a while. If how it goes on is here by then (it was said on my other page), there's nothing left to say.
    #[test]
    fn whats_said_elsewhere_isnt_said_again() {
        use pyr_poker::casino::show::{Bet, machine};
        let bet = Bet { machine: MOON, bet: 100, play: 2, kept: 0 };
        let parts = (0u8..).map(|i| told(bet, [i; 32]).0).find(|p| p.len() > 1).unwrap();
        for here in [false, true] {
            let (mut g, mut ears, mut now, mut parts) = (unseen(MOON), Ears::default(), 0.0, parts.clone().into_iter());
            let mut goes = |g: &mut Box<dyn Goes>| {
                now += 1.0 / 30.0;
                g.goes(now, &mut ears);
                assert!(now < 400.0, "it never asks");
            };
            g.sets(100, 0, 0, false);
            g.buys(machine(MOON).unwrap().plays[2].price, &mut Ears::default());
            g.comes(parts.next().unwrap());
            while g.is() != Is::Asks {
                goes(&mut g);
            }
            (0..900).for_each(|_| goes(&mut g));
            assert_eq!((g.said(), g.is()), (None, Is::Asks), "nobody's said anything");
            g.alone(true);
            if here {
                parts.for_each(|p| g.comes(p));
            }
            goes(&mut g);
            assert_eq!(g.said(), if here { None } else { Some(0) });
        }
    }

    /// (Dec 28) What's to be read on a machine's page can be read, on any page and all through a round: its name and its plates are whole on it, out from under the app's round button, and none lies on another;
    /// there's a letter for all that's written; and on Pyr's own page as it's opened nothing's written smaller than can be read. (Three names were cut off at the page's edge, and two plates were half
    /// under the button.)
    #[test]
    fn whats_read_can_be_read() {
        whats_read(0);
    }

    /// (Dec 30) And in nine times as many other rounds: two of Double Trouble's numbers went over the page's edge in rounds this didn't draw. (About four minutes: run it by itself.)
    #[test]
    #[ignore]
    fn whats_read_can_be_read_in_other_rounds() {
        (1..10).for_each(whats_read);
    }

    fn whats_read(salt: u8) {
        use pyr_poker::casino::show::{Bet, FIRST, MACHINES, part, part_seed};
        const PAGES: [(f32, f32); 11] = [(640.0, 870.0), (1288.0, 813.0), (1269.0, 768.0), (866.0, 506.0), (1100.0, 620.0), (1900.0, 900.0), (2560.0, 1300.0), (1200.0, 900.0), (640.0, 700.0), (760.0, 475.0), (500.0, 400.0)];
        let only = std::env::var("ONLY").ok();
        let look = |i: usize| -> Vec<String> {
            let (n, m) = (FIRST + i as u8, &MACHINES[i]);
            let (ctx, mut g, mut ears, mut now) = (egui::Context::default(), open(n).unwrap(), Ears(Vec::new(), true), 0.0f64);
            letters(&ctx);
            let mut wrong = std::collections::BTreeMap::<(usize, String), String>::new();
            for (page, (w, h)) in PAGES.into_iter().enumerate() {
                let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h));
                let (at, round) = button(area);
                // How high each of them gets that's written (some grow as they come).
                let mut high = std::collections::BTreeMap::<String, f32>::new();
                // (Not with the greatest sums there can be: those are only to be all there.)
                let greatest = std::cell::Cell::new(false);
                let mut before: Vec<put::Put> = Vec::new();
                let mut away: Option<String> = None;
                let mut frame = |g: &mut Box<dyn Game>, now: f64, ears: &mut Ears, doing: &str| -> bool {
                    let mut there = false;
                    put::all();
                    let _ = ctx.run(egui::RawInput { screen_rect: Some(area), time: Some(now), max_texture_side: Some(8192), ..Default::default() }, |ctx| {
                        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| there = g.show(ui, area, now, ears));
                    });
                    // (What's told of a win over the reels has a test of its own: `sums_never_hide_each_other`.)
                    let mut all: Vec<put::Put> = put::all().into_iter().filter(|p| !["sum", "tag", "sign"].contains(&p.what)).collect();
                    // (What's under the cards that ask for a way is in the dark.)
                    let cards = all.iter().rposition(|p| p.what == "over");
                    if let Some(i) = cards {
                        all.drain(..=i);
                    }
                    let shakes = all.iter().filter(|p| p.what == "shakes").map(|p| p.at.size().max_elem()).fold(0.0, f32::max) + 1.0;
                    let mut no = |what: String, p: &put::Put| {
                        let by = format!("{} at {w}x{h}, {doing}: {what}: {:?} {:?}", m.name, p.at, p.says);
                        wrong.entry((page, what)).or_insert(by);
                    };
                    for (j, p) in all.iter().enumerate().filter(|(_, p)| p.what != "shakes") {
                        if p.what == "lacks" {
                            no(format!("there's no letter for all of {:?}", p.says), p);
                        }
                        // (Dec 29: what's said on the cards that ask for a way, on half of Pyr's own page too, two games side by side; and on a quarter of it, four at once.)
                        if p.what == "says" {
                            if w >= 600.0 && (h >= 700.0 || w >= 760.0) && p.says.parse::<f32>().unwrap() < kit::READ {
                                no(format!("what's said on a card is written {} high", p.says), p);
                            }
                            continue;
                        }
                        // (What's on its way in comes from somewhere else, and the cards that ask for a way wait under the page for theirs: only where a thing stands counts.)
                        if cards.is_some() && p.at.top() >= area.bottom() || !before.iter().any(|q| q.what == p.what && q.says == p.says && (q.at.center() - p.at.center()).length() < shakes) {
                            continue;
                        }
                        if !area.expand(shakes).contains_rect(p.at) {
                            no(format!("the {} isn't whole on the page", p.what), p);
                        }
                        if (p.at.clamp(at) - at).length() < round - shakes {
                            no(format!("the {} is under the button", p.what), p);
                        }
                        if p.what == "words" {
                            if !greatest.get() {
                                let h = high.entry(p.says.clone()).or_default();
                                *h = h.max(p.at.height());
                            }
                        } else if p.what != "number" && let Some(q) = all[..j].iter().find(|q| !["words", "number", "shakes"].contains(&q.what) && q.at.shrink(1.0).intersects(p.at.shrink(1.0))) {
                            no(format!("the {} lies on the {}", p.what, q.what), p);
                        }
                    }
                    before = all;
                    there
                };
                // (Its pictures are read as they're asked for.)
                let by = std::time::Instant::now() + std::time::Duration::from_secs(60);
                while !frame(&mut g, now, &mut ears, "still") {
                    assert!(std::time::Instant::now() < by, "{}: its pictures don't come", m.name);
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                // A spin that pays a little, and a bonus that's been bought: another of them on each page, and another way to go on. And (0.18.1) as big as they get: a spin that comes to more than a trillion,
                // which is all there can be, and a bonus at the dearest bet. (A sum of ten figures lay on how many candles were lit.)
                let bought: Vec<u8> = (0..m.plays.len() as u8).filter(|p| m.plays[*p as usize].price >= 1_000).collect();
                let mut kept = 0;
                let mut rounds = vec![(100, 0, 20..1_400), (100, bought[page % bought.len()], 0..u64::MAX), (100_000_000_000, 0, 1_000..2_500)];
                if page % 4 == 1 {
                    rounds.push((100_000_000, bought[page / 4 % bought.len()], 0..u64::MAX));
                }
                for (chips, play, pays) in rounds {
                    greatest.set(chips > 100_000_000);
                    let price = m.plays[play as usize].price;
                    let seed = |i: u32| part_seed(&[n ^ salt; 32], page as u32 * 100_000 + i);
                    // (Some machines hardly ever pay ten times over without a bonus: then it's the most that's come in all of these, at a bet that makes as much of it.)
                    let comes = |i: u32| match part(&Bet { machine: n, bet: chips, play, kept }, &seed(i), None).0 { s if s.asks == 0 => s.paid, _ => 0 };
                    let (first, chips) = (0..20_000).find(|i| play > 0 || pays.contains(&comes(*i))).map_or_else(
                        || {
                            let (paid, i) = (0..20_000).map(|i| (comes(i), i)).max().unwrap();
                            (i, chips * pays.start / paid.clamp(1, pays.start) / 1_000 * 1_000)
                        },
                        |i| (i, chips),
                    );
                    let bet = Bet { machine: n, bet: chips, play, kept };
                    let doing = format!("{} at {} a spin", m.plays[play as usize].name, num::commas(chips));
                    let (mut stand, beats) = part(&bet, &seed(first), None);
                    g.sets(chips, kept, play, true);
                    let plays = g.music();
                    if play > 0 { g.buys(price as u64, &mut ears) } else { g.spins(&mut ears) }
                    g.comes(beats);
                    let (mut parts, began) = (0, now);
                    while g.is() != Is::Still {
                        now += 1.0 / 12.0;
                        frame(&mut g, now, &mut ears, &doing);
                        if g.is() == Is::Asks {
                            let way = (page as u8 + parts) % stand.asks;
                            g.picks(way as usize, &mut ears);
                            let _ = g.said();
                            parts += 1;
                            let (next, beats) = part(&bet, &seed(first + 50_000 + parts as u32), Some((stand, way)));
                            stand = next;
                            g.comes(beats);
                        }
                        // (An hour and a half at its own pace, with nobody pressing on: Nine Lives' tomb goes on for as long as the cat has lives, and one in a thousand of the dearest is some seven hundred spins.)
                        assert!(now - began < 5_400.0, "{} at {w}x{h}, {doing}, {parts} words said: it's never over", m.name);
                    }
                    // (Home again as its last card goes, and not only once another spin's asked for: the mole's card said he'd come back up, and there he stood in the gold gallery.)
                    // (Half a second for it: Rock Garden's spring goes once it's all still.)
                    for _ in 0..6 {
                        now += 1.0 / 12.0;
                        frame(&mut g, now, &mut ears, &doing);
                    }
                    if g.seated() || g.music() != plays {
                        away.get_or_insert_with(|| format!("{} at {w}x{h}, {}: it's over, and it isn't home (it plays {:?}, and before that it was {plays:?})", m.name, m.plays[play as usize].name, g.music()));
                    }
                    kept = stand.kept;
                }
                if let Some(by) = away {
                    wrong.insert((page, "home".into()), by);
                }
                let (least, what) = high.iter().map(|(t, h)| (*h, t)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or_else(|| panic!("{} at {w}x{h}: nothing's written", m.name));
                println!("{} at {w}x{h}: the smallest that's written is {least:.1} high ({what:?})", m.name);
                if w == 1288.0 && least < 8.0 {
                    wrong.insert((page, "small".into()), format!("{} at {w}x{h}: {what:?} is written {least:.1} high", m.name));
                }
            }
            wrong.into_values().collect()
        };
        let mine: Vec<usize> = (0..MACHINES.len()).filter(|i| only.as_ref().is_none_or(|o| o.split(',').any(|o| o == MACHINES[*i].id))).collect();
        let next = std::sync::atomic::AtomicUsize::new(0);
        let wrong = std::sync::Mutex::new(Vec::new());
        std::thread::scope(|s| {
            for _ in 0..5 {
                s.spawn(|| {
                    while let Some(i) = mine.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        let w = look(*i);
                        wrong.lock().unwrap().extend(w);
                    }
                });
            }
        });
        let wrong = wrong.into_inner().unwrap();
        assert!(wrong.is_empty(), "{} things, by rounds {salt}:\n{}", wrong.len(), wrong.join("\n"));
    }

    /// (Dec 30) What's been won together comes up all at once, each sum over its own places, with a little sign under it at some machines: none of it lies on any other, at any stake. (At a hundred million a spin five
    /// kinds at once on Rock Garden were five sums nearly as wide as the reels, each on the sign of the one before; and the prize of Mole Money's chests lay on what the block over it had paid, at any bet.)
    #[test]
    fn sums_never_hide_each_other() {
        use pyr_poker::casino::show::{Bet, FIRST, MACHINES, part, part_seed};
        const PAGES: [(f32, f32); 4] = [(1288.0, 813.0), (2248.0, 1260.0), (866.0, 506.0), (640.0, 870.0)];
        const BETS: [u64; 4] = [100, 100_000, 10_000_000, 100_000_000];
        let look = |i: usize| -> (usize, usize, Vec<String>) {
            let (n, m) = (FIRST + i as u8, &MACHINES[i]);
            let (ctx, mut g, mut ears, mut now) = (egui::Context::default(), open(n).unwrap(), Ears(Vec::new(), true), 0.0f64);
            letters(&ctx);
            let seed = |i: u32| part_seed(&[n; 32], i);
            // Of a good many spins in a row, each with what the machine has kept of the one before, those that pay the most without a bonus: there's a lot in them at once.
            let (mut best, mut kept) = (Vec::<(u64, u32, u64)>::new(), 0);
            for i in 0..3_000 {
                let of = Bet { machine: n, bet: 100, play: 0, kept };
                let mut stand = part(&of, &seed(i), None).0;
                if stand.asks == 0 && stand.paid > 0 {
                    best.push((stand.paid, i, kept));
                }
                let mut parts = 0;
                while stand.asks > 0 {
                    parts += 1;
                    stand = part(&of, &seed(1_000_000 + i * 100 + parts), Some((stand, 0))).0;
                }
                kept = stand.kept;
            }
            best.sort_by_key(|(paid, ..)| std::cmp::Reverse(*paid));
            best.truncate(8);
            // (And a run of them on each page, whatever they come to: The Daily Grind's desk has to fill up for a payday. And each bonus there is to buy, another round of it on each page.)
            let bought: Vec<u8> = (0..m.plays.len() as u8).filter(|p| m.plays[*p as usize].price >= 1_000).collect();
            let (mut most, mut wrong, mut all) = (0, std::collections::BTreeMap::<(usize, u64, u8, u32), String>::new(), 0);
            for (page, (w, h)) in PAGES.into_iter().enumerate() {
                let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h));
                let mut frame = |g: &mut Box<dyn Game>, now: f64, ears: &mut Ears| -> bool {
                    let mut there = false;
                    let _ = ctx.run(egui::RawInput { screen_rect: Some(area), time: Some(now), max_texture_side: Some(8192), ..Default::default() }, |ctx| {
                        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| there = g.show(ui, area, now, ears));
                    });
                    there
                };
                let by = std::time::Instant::now() + std::time::Duration::from_secs(60);
                while !frame(&mut g, now, &mut ears) {
                    assert!(std::time::Instant::now() < by, "{}: its pictures don't come", m.name);
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                let spins = BETS.into_iter().flat_map(|bet| best.iter().map(move |(_, i, kept)| (bet, 0, *i, Some(*kept))));
                let run = (0..40).map(|i| (BETS[page], 0, 5_000 + page as u32 * 100 + i, (i == 0).then_some(0)));
                let buys = [100, 100_000_000].into_iter().flat_map(|bet| bought.iter().map(move |play| (bet, *play, page as u32, Some(0))));
                let mut left = 0;
                for (bet, play, i, kept) in spins.chain(run).chain(buys) {
                    let of = Bet { machine: n, bet, play, kept: kept.unwrap_or(left) };
                    let (mut stand, beats) = part(&of, &seed(i), None);
                    g.sets(bet, of.kept, play, true);
                    if play > 0 { g.buys(m.plays[play as usize].price as u64, &mut ears) } else { g.spins(&mut ears) }
                    g.comes(beats);
                    let (mut parts, began) = (0, now);
                    all += 1;
                    while g.is() != Is::Still {
                        now += 1.0 / 12.0;
                        put::all();
                        frame(&mut g, now, &mut ears);
                        if g.is() == Is::Asks {
                            let way = (page as u8 + parts) % stand.asks;
                            g.picks(way as usize, &mut ears);
                            let _ = g.said();
                            parts += 1;
                            let (next, beats) = part(&of, &seed(i + 50_000 + parts as u32), Some((stand, way)));
                            stand = next;
                            g.comes(beats);
                        }
                        let mut told = put::all();
                        // (What's under the cards that ask for a way is in the dark.)
                        if let Some(i) = told.iter().rposition(|p| p.what == "over") {
                            told.drain(..=i);
                        }
                        told.retain(|p| ["sum", "tag", "sign"].contains(&p.what));
                        most = most.max(told.iter().filter(|p| p.what == "sum").count());
                        for (j, p) in told.iter().enumerate() {
                            if let Some(q) = told[..j].iter().find(|q| q.at.shrink(1.5).intersects(p.at.shrink(1.5))) {
                                let both = q.at.intersect(p.at).size();
                                wrong.entry((page, bet, play, i)).or_insert_with(|| {
                                    let (bet, name) = (num::commas(bet), m.plays[play as usize].name);
                                    format!("{} at {w}x{h}, {name} at {bet} a spin, round {i}: the {} {:?} and the {} {:?} are on each other by {:.0}x{:.0}: {:?} {:?}", m.name, p.what, p.says, q.what, q.says, both.x, both.y, p.at, q.at)
                                });
                            }
                        }
                        assert!(now - began < 5_400.0, "{} at {w}x{h}: it's never over", m.name);
                    }
                    left = stand.kept;
                }
            }
            (most, all, wrong.into_values().collect())
        };
        let next = std::sync::atomic::AtomicUsize::new(0);
        let only = std::env::var("ONLY").ok();
        let mine: Vec<usize> = (0..MACHINES.len()).filter(|i| only.as_ref().is_none_or(|o| o.split(',').any(|o| o == MACHINES[*i].id))).collect();
        let all = std::sync::Mutex::new(Vec::new());
        std::thread::scope(|s| {
            for _ in 0..5 {
                s.spawn(|| {
                    while let Some(i) = mine.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        let (most, played, wrong) = look(*i);
                        println!("{}: {most} sums at once; {} rounds of {played} with two on each other", MACHINES[*i].name, wrong.len());
                        all.lock().unwrap().extend(wrong);
                    }
                });
            }
        });
        let wrong = all.into_inner().unwrap();
        assert!(wrong.is_empty(), "{} rounds:\n{}", wrong.len(), wrong.join("\n"));
    }

    /// Whoever stands beside a frame is there whole or not at all, and there on any page as wide as Pyr's own is as it's opened; the frame's on the page, with what hangs on it, and it's never much smaller for
    /// their sake. (Half of Frostbeard was off the page as it's opened, and then all of him.)
    #[test]
    fn whoever_stands_there_is_there_whole() {
        let all = [
            ("candy", &candy::PLACE),
            ("mole", &mole::PLACE),
            ("fish", &fish::PLACE),
            ("ronin", &ronin::PLACE),
            ("lives", &lives::PLACE),
            ("frost", &frost::PLACE),
            ("light", &light::PLACE),
            ("double", &double::PLACE),
            ("moon", &moon::PLACE),
            ("high", &high::PLACE),
            ("grind", &grind::PLACE),
            ("sticky", &sticky::PLACE),
            ("asgard", &asgard::PLACE),
            ("garden", &garden::PLACE),
            ("ember", &ember::PLACE),
        ];
        // (Zeus has a page of his own, and so has the one whose face is the machine: `bluff::tests` looks at that.)
        assert_eq!(all.len() + 2, pyr_poker::casino::show::MACHINES.len(), "a machine isn't looked at here");
        for (name, s) in all {
            for (w, h) in [(1288.0, 813.0), (1269.0, 768.0), (866.0, 506.0), (1100.0, 620.0), (1900.0, 900.0), (2560.0, 1300.0), (1200.0, 900.0), (640.0, 700.0), (500.0, 400.0)] {
                let l = kit::Lay::of(egui::Rect::from_min_size(egui::pos2(30.0, 20.0), egui::vec2(w, h)), s);
                let page = l.area.expand(0.5);
                assert!(page.contains_rect(l.frame), "{name} {w}x{h}: {:?}", l.frame);
                assert!(l.him.is_some() || w < h * 1.5, "{name} {w}x{h}: nobody's there");
                let Some(him) = l.him else { continue };
                let (from, to) = (him.left() + him.width() * 0.165, him.left() + him.width() * s.ends);
                assert!(from >= page.left() && to <= page.right(), "{name} {w}x{h}: from {from} to {to}");
                // (On a page that's higher than it's wide, as high as a frame of that width can be.)
                let most = (h * 0.99).min(w * s.frame.y / s.frame.x);
                assert!(page.x_range().contains(l.meter.left()) && l.frame.height() > (h * 0.60).min(most * 0.75), "{name} {w}x{h}: {:?} {:?}", l.meter, l.frame);
            }
        }
    }

    /// Each sound that's asked for in a machine's code is one it has; and one that climbs is at most a tone and a half off what's kept.
    #[test]
    fn what_a_machine_plays_is_there() {
        let kit = include_str!("kit.rs");
        for (n, code, kit) in [(ZEUS, include_str!("zeus.rs"), ""), (CANDY, include_str!("candy.rs"), kit), (MOLE, include_str!("mole.rs"), kit), (FISH, include_str!("fish.rs"), kit), (RONIN, include_str!("ronin.rs"), kit), (LIVES, include_str!("lives.rs"), kit), (FROST, include_str!("frost.rs"), kit), (LIGHT, include_str!("light.rs"), kit), (DOUBLE, include_str!("double.rs"), kit), (MOON, include_str!("moon.rs"), kit), (HIGH, include_str!("high.rs"), kit), (GRIND, include_str!("grind.rs"), kit), (STICKY, include_str!("sticky.rs"), kit), (ASGARD, concat!(include_str!("asgard.rs"), include_str!("crossing.rs")), kit), (GARDEN, include_str!("garden.rs"), kit), (EMBER, include_str!("ember.rs"), kit), (BLUFF, include_str!("bluff.rs"), kit)] {
            let mut seen = 0;
            // (Some come a little later than what they come of: those are written down as `Plays("...`; what somebody says, as `Says("...`.)
            for name in code.split("Sound { name: \"").skip(1).chain(code.split("Plays(\"").skip(1)).chain(code.split("Says(\"").skip(1)).chain(kit.split("Sound { name: \"").skip(1)).map(|r| r.split('"').next().unwrap()) {
                assert!(heard(n, name, 0).is_some(), "{name}");
                seen += 1;
            }
            assert!(seen > 15, "{seen}");
            for name in ["gather", "big1", "big2", "big3", "big4", "big5"] {
                assert!(heard(n, name, 0).is_some(), "{n}: {name}");
            }
            for c in kit::CLIMB {
                assert_eq!(heard(n, "win", c).unwrap().1, 0, "{n}: {c}");
            }
        }
        for name in ["win", "gather", "throne"] {
            for c in [0, 200, 400, 700, 900, 1_200, 1_400, 1_600, 1_900, 2_100] {
                let (_, off) = heard(ZEUS, name, c).unwrap();
                assert!(off == 0 || name == "throne" && c > 1_200, "{name} {c}: {off}");
            }
        }
    }
}
