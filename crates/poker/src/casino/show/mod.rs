//! Pyr Casino's slots made anew (Blue, Dec 26: "remake all Pyr Casino's slots so they are massively improved"). Each is a game of its own.

pub mod zeus;

/// Where what happens in a round is told, beat by beat. (What there is to tell is only put together if somebody's listening.)
pub trait Tape<B> {
    fn add(&mut self, b: impl FnOnce() -> B);
}

/// Nobody's listening.
pub struct Silent;

impl<B> Tape<B> for Silent {
    #[inline(always)]
    fn add(&mut self, _: impl FnOnce() -> B) {}
}

impl<B> Tape<B> for Vec<B> {
    fn add(&mut self, b: impl FnOnce() -> B) {
        self.push(b());
    }
}
