//! Volumes on Linux, from the kernel's own list of mounts.
//!
//! The kernel also reports changes to that list, so this works without `UDisks2`,
//! which adds the drives that are not mounted, and mounting. See [`drives`](crate::drives).

use std::collections::HashSet;
use std::fs::{self, File};
use std::io;
use std::path::Path;
use std::time::Duration;

use onyx_core::{AbsPath, ByteSize, Capacity, Release, Volume, VolumeKind};
use rustix::event::{PollFd, PollFlags, Timespec, poll};

use self::joined::joined_among;
use self::mounts::{Mount, Storage, parse_mounts};
use super::{Joined, Mounts, Place};
use crate::drives::Signals;

mod joined;
mod mounts;

const MOUNTS: &str = "/proc/self/mountinfo";

pub(super) fn volumes() -> Vec<Volume> {
    let text = fs::read(MOUNTS).unwrap_or_else(|error| {
        log::warn!("cannot read the list of mounts: {error}");
        Vec::new()
    });
    let mut volumes = from_mounts(parse_mounts(&text));
    for volume in &mut volumes {
        volume.capacity = match volume.kind {
            VolumeKind::System | VolumeKind::Internal | VolumeKind::Removable => {
                capacity(volume.folder.as_path())
            }
            // Asking a server that is gone would hang for minutes.
            VolumeKind::Network => None,
        };
    }
    volumes
}

pub(super) fn mounts() -> Mounts {
    let text = fs::read(MOUNTS).unwrap_or_default();
    let mut found = Mounts::default();
    for mount in parse_mounts(&text) {
        match mount.storage() {
            Some(Storage::Local) => found.local.push(mount.folder),
            Some(Storage::Slow) => found.slow.push(mount.folder),
            None if mount.waits() => found.waiting.push(mount.folder),
            None => {}
        }
    }
    found
}

pub(super) fn joined(folder: &AbsPath) -> Joined {
    use std::os::unix::fs::MetadataExt as _;
    let text = fs::read(MOUNTS).unwrap_or_default();
    let volume = |folder: &AbsPath| Some(fs::symlink_metadata(folder.as_path()).ok()?.dev());
    joined_among(&parse_mounts(&text), folder, volume)
}

pub(super) fn place_of(file: &AbsPath, store: &AbsPath) -> Place {
    let text = fs::read(MOUNTS).unwrap_or_default();
    place_among(&parse_mounts(&text), file, store)
}

/// The mount that a path is on.
fn around<'a>(mounts: &'a [Mount], path: &AbsPath) -> Option<&'a Mount> {
    let around = mounts
        .iter()
        .filter(|mount| path.as_path().starts_with(mount.folder.as_path()));
    // Of several at the same folder, the last one hides the others.
    around.max_by_key(|mount| mount.folder.as_path().components().count())
}

fn place_among(mounts: &[Mount], file: &AbsPath, store: &AbsPath) -> Place {
    let around = |path| around(mounts, path);
    let Some(mount) = around(file) else {
        return Place::Passing;
    };
    match mount.storage() {
        Some(Storage::Local) => {}
        Some(Storage::Slow) | None => return Place::Slow,
    }
    if around(store).is_some_and(|store| store.source == mount.source) {
        return Place::Staying;
    }
    let removable = mount.kind() == Some(VolumeKind::Removable);
    if mount.is_plain_drive() && !removable {
        Place::Staying
    } else {
        Place::Passing
    }
}

/// Picks and names what is worth showing.
fn from_mounts(mounts: Vec<Mount>) -> Vec<Volume> {
    let mut sources = HashSet::new();
    let mut volumes: Vec<Volume> = mounts
        .into_iter()
        .filter_map(|mount| {
            let kind = mount.kind()?;
            let name = match mount.folder.name() {
                Some(name) => name.display().to_string(),
                None => "File system".into(),
            };
            // One drive can be mounted at several places, for example once for
            // each subvolume. The first one is enough.
            sources.insert(mount.source).then_some(Volume {
                name,
                folder: mount.folder,
                kind,
                capacity: None,
                release: Release::Never,
            })
        })
        .collect();
    let rank = |volume: &Volume| match volume.kind {
        VolumeKind::System => 0,
        VolumeKind::Internal => 1,
        VolumeKind::Removable => 2,
        VolumeKind::Network => 3,
    };
    volumes.sort_by(|a, b| (rank(a), &a.name).cmp(&(rank(b), &b.name)));
    volumes
}

pub(super) fn capacity(folder: &Path) -> Option<Capacity> {
    let state = rustix::fs::statvfs(folder).ok()?;
    let bytes = |blocks: u64| ByteSize::new(blocks.saturating_mul(state.f_frsize));
    // What this user can still fill, without the part reserved for root.
    Capacity::parse(bytes(state.f_blocks), bytes(state.f_bavail)).ok()
}

