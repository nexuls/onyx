//! The mounted volumes, and waiting until they change.
//!
//! Only what a person would look for is listed. Systems mount many file systems
//! for themselves, and showing them would bury the few that matter.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(not(target_os = "linux"))]
mod other;

#[cfg(target_os = "linux")]
use linux as system;
#[cfg(not(target_os = "linux"))]
use other as system;

pub use system::VolumeChanges;

use onyx_core::{AbsPath, Volume};

/// Where something is mounted that may hold a trash. Much more than what
/// [`volumes`] lists: also `/tmp`, for example, which is often a volume of its own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mounts {
    /// These answer at once.
    pub local: Vec<AbsPath>,
    /// These depend on another computer or program, and may take minutes.
    pub slow: Vec<AbsPath>,
    /// Nothing is there yet. Looking inside would mount something, wanted or not.
    pub waiting: Vec<AbsPath>,
}

/// Every mount that may hold files of the user. Empty on systems that keep the
/// trash themselves.
#[must_use]
pub fn mounts() -> Mounts {
    system::mounts()
}

/// The mounted volumes, the one with the system first.
///
/// Never waits for another computer, so network volumes have no capacity.
#[must_use]
pub fn volumes() -> Vec<Volume> {
    system::volumes()
}
