//! Updating Pyr by what changed (0.16.26). Blue, Dec 22: "I want Pyr updates to work just like the
//! Hearthbound update, speed it up by only updating what has changed. Make updates faster, just like we did
//! in Hearthbound." An update was the whole setup, 106 MB, though most of what's in it is what's there
//! already, and what isn't is nearly so: from 0.16.24 to 0.16.25, a patch of pyr.exe is 5 MB.
//!
//! - A release says (signed, with the rest of it) where the [`List`] of its files is, for each system: every
//!   file's place, its SHA-256, and what it can be made from: patches of the last few versions' files, or the
//!   whole of it where it's small (`list`).
//! - Pyr looks at the files it has against it ([`plan`]), brings only what's needed, and makes the new ones in
//!   a folder of their own beside the ones in use ([`Plan::build`]): each is a file of the list to the byte, or
//!   nothing's done (`work`, `patch`).
//! - Then they change places ([`place`]): the old files are moved aside (which Windows lets happen to a
//!   program that's running) and the new ones take their place, all of them or none; and they can go back
//!   ([`Placed::undo`]).
//!
//! Anything in the way at any point (a file that isn't any version's, no room on the disk, a virus scanner
//! holding on) is an error and nothing's changed: Pyr then brings the whole setup, as it always did.

mod list;
#[cfg(feature = "make")]
pub mod make;
mod patch;
mod place;
mod work;

pub use list::{File, List, Patch, WORK};
pub use patch::{apply, new_size};
pub use place::{Placed, clear, leftovers, place};
pub use pyr_proto::release::Asset;
pub use work::{Fetch, Plan, hash_file, plan};