/// Notices mounts and unmounts, and drives that are plugged in.
#[derive(Debug)]
pub struct VolumeChanges {
    mounts: File,
    drives: Signals,
}

impl VolumeChanges {
    /// Starts to notice changes.
    ///
    /// # Errors
    ///
    /// Fails when the system does not report mounts.
    pub fn new() -> io::Result<Self> {
        Ok(Self {
            mounts: File::open(MOUNTS)?,
            drives: Signals::listen()?,
        })
    }

    /// Waits for a change, or until the time is over.
    ///
    /// # Errors
    ///
    /// Fails when waiting is not possible.
    pub fn wait(&mut self, longest: Duration) -> io::Result<()> {
        // The kernel reports a new list of mounts as an "error" of the file.
        let mut files = [
            PollFd::new(&self.mounts, PollFlags::PRI),
            PollFd::new(&self.drives, PollFlags::IN),
        ];
        let longest = Timespec::try_from(longest).map_err(io::Error::other)?;
        match poll(&mut files, Some(&longest)) {
            Ok(_) | Err(rustix::io::Errno::INTR) => {}
            Err(error) => return Err(error.into()),
        }
        if !files[1].revents().is_empty() {
            self.drives.settle();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAPTOP: &[u8] = b"\
28 35 0:26 / /proc rw shared:5 - proc proc rw
35 2 259:5 / / rw,relatime shared:1 - ext4 /dev/nvme1n1p5 rw
56 35 0:46 / /tmp rw shared:109 - tmpfs tmpfs rw
60 35 259:4 / /boot rw shared:113 - vfat /dev/nvme1n1p4 rw
61 35 7:1 / /snap/core/1 ro shared:114 - squashfs /dev/loop1 ro
64 35 259:3 / /media/D rw shared:117 - ntfs3 /dev/nvme1n1p3 rw
65 35 259:3 / /srv/again rw shared:117 - ntfs3 /dev/nvme1n1p3 rw
70 35 8:17 / /run/media/me/My\\040Stick rw - vfat /dev/sdb1 rw
71 35 0:90 / /mnt/nas rw - nfs4 nas:/share rw
72 35 0:91 / /home/me/box rw - fuse.sshfs me@box: rw
73 35 0:92 / /run/user/1000/doc rw - fuse.portal portal rw
";

    #[test]
    fn only_volumes_with_the_users_files_are_shown() {
        let volumes = from_mounts(parse_mounts(LAPTOP));
        let found: Vec<_> = volumes
            .iter()
            .map(|volume| (volume.name.as_str(), volume.kind))
            .collect();
        assert_eq!(
            found,
            [
                ("File system", VolumeKind::System),
                ("D", VolumeKind::Internal),
                ("My Stick", VolumeKind::Removable),
                ("box", VolumeKind::Network),
                ("nas", VolumeKind::Network),
            ]
        );
    }

    #[test]
    fn traces_are_left_only_where_they_tell_nothing_new() {
        let secret = b"74 35 254:1 / /mnt/safe rw - ext4 /dev/mapper/safe rw\n";
        let mounts = parse_mounts(&[LAPTOP, secret].concat());
        let place = |file| {
            let path = |path| AbsPath::parse(path).unwrap();
            place_among(&mounts, &path(file), &path("/home/me/.cache"))
        };
        for (file, expected) in [
            ("/home/me/a.jpg", Place::Staying),
            ("/media/D/a.jpg", Place::Staying),
            ("/run/media/me/My Stick/a.jpg", Place::Passing),
            ("/mnt/safe/a.jpg", Place::Passing),
            ("/tmp/a.jpg", Place::Passing),
            ("/mnt/nas/a.jpg", Place::Slow),
            ("/home/me/box/a.jpg", Place::Slow),
        ] {
            assert_eq!(place(file), expected, "{file}");
        }
        // Nothing new is told if the home folder is on the same encrypted drive.
        let store = AbsPath::parse("/mnt/safe/cache").unwrap();
        let file = AbsPath::parse("/mnt/safe/a.jpg").unwrap();
        assert_eq!(place_among(&mounts, &file, &store), Place::Staying);
    }

    #[test]
    fn this_computer_has_a_system_volume() {
        // In a container the root can be an overlay without a device.
        if let Some(volume) = volumes().first() {
            assert_eq!(volume.folder.as_path(), Path::new("/"));
        }
    }

    #[test]
    fn waiting_ends_without_a_change() {
        let mut changes = VolumeChanges::new().unwrap();
        changes.wait(Duration::from_millis(1)).unwrap();
    }
}
