//! Copies what a file has besides its content: times, permissions, and extra
//! attributes.
//!
//! Not every volume can keep them. That is no reason to refuse a copy, but the
//! user should know, so each function says whether everything was kept.

use std::fs::{File, FileTimes, Metadata};

/// Gives an open file or folder what another one has.
pub(super) fn copy_all(from: &File, seen: &Metadata, to: &File) -> bool {
    // Permissions last: they may forbid the rest.
    let extra = copy_extra(from, to);
    let times = copy_times(seen, to);
    copy_permissions(seen, to) && extra && times
}

/// Gives a new file what the one it replaces has: owner, permissions and extra
/// attributes, but not the times. Returns whether nothing is missing.
#[cfg(target_os = "linux")]
pub(super) fn take_over(from: &File, seen: &Metadata, to: &File) -> bool {
    use std::os::unix::fs::MetadataExt as _;

    use rustix::fs::{Gid, Uid, fchown};

    let owner = |metadata: &Metadata| (metadata.uid(), metadata.gid());
    let (user, group) = owner(seen);
    let has_owner = to.metadata().is_ok_and(|now| owner(&now) == (user, group))
        || fchown(to, Some(Uid::from_raw(user)), Some(Gid::from_raw(group))).is_ok();
    // Bits that run a program as its owner are left out, so they would be lost.
    let special = seen.mode() & 0o7000 != 0;
    // Permissions last: they may forbid the rest.
    has_owner && !special && copy_extra(from, to) && copy_permissions(seen, to)
}

fn copy_times(seen: &Metadata, to: &File) -> bool {
    let Ok(modified) = seen.modified() else {
        return true;
    };
    let mut times = FileTimes::new().set_modified(modified);
    if let Ok(accessed) = seen.accessed() {
        times = times.set_accessed(accessed);
    }
    to.set_times(times).is_ok()
}

#[cfg(unix)]
fn copy_permissions(seen: &Metadata, to: &File) -> bool {
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
    // Without the bits that run a program as its owner, since the copy may have
    // another one.
    let wanted = seen.mode() & 0o777;
    // FAT accepts the call and ignores it, so look again.
    to.set_permissions(std::fs::Permissions::from_mode(wanted))
        .is_ok()
        && to.metadata().is_ok_and(|now| now.mode() & 0o777 == wanted)
}

#[cfg(not(unix))]
fn copy_permissions(seen: &Metadata, to: &File) -> bool {
    to.set_permissions(seen.permissions()).is_ok()
}

#[cfg(target_os = "linux")]
fn copy_extra(from: &File, to: &File) -> bool {
    use std::ffi::CStr;

    use rustix::fs::{XattrFlags, fgetxattr, flistxattr, fsetxattr};

    // The kernel allows no longer list and no longer value.
    let mut names = vec![0; 1 << 16];
    let Ok(length) = flistxattr(from, &mut names[..]) else {
        // The source has no such thing.
        return true;
    };
    let mut value = vec![0; 1 << 16];
    let mut kept = true;
    for name in names[..length].split_inclusive(|byte| *byte == 0) {
        let Ok(name) = CStr::from_bytes_with_nul(name) else {
            continue;
        };
        let copied = fgetxattr(from, name, &mut value[..])
            .and_then(|length| fsetxattr(to, name, &value[..length], XattrFlags::empty()));
        // The system sets its own labels. Only tags and access lists come from
        // people.
        let ours = name.to_bytes();
        let ours = ours.starts_with(b"user.") || ours.starts_with(b"system.posix_acl");
        kept &= copied.is_ok() || !ours;
    }
    kept
}

#[cfg(not(target_os = "linux"))]
fn copy_extra(_: &File, _: &File) -> bool {
    true
}
