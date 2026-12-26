//! Pyr Casino's slots on their stage (0.18; Blue, Dec 26: "remake all Pyr Casino's slots so they are massively improved").
//!
//! The rules are `pyr_poker::casino::show`'s: a round is a list of beats, and what's here only shows them. A game is given a round's beats, a place to be drawn in and the
//! time, and says when it has something to ask or is done. It knows nothing of the app round it ([`House`] is all it has of that), so a game can be drawn by itself, at
//! any moment of any round (examples/lab.rs).

pub mod art;
pub mod brush;
pub mod fx;
pub mod num;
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
