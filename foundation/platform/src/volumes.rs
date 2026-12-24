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

use onyx_core::Volume;

/// The mounted volumes, the one with the system first.
///
/// Never waits for another computer, so network volumes have no capacity.
#[must_use]
pub fn volumes() -> Vec<Volume> {
    system::volumes()
}
