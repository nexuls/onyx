//! Looks into archives: zip, 7z, tar, and single files that were packed.
//!
//! Archives come from anywhere, so a [helper](serve) that is locked in decodes them, and
//! this side believes nothing that it says (decision 0027). [`Reading`] gives what comes,
//! piece by piece, and [`Contents`] keeps the list. A name that would lead out of the
//! folder never becomes an [`ArchivePath`].
//!
//! [`extract`] writes what comes out, through `onyx-fs` and out of sight. The transfer slice
//! then gives it its place. [`pack`] makes new archives, without a helper, as it only reads
//! files of the user.

mod contents;
mod encoding;
mod entry;
mod error;
mod extract;
mod format;
mod helper;
mod limits;
mod pack;
mod path;
mod reading;
mod recipe;
mod target;
#[cfg(test)]
mod testing;
mod unpack;
mod watcher;
mod wire;

pub use contents::Contents;
pub use encoding::Encoding;
pub use entry::{Entry, Kind};
pub use error::{ReadError, Trouble};
pub use extract::{Room, Top, extract};
pub use format::{Format, Packing, sounds_like_archive, sounds_like_package};
#[cfg(feature = "test-support")]
pub use helper::pretend;
pub use helper::{is_helper, serve};
pub use pack::{PackError, Packer, common_folder, pack, suggested_name};
pub use path::{ArchivePath, LeftOut, NameError};
pub use reading::{Found, Password, Reading, Wish};
pub use recipe::{Recipe, Shape, Strength};
pub use watcher::{UnpackError, Watcher};
