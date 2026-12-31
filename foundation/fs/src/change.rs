//! The only ways in which Onyx changes the files of the user.
//!
//! None of them replaces anything: a name that is taken is an error, found out
//! by the system itself and not by looking first. Only `rewrite` gives a file new
//! content, and only if it still has the one that was read before. The rules behind this are in
//! `.agents/architecture/data-safety.md`.

mod access;
mod attributes;
mod content;
mod copy;
mod create;
mod delete;
mod error;
mod link;
mod new_file;
mod original;
mod rename;
mod rewrite;
mod staging;
mod stamp;
mod volume;
mod web_mark;

pub use access::{AccessChange, AccessReport, change_access, restore_access};
pub use content::{FileContent, ReadFileError, Seen, open_file, read_file};
pub use copy::{Copied, Copying, copy_file, finish_folder};
pub use create::{create_file, create_folder};
pub use delete::{ConfirmedDelete, Deleted, delete, remove_empty_folder};
pub use error::ChangeError;
pub use link::{copy_link, create_link};
pub use new_file::{NewFile, finish_new_folder, second_name, write_link};
pub use original::Original;
pub use rename::rename;
pub use rewrite::{RewriteError, rewrite, write_new};
pub use staging::Staging;
pub use stamp::{Stamp, is_inside};
pub use volume::is_on_volume_of;
pub use web_mark::WebMark;

#[cfg(all(unix, not(target_vendor = "apple")))]
pub(crate) use stamp::volume_of;
