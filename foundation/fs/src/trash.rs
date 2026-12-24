//! [`Trash`]: the trash of the system, where deleted files wait.
//!
//! On Linux Onyx keeps it itself, by the rules that all desktops share, because
//! undo has to know where each file went. Windows and macOS have a call for it,
//! which does not say.

#[cfg(all(unix, not(target_vendor = "apple")))]
mod freedesktop;
#[cfg(any(windows, target_vendor = "apple"))]
mod native;

#[cfg(all(unix, not(target_vendor = "apple")))]
pub use freedesktop::{Trash, TrashedItem};
#[cfg(any(windows, target_vendor = "apple"))]
pub use native::{Trash, TrashedItem};
