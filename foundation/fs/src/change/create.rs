//! Makes new, empty things.

#![allow(
    clippy::disallowed_methods,
    reason = "both calls fail when the name is taken"
)]

use std::fs;

use onyx_core::AbsPath;

use super::ChangeError;

/// Makes an empty folder. The folder around it must exist.
///
/// # Errors
///
/// Fails when the name is taken, or the system refuses.
pub fn create_folder(path: &AbsPath) -> Result<(), ChangeError> {
    Ok(fs::create_dir(path.as_path())?)
}

/// Makes an empty file.
///
/// # Errors
///
/// Fails when the name is taken, or the system refuses.
pub fn create_file(path: &AbsPath) -> Result<(), ChangeError> {
    take_name(path)
}

/// Makes an empty file, which takes a name that is free.
pub(super) fn take_name(path: &AbsPath) -> Result<(), ChangeError> {
    match fs::File::create_new(path.as_path()).map_err(ChangeError::from) {
        // Windows says this where a folder has the name. Nothing was made, so this look
        // only finds the right words.
        Err(ChangeError::Denied) if cfg!(windows) && path.as_path().symlink_metadata().is_ok() => {
            Err(ChangeError::Exists)
        }
        result => result.map(drop),
    }
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    #[test]
    fn a_taken_name_is_left_alone() {
        let tree = Tree::new(&["file = text", "folder/", "folder/a = 1"]);
        for name in ["file", "folder"] {
            let path = AbsPath::parse(tree.at(name)).unwrap();
            assert!(matches!(create_folder(&path), Err(ChangeError::Exists)));
            assert!(matches!(create_file(&path), Err(ChangeError::Exists)));
        }
        assert_eq!(fs::read_to_string(tree.at("file")).unwrap(), "text");
        assert!(tree.at("folder/a").exists());
    }
}
