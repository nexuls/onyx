//! Changes one file that is held, and tells what became of it.

use onyx_core::{AbsPath, Access, GroupId, Permissions, PermissionsEdit, UserId};
use rustix::fs::Stat;
use rustix::io::Errno;
use rustix::process::geteuid;

use super::AccessChange;
use super::target::Target;
use crate::change::ChangeError;

/// Returns what the file has now if that is something new, and what went wrong. Both are
/// possible at once, for example if only the owner could be changed.
pub(super) fn apply(
    target: &Target,
    found: &Stat,
    edit: PermissionsEdit,
    user: Option<UserId>,
    group: Option<GroupId>,
) -> (Option<Access>, Option<ChangeError>) {
    let before = access(found);
    let result = change_one(target, before, edit, user, group);
    let after = target.look().map(|found| access(&found));
    match after {
        Ok(after) => ((after != before).then_some(after), result.err()),
        Err(error) => (None, Some(error.into())),
    }
}

fn change_one(
    target: &Target,
    before: Access,
    edit: PermissionsEdit,
    user: Option<UserId>,
    group: Option<GroupId>,
) -> Result<(), ChangeError> {
    let user = user.filter(|user| *user != before.user);
    let group = group.filter(|group| *group != before.group);
    let mut now = before;
    if user.is_some() || group.is_some() {
        let given = target.give_to(user, group);
        given.map_err(|error| refused(error, before, ChangeError::NotAdministrator))?;
        // The system takes the bits away that run a program as its owner. They come
        // back only if the edit names them, since the owner is another one now.
        now = access(&target.look()?);
        if user.is_some_and(|user| user != now.user)
            || group.is_some_and(|group| group != now.group)
        {
            return Err(ChangeError::Ignored);
        }
    }
    let wanted = edit.apply(now.permissions);
    if wanted != now.permissions {
        let allowed = target.allow(wanted);
        allowed.map_err(|error| refused(error, now, ChangeError::Ignored))?;
        if access(&target.look()?).permissions != wanted {
            return Err(ChangeError::Ignored);
        }
    }
    Ok(())
}

/// What a refusal means. The system has one word for "not yours" and for "not on this
/// drive". `to_owner` is what it means for somebody whose file it is.
fn refused(error: Errno, now: Access, to_owner: ChangeError) -> ChangeError {
    let me = geteuid();
    match error {
        Errno::PERM if me.is_root() => ChangeError::Ignored,
        Errno::PERM if me.as_raw() == now.user.0 => to_owner,
        Errno::PERM => ChangeError::NotOwner,
        error => error.into(),
    }
}

pub(super) fn described(path: &AbsPath, found: &Stat, after: Access) -> AccessChange {
    AccessChange {
        path: path.clone(),
        before: access(found),
        after,
        identity: identity(found),
    }
}

#[allow(
    clippy::useless_conversion,
    clippy::unnecessary_cast,
    reason = "these numbers have other types on other systems"
)]
pub(super) fn access(found: &Stat) -> Access {
    Access {
        permissions: Permissions::from_mode(found.st_mode.into()),
        user: UserId(found.st_uid),
        group: GroupId(found.st_gid),
    }
}

#[allow(
    clippy::unnecessary_cast,
    clippy::cast_sign_loss,
    reason = "these numbers have other types on other systems"
)]
pub(super) fn identity(found: &Stat) -> (u64, u64) {
    (found.st_dev as u64, found.st_ino as u64)
}
