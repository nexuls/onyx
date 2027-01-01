//! [`joined_among`]: finds where a drive is mounted again inside of a folder on it.
//!
//! Whoever adds up what is on a drive goes by the number that the kernel gives to each
//! volume. Btrfs has one for each subvolume, so `/home` looks like another drive although it
//! takes room on the same one. And a folder can be mounted a second time somewhere else,
//! where it would be counted twice. The list of mounts tells both.

use std::collections::BTreeMap;

use onyx_core::AbsPath;

use super::mounts::{Mount, Storage};
use super::{Joined, around};

/// `volume` tells the number of the volume that a folder is on.
pub(super) fn joined_among(
    mounts: &[Mount],
    folder: &AbsPath,
    volume: impl Fn(&AbsPath) -> Option<u64>,
) -> Joined {
    let mut joined = Joined::default();
    // Other kinds have no source of their own, or one for each part.
    let on = around(mounts, folder).filter(|on| on.source.starts_with(b"/dev/"));
    let Some(on) = on.filter(|on| on.storage() == Some(Storage::Local)) else {
        return joined;
    };
    let own = volume(folder);
    let mut parts: BTreeMap<u64, Vec<&Mount>> = BTreeMap::new();
    for mount in mounts {
        // What lies below another mount cannot be seen.
        let is_seen = || around(mounts, &mount.folder).is_some_and(|top| std::ptr::eq(top, mount));
        if mount.source != on.source || !mount.folder.is_below(folder) || !is_seen() {
            continue;
        }
        match volume(&mount.folder) {
            Some(part) if Some(part) != own => parts.entry(part).or_default().push(mount),
            _ => joined.again.push(mount.folder.clone()),
        }
    }
    for mut mounts in parts.into_values() {
        // The one that shows most of it. The others show a folder in it once more.
        mounts.sort_by_key(|mount| mount.part.len());
        let mut folders = mounts.into_iter().map(|mount| mount.folder.clone());
        joined.parts.extend(folders.next());
        joined.again.extend(folders);
    }
    joined
}

#[cfg(test)]
mod tests {
    use super::super::mounts::parse_mounts;
    use super::*;

    const MOUNTS: &[u8] = b"\
1 0 0:30 /@ / rw - btrfs /dev/sda2 rw
2 1 0:30 /@home/me/data /export rw - btrfs /dev/sda2 rw
3 1 0:30 /@home /home rw - btrfs /dev/sda2 rw
4 1 0:30 /@/srv /again rw - btrfs /dev/sda2 rw
5 1 8:1 / /media/D rw - ext4 /dev/sdb1 rw
6 1 0:31 / /proc rw - proc proc rw
";

    #[test]
    fn parts_of_a_drive_are_found_once() {
        let path = |text| AbsPath::parse(text).unwrap();
        let volume = |folder: &AbsPath| match folder.as_path().to_str()? {
            "/" | "/again" => Some(1),
            "/home" | "/export" => Some(2),
            _ => Some(3),
        };
        let mounts = parse_mounts(MOUNTS);
        let found = joined_among(&mounts, &path("/"), volume);
        assert_eq!(found.parts, [path("/home")]);
        assert_eq!(found.again, [path("/again"), path("/export")]);
        for alone in ["/home", "/media/D", "/proc"] {
            let found = joined_among(&mounts, &path(alone), volume);
            assert_eq!(found, Joined::default(), "{alone}");
        }
    }
}
