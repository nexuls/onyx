//! Makes symbolic links.

use std::fs;
use std::io;
use std::path::Path;

use onyx_core::AbsPath;

use super::{ChangeError, Copied, Original, Stamp};

/// Makes a link that leads to `target`, under a name that must be free.
///
/// # Errors
///
/// Fails when the name is taken, the volume knows no links, or the system refuses.
/// Windows refuses unless its developer mode is on.
pub fn create_link(target: &AbsPath, at: &AbsPath) -> Result<(), ChangeError> {
    let is_folder = || fs::metadata(target.as_path()).is_ok_and(|target| target.is_dir());
    link(target.as_path(), at, is_folder)
}

/// Makes a link that leads to the same place, under a name that must be free.
///
/// # Errors
///
/// Fails when the name is taken, or the volume knows no links.
pub fn copy_link(from: &AbsPath, to: &AbsPath) -> Result<Copied, ChangeError> {
    let source = Stamp::of(from)?;
    let leads_to = fs::read_link(from.as_path())?;
    let is_folder = || fs::metadata(from.as_path()).is_ok_and(|target| target.is_dir());
    link(&leads_to, to, is_folder)?;
    Ok(Copied {
        original: Some(Original::link(from, source, leads_to)),
        target: Stamp::of(to)?,
        kept_all: true,
    })
}

#[cfg(unix)]
pub(super) fn link(
    leads_to: &Path,
    at: &AbsPath,
    _: impl FnOnce() -> bool,
) -> Result<(), ChangeError> {
    use rustix::io::Errno;

    std::os::unix::fs::symlink(leads_to, at.as_path()).map_err(|error: io::Error| {
        // A folder closed to the user is another error, so this has one meaning.
        if error.raw_os_error() == Some(Errno::PERM.raw_os_error()) {
            ChangeError::NoLinks
        } else {
            error.into()
        }
    })
}

/// Windows wants to know what a link leads to.
#[cfg(windows)]
pub(super) fn link(
    leads_to: &Path,
    at: &AbsPath,
    is_folder: impl FnOnce() -> bool,
) -> Result<(), ChangeError> {
    let made: io::Result<()> = if is_folder() {
        std::os::windows::fs::symlink_dir(leads_to, at.as_path())
    } else {
        std::os::windows::fs::symlink_file(leads_to, at.as_path())
    };
    Ok(made?)
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    #[test]
    fn a_link_leads_to_its_target_and_replaces_nothing() {
        let tree = Tree::new(&["docs/", "docs/a = 1", "taken = 2"]);
        let path = |name| AbsPath::parse(tree.at(name)).unwrap();
        create_link(&path("docs"), &path("link")).unwrap();
        assert_eq!(fs::read_link(tree.at("link")).unwrap(), tree.at("docs"));
        assert_eq!(fs::read_to_string(tree.at("link/a")).unwrap(), "1");
        for taken in ["taken", "link", "docs"] {
            let result = create_link(&path("docs/a"), &path(taken));
            assert!(matches!(result, Err(ChangeError::Exists)), "{taken}");
        }
        assert_eq!(fs::read_to_string(tree.at("taken")).unwrap(), "2");
    }
}
