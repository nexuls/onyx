//! Volumes on Windows and macOS.
//!
//! Both report changes only to programs with an event loop of the system. Until
//! they have a service for drives (M10), asking every few seconds does the same.

use std::io;
use std::path::Path;
use std::thread;
use std::time::Duration;

use onyx_core::{AbsPath, ByteSize, Capacity, Release, Volume, VolumeKind};
use sysinfo::Disks;

use super::{Joined, Mounts, Place};

/// How soon a new drive appears.
const PAUSE: Duration = Duration::from_secs(2);

/// The system keeps the trash here, so nobody has to look for it.
pub(super) fn mounts() -> Mounts {
    Mounts::default()
}

/// Drives are mounted only once here, or nobody tells.
pub(super) fn joined(_: &AbsPath) -> Joined {
    Joined::default()
}

/// Nothing is kept on these systems yet, and drives on the network are not told apart.
pub(super) fn place_of(_: &AbsPath, _: &AbsPath) -> Place {
    Place::Passing
}

pub(super) fn volumes() -> Vec<Volume> {
    let disks = match Disks::new_with_refreshed_list() {
        Ok(disks) => disks,
        Err(error) => {
            log::warn!("cannot list the drives: {error}");
            return Vec::new();
        }
    };
    let mut volumes: Vec<Volume> = disks
        .iter()
        .filter_map(|disk| {
            let folder = AbsPath::parse(disk.mount_point()).ok()?;
            // macOS splits its system into many volumes below this folder.
            if folder.as_path().starts_with("/System") {
                return None;
            }
            let path = folder.as_path().display().to_string();
            let label = disk.name().to_string_lossy();
            let name = if cfg!(target_os = "windows") {
                let drive = path.trim_end_matches('\\');
                match label.as_ref() {
                    "" => drive.to_owned(),
                    label => format!("{label} ({drive})"),
                }
            } else {
                label.into_owned()
            };
            let system = folder.parent().is_none() && (path == "/" || path.starts_with('C'));
            let kind = if system {
                VolumeKind::System
            } else if disk.is_removable() {
                VolumeKind::Removable
            } else {
                VolumeKind::Internal
            };
            let (total, free) = (disk.total_space(), disk.available_space());
            Some(Volume {
                name,
                folder,
                kind,
                capacity: Capacity::parse(ByteSize::new(total), ByteSize::new(free)).ok(),
                release: Release::Never,
            })
        })
        .collect();
    volumes.sort_by_key(|volume| (volume.kind != VolumeKind::System, volume.name.clone()));
    volumes
}

/// That of the drive a folder lies on.
pub(super) fn capacity(folder: &Path) -> Option<Capacity> {
    let around = |volume: &Volume| folder.starts_with(volume.folder.as_path());
    let volumes = volumes().into_iter().filter(around);
    let nearest = volumes.max_by_key(|volume| volume.folder.as_path().as_os_str().len());
    nearest?.capacity
}

/// Notices mounts and unmounts.
#[derive(Debug)]
pub struct VolumeChanges(());

impl VolumeChanges {
    /// Starts to notice changes.
    ///
    /// # Errors
    ///
    /// Never on this system.
    pub fn new() -> io::Result<Self> {
        Ok(Self(()))
    }

    /// Waits a moment in which volumes may have changed.
    ///
    /// # Errors
    ///
    /// Never on this system.
    pub fn wait(&mut self, longest: Duration) -> io::Result<()> {
        thread::sleep(longest.min(PAUSE));
        Ok(())
    }
}
