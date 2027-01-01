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

use onyx_core::{AbsPath, Capacity, Volume};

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

/// Where a drive is mounted again inside of a folder on it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Joined {
    /// Other parts of the same drive, each once. Btrfs has such parts, and `/home` often is
    /// one. What is in them takes room on this drive.
    pub parts: Vec<AbsPath>,
    /// What can be seen somewhere else as well. To count it would be wrong.
    pub again: Vec<AbsPath>,
}

/// Looks for such places in a folder.
#[must_use]
pub fn joined(folder: &AbsPath) -> Joined {
    system::joined(folder)
}

/// What it means to read a file, and to keep something about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// On a drive that stays. What is kept about its files tells nobody anything new.
    Staying,
    /// On a drive that can be taken away or is encrypted, or in memory. Whatever is kept
    /// about its files elsewhere is left behind.
    Passing,
    /// On another computer, or made up by a program. Reading may take minutes.
    Slow,
}

/// Where a file is. `store` is where something about it would be kept. Never looks at the
/// file itself, so it does not wait for another computer.
#[must_use]
pub fn place_of(file: &AbsPath, store: &AbsPath) -> Place {
    system::place_of(file, store)
}

/// How much room there is where a folder lies. `None` if the system does not say.
#[must_use]
pub fn capacity_of(folder: &AbsPath) -> Option<Capacity> {
    system::capacity(folder.as_path())
}

/// The mounted volumes, the one with the system first.
///
/// Never waits for another computer, so network volumes have no capacity.
#[must_use]
pub fn volumes() -> Vec<Volume> {
    system::volumes()
}
