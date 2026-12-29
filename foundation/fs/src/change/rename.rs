//! Gives something another name or folder on the same volume.

#![allow(
    clippy::disallowed_methods,
    reason = "this module is the safe way to do this"
)]

use std::fs;

use onyx_core::AbsPath;

use super::create::take_name;
use super::{ChangeError, Stamp};

/// Renames or moves, but only to a name that is free.
///
/// Changing only the case of a name works, also where the volume treats both
/// names as the same.
///
/// # Errors
///
/// Fails when the name is taken, when the target is on another volume, or when
/// the system refuses. Nothing has moved then.
pub fn rename(from: &AbsPath, to: &AbsPath) -> Result<(), ChangeError> {
    match exclusive(from, to) {
        Err(ChangeError::Exists) if differs_only_in_case(from, to) => {
            Ok(fs::rename(from.as_path(), to.as_path())?)
        }
        result => result,
    }
}

#[cfg(any(target_os = "linux", target_vendor = "apple"))]
fn exclusive(from: &AbsPath, to: &AbsPath) -> Result<(), ChangeError> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    use rustix::io::Errno;

    let flags = RenameFlags::NOREPLACE;
    match renameat_with(CWD, from.as_path(), CWD, to.as_path(), flags) {
        // The volume cannot do it, as with exFAT and some network drives.
        Err(Errno::INVAL | Errno::NOSYS | Errno::NOTSUP) => reserved(from, to),
        result => Ok(result?),
    }
}

#[cfg(not(any(target_os = "linux", target_vendor = "apple")))]
fn exclusive(from: &AbsPath, to: &AbsPath) -> Result<(), ChangeError> {
    reserved(from, to)
}

/// First takes the name with an empty file, which only works if it is free, and
/// then replaces that file.
fn reserved(from: &AbsPath, to: &AbsPath) -> Result<(), ChangeError> {
    let (source, target) = (from.as_path(), to.as_path());
    if fs::symlink_metadata(source)?.is_dir() {
        // A folder cannot replace a file. If another program makes something
        // right after this check, the system replaces it only if it is an empty
        // folder, and then nothing is lost.
        return match fs::symlink_metadata(target) {
            Ok(_) => Err(ChangeError::Exists),
            Err(_) => Ok(fs::rename(source, target)?),
        };
    }
    take_name(to)?;
    let mine = Stamp::of(to)?;
    fs::rename(source, target).map_err(|error| {
        // Taken back only while nobody has written to it.
        if Stamp::of(to).is_ok_and(|now| now.is_unchanged(&mine)) {
            let _ = fs::remove_file(target);
        }
        error.into()
    })
}

/// Whether both names lead to the same entry because the volume ignores case.
fn differs_only_in_case(from: &AbsPath, to: &AbsPath) -> bool {
    let (Some(old), Some(new)) = (from.name(), to.name()) else {
        return false;
    };
    let fold = |name: &onyx_core::EntryName| name.as_os_str().to_string_lossy().to_lowercase();
    if old == new || fold(&old) != fold(&new) || from.parent() != to.parent() {
        return false;
    }
    let same = matches!((Stamp::of(from), Stamp::of(to)), (Ok(a), Ok(b)) if a == b);
    // Two names for one file are possible where case matters. The list of the
    // folder then has both.
    let listed = to.as_path().parent().and_then(|folder| {
        let mut names = fs::read_dir(folder).ok()?.flatten();
        Some(names.any(|entry| entry.file_name() == new.as_os_str()))
    });
    same && listed == Some(false)
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    type Rename = fn(&AbsPath, &AbsPath) -> Result<(), ChangeError>;

    #[test]
    fn nothing_is_ever_replaced() {
        // The second way is for volumes that cannot do the first.
        for rename in [rename as Rename, reserved] {
            let tree = Tree::new(&["a = 1", "b = 2", "folder/", "full/", "full/c = 3"]);
            let path = |name: &str| AbsPath::parse(tree.at(name)).unwrap();
            for from in ["a", "full"] {
                for to in ["b", "folder", "full"] {
                    if from != to {
                        let result = rename(&path(from), &path(to));
                        assert!(matches!(result, Err(ChangeError::Exists)), "{from} {to}");
                    }
                }
            }
            assert_eq!(fs::read_to_string(tree.at("b")).unwrap(), "2");
            rename(&path("a"), &path("folder/a")).unwrap();
            rename(&path("full"), &path("folder/full")).unwrap();
            assert_eq!(fs::read_to_string(tree.at("folder/full/c")).unwrap(), "3");
            assert!(!tree.at("a").exists() && !tree.at("full").exists());
        }
    }

    #[test]
    fn a_missing_source_leaves_no_trace() {
        for rename in [rename as Rename, reserved] {
            let tree = Tree::new(&["folder/"]);
            let path = |name: &str| AbsPath::parse(tree.at(name)).unwrap();
            let result = rename(&path("gone"), &path("new"));
            assert!(matches!(result, Err(ChangeError::Missing)));
            assert!(!tree.at("new").exists());
        }
    }

    #[cfg(unix)]
    #[test]
    fn links_are_moved_and_not_followed() {
        for rename in [rename as Rename, reserved] {
            let tree = Tree::new(&["a = 1"]);
            tree.link("link", "a");
            tree.link("broken", "nowhere");
            let path = |name: &str| AbsPath::parse(tree.at(name)).unwrap();
            // A broken link takes a name too.
            let taken = rename(&path("a"), &path("broken"));
            assert!(matches!(taken, Err(ChangeError::Exists)));
            rename(&path("link"), &path("moved")).unwrap();
            assert!(tree.at("moved").is_symlink() && tree.at("a").exists());
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn two_names_of_one_file_are_not_the_same_name() {
        let tree = Tree::new(&["name = 1"]);
        fs::hard_link(tree.at("name"), tree.at("NAME")).unwrap();
        let path = |name: &str| AbsPath::parse(tree.at(name)).unwrap();
        let result = rename(&path("name"), &path("NAME"));
        assert!(matches!(result, Err(ChangeError::Exists)));
    }
}
