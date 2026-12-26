//! [`Target`]: one file whose permissions are read and then changed, with no way for
//! another one to take its place in between.
//!
//! The usual call goes by name and follows links. Whoever may write in the folder could
//! put a link there at the right moment, and we would open up what it leads to.

use std::ffi::OsStr;
use std::os::fd::BorrowedFd;

use onyx_core::{GroupId, Permissions, UserId};
use rustix::fs::{AtFlags, Gid, Mode, Stat, Uid, chownat};
use rustix::io::Errno;

/// Linux can hold a file without opening it, which needs no permission for the file.
#[cfg(target_os = "linux")]
pub(super) struct Target(std::os::fd::OwnedFd);

#[cfg(target_os = "linux")]
impl Target {
    pub(super) fn find(folder: BorrowedFd<'_>, name: &OsStr) -> Result<Self, Errno> {
        use rustix::fs::{OFlags, openat};
        // With these flags a link is held itself.
        let flags = OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        openat(folder, name, flags, Mode::empty()).map(Self)
    }

    pub(super) fn look(&self) -> Result<Stat, Errno> {
        rustix::fs::fstat(&self.0)
    }

    /// Must not be called for a link.
    pub(super) fn allow(&self, permissions: Permissions) -> Result<(), Errno> {
        use std::os::fd::AsRawFd as _;

        use rustix::fs::{CWD, chmodat};
        // What is only held cannot be changed directly. This name of the kernel leads
        // to the very file, whatever has its old name by now.
        let held = format!("/proc/self/fd/{}", self.0.as_raw_fd());
        let mode = Mode::from_raw_mode(permissions.mode());
        chmodat(CWD, held, mode, AtFlags::empty())
    }

    pub(super) fn give_to(
        &self,
        user: Option<UserId>,
        group: Option<GroupId>,
    ) -> Result<(), Errno> {
        let (user, group) = numbers(user, group);
        chownat(&self.0, "", user, group, AtFlags::EMPTY_PATH)
    }
}

/// Other systems can leave links alone in each call, so the name is enough.
#[cfg(not(target_os = "linux"))]
pub(super) struct Target<'a> {
    folder: BorrowedFd<'a>,
    name: &'a OsStr,
}

#[cfg(not(target_os = "linux"))]
impl<'a> Target<'a> {
    #[allow(clippy::unnecessary_wraps, reason = "the same on every system")]
    pub(super) const fn find(folder: BorrowedFd<'a>, name: &'a OsStr) -> Result<Self, Errno> {
        Ok(Self { folder, name })
    }

    pub(super) fn look(&self) -> Result<Stat, Errno> {
        rustix::fs::statat(self.folder, self.name, AtFlags::SYMLINK_NOFOLLOW)
    }

    pub(super) fn allow(&self, permissions: Permissions) -> Result<(), Errno> {
        // Not every system has as many bits as a `u32`.
        let mode = Mode::from_bits_truncate(permissions.mode().try_into().unwrap_or_default());
        rustix::fs::chmodat(self.folder, self.name, mode, AtFlags::SYMLINK_NOFOLLOW)
    }

    pub(super) fn give_to(
        &self,
        user: Option<UserId>,
        group: Option<GroupId>,
    ) -> Result<(), Errno> {
        let (user, group) = numbers(user, group);
        chownat(
            self.folder,
            self.name,
            user,
            group,
            AtFlags::SYMLINK_NOFOLLOW,
        )
    }
}

fn numbers(user: Option<UserId>, group: Option<GroupId>) -> (Option<Uid>, Option<Gid>) {
    let user = user.map(|user| Uid::from_raw(user.0));
    (user, group.map(|group| Gid::from_raw(group.0)))
}
