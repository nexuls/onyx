//! The only ways in which Onyx changes the files of the user.
//!
//! None of them replaces anything: a name that is taken is an error, found out
//! by the system itself and not by looking first. The rules behind this are in
//! `.agents/architecture/data-safety.md`.

mod create;
mod error;
mod rename;
mod stamp;

pub use create::{create_file, create_folder};
pub use error::ChangeError;
pub use rename::rename;
pub use stamp::{Stamp, is_inside};

#[cfg(all(unix, not(target_vendor = "apple")))]
pub(crate) use stamp::volume_of;
