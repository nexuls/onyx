//! The only ways in which Onyx changes the files of the user.
//!
//! None of them replaces anything: a name that is taken is an error, found out
//! by the system itself and not by looking first. The rules behind this are in
//! `.agents/architecture/data-safety.md`.

mod attributes;
mod copy;
mod create;
mod delete;
mod error;
mod link;
mod rename;
mod stamp;
mod volume;

pub use copy::{Copied, Copying, copy_file, finish_folder};
pub use create::{create_file, create_folder};
pub use delete::{ConfirmedDelete, Deleted, delete, remove_empty_folder, remove_moved_file};
pub use error::ChangeError;
pub use link::{copy_link, create_link};
pub use rename::rename;
pub use stamp::{Stamp, is_inside};
pub use volume::is_on_volume_of;

#[cfg(all(unix, not(target_vendor = "apple")))]
pub(crate) use stamp::volume_of;
