//! Choosing files for other programs (APP-23): what they want, and whether a choice fits.
//!
//! The program itself reads and writes the files. Here they are only looked at, and the one
//! thing that is ever made is a new folder that the user asks for.

mod place;
mod sieve;

/// What other programs ask, and how they are answered.
pub use onyx_platform::file_chooser::{
    Asked, Choice, Chooser, ChooserError, Chosen, Count, FileFilter, FilterRule, KnownTypes,
    Question, Wanted,
};
pub use place::{Spot, free_places, look_at, make_folder};
pub use sieve::Sieve;
