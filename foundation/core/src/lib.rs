//! Domain types shared by every part of Onyx.
//!
//! Each type here is a parsed value: holding one proves that its rules were
//! checked, so no later code needs to check again. The crate is pure. It does
//! no I/O and knows nothing about the user interface or the operating system's
//! services, which keeps it quick to build and easy to test.

mod abs_path;
mod access;
mod byte_size;
mod capacity;
mod category;
mod children;
mod command_line;
mod destination;
mod drive;
mod entry;
mod entry_name;
mod file_types;
mod file_uri;
pub mod links;
mod marks;
mod name_key;
mod new_name;
mod non_empty;
mod percent;
mod permissions;
mod place;
mod seen_part;
mod within;
mod wording;

pub use abs_path::{AbsPath, AbsPathError};
pub use access::{Access, AccessEdit, AccessRules, GroupId, PermissionsEdit, UserId};
pub use byte_size::ByteSize;
pub use capacity::{Capacity, CapacityError};
pub use category::Category;
pub use children::Children;
pub use command_line::CommandLine;
pub use destination::{Destination, DestinationError};
pub use drive::{Device, DormantVolume, Lock, Release};
pub use entry::{Entry, EntryKind, LinkTarget};
pub use entry_name::{DisplayName, EntryName, EntryNameError};
pub use file_types::{FileTypes, fits_pattern};
pub use file_uri::{file_uri, parse_file_uri};
pub use marks::{Mark, MarkedPaths, Marks};
pub use name_key::NameKey;
pub use new_name::{NameRules, NewName, NewNameError};
pub use non_empty::NonEmpty;
pub use percent::{percent_decode, percent_encode};
pub use permissions::{PermissionBit, Permissions, PermissionsError, Right, Who};
pub use place::{StandardFolder, Volume, VolumeKind};
pub use seen_part::SeenPart;
pub use within::Within;
pub use wording::{Clock, DateStyle, Units, Wording};
