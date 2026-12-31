//! Looks into archives: zip, 7z, tar, and single files that were packed.
//!
//! Archives come from anywhere, so a [helper](serve) that is locked in decodes them, and
//! this side believes nothing that it says (decision 0027). [`Reading`] gives what comes,
//! piece by piece, and [`Contents`] keeps the list. A name that would lead out of the
//! folder never becomes an [`ArchivePath`].
//!
//! Nothing is written here. Files get their place through `onyx-fs` and the transfer slice.

mod contents;
mod encoding;
mod entry;
mod error;
mod format;
mod helper;
mod path;
mod reading;
#[cfg(test)]
mod testing;
mod wire;

pub use contents::Contents;
pub use encoding::Encoding;
pub use entry::{Entry, Kind};
pub use error::{ReadError, Trouble};
pub use format::{Format, Packing};
pub use helper::{is_helper, serve};
pub use path::{ArchivePath, LeftOut, NameError};
pub use reading::{Found, Password, Reading, Wish};
