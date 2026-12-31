//! Looks into archives: zip, 7z, tar, and single files that were packed.
//!
//! Archives come from anywhere, so a [helper](serve) that is locked in decodes them, and
//! this side believes nothing that it says (decision 0027). [`Reading`] gives what comes,
//! piece by piece. A name that would lead out of the folder never becomes an
//! [`ArchivePath`]. [`look`] tells only the list, and a [`Tree`] makes folders of it.
//!
//! [`extract`] writes what comes out, all of it or a [`Choice`], through `onyx-fs` and out of sight. The transfer slice
//! then gives it its place. [`pack`] makes new archives, without a helper, as it only reads
//! files of the user.

mod choice;
mod copies;
mod encoding;
mod entry;
mod error;
mod extract;
mod format;
mod helper;
mod limits;
mod look;
mod pack;
mod path;
mod reading;
mod recipe;
mod target;
#[cfg(test)]
mod testing;
mod tree;
mod unpack;
mod watcher;
mod wire;

pub use choice::Choice;
pub use copies::{Copies, is_copy};
pub use encoding::Encoding;
pub use entry::{Entry, Kind};
pub use error::{ReadError, Trouble};
pub use extract::{Room, Source, Take, Top, extract};
pub use format::{Format, Packing, opens_as_archive, sounds_like_archive, sounds_like_package};
#[cfg(feature = "test-support")]
pub use helper::pretend;
pub use helper::{is_helper, serve};
pub use look::{About, End, News, Piece, look};
pub use onyx_fs::Stamp;
pub use pack::{PackError, Packer, common_folder, pack, suggested_name};
pub use path::{ArchivePath, LeftOut, NameError};
pub use reading::{Found, Password, Reading, Wish};
pub use recipe::{Recipe, Shape, Strength};
pub use tree::{By, Id, Inside, Nature, Order, Thing, Tree};
pub use watcher::{UnpackError, Watcher};
