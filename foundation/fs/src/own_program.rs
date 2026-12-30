//! Replaces the program of Onyx itself with its next version.
//!
//! Like [`crate::own_file`] it replaces without asking, so it is for nothing else.

use std::io::{self, ErrorKind};
use std::path::Path;

use onyx_core::AbsPath;

/// Puts a new version of Onyx in the place of the one that runs, `program`. It keeps its name
/// and its permissions, and a symbolic link to it stays a link. The running one goes on with
/// its old content, which is why this is only for systems that allow that.
///
/// # Errors
///
/// Returns the error of the operating system. The old version is then intact.
pub fn replace(program: &AbsPath, new: &Path) -> io::Result<()> {
    let target = program.as_path().canonicalize()?;
    let folder = target.parent().ok_or(ErrorKind::InvalidInput)?;
    let mut copy = tempfile::NamedTempFile::new_in(folder)?;
    io::copy(&mut std::fs::File::open(new)?, &mut copy)?;
    copy.as_file()
        .set_permissions(target.metadata()?.permissions())?;
    copy.as_file().sync_all()?;
    copy.persist(&target)?;
    Ok(())
}

/// Whether [`replace`] may write beside this file.
///
/// # Errors
///
/// Returns why it may not.
pub fn can_replace(program: &AbsPath) -> io::Result<()> {
    let target = program.as_path().canonicalize()?;
    let folder = target.parent().ok_or(ErrorKind::InvalidInput)?;
    tempfile::NamedTempFile::new_in(folder)?;
    Ok(())
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;
    use crate::own_file::save;

    #[test]
    fn a_new_program_can_be_started_like_the_old_one() {
        use std::os::unix::fs::PermissionsExt as _;

        let folder = tempfile::tempdir().unwrap();
        let old = AbsPath::parse(folder.path().join("old")).unwrap();
        save(&old, b"old").unwrap();
        let permissions = std::fs::Permissions::from_mode(0o750);
        std::fs::File::open(old.as_path())
            .unwrap()
            .set_permissions(permissions)
            .unwrap();
        let link = folder.path().join("link");
        std::os::unix::fs::symlink(old.as_path(), &link).unwrap();
        let new = AbsPath::parse(folder.path().join("new")).unwrap();
        save(&new, b"new").unwrap();

        let link = AbsPath::parse(&link).unwrap();
        can_replace(&link).unwrap();
        replace(&link, new.as_path()).unwrap();
        assert!(link.as_path().is_symlink());
        assert_eq!(std::fs::read_to_string(old.as_path()).unwrap(), "new");
        let mode = old.as_path().metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o750);
        assert!(replace(&link, &folder.path().join("nothing")).is_err());
        assert_eq!(std::fs::read_to_string(old.as_path()).unwrap(), "new");
    }
}
