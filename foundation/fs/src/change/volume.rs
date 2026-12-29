//! Tells whether something could simply be renamed into a folder.

use std::fs;

use onyx_core::AbsPath;

use super::ChangeError;

/// Whether an item lies on the volume that holds the content of a folder. A link
/// is looked at itself as the item, but followed as the folder, because that is
/// what happens to them when the item is put there.
///
/// This is only good for choosing what to offer. Whether a rename works, the
/// system alone can say.
///
/// # Errors
///
/// Fails when one of the two cannot be looked at.
#[cfg(unix)]
pub fn is_on_volume_of(item: &AbsPath, folder: &AbsPath) -> Result<bool, ChangeError> {
    use std::os::unix::fs::MetadataExt as _;
    let item = fs::symlink_metadata(item.as_path())?.dev();
    Ok(item == fs::metadata(folder.as_path())?.dev())
}

/// Whether an item lies on the volume that holds the content of a folder, as far
/// as the drive letters tell. The standard library hides the number of a volume.
///
/// # Errors
///
/// Fails when one of the two cannot be looked at.
#[cfg(not(unix))]
pub fn is_on_volume_of(item: &AbsPath, folder: &AbsPath) -> Result<bool, ChangeError> {
    fs::symlink_metadata(item.as_path())?;
    // The item may be a link, and only the way to it counts.
    let around = item.parent().unwrap_or_else(|| item.clone());
    let around = fs::canonicalize(around.as_path())?;
    let folder = fs::canonicalize(folder.as_path())?;
    Ok(around.components().next() == folder.components().next())
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    #[test]
    fn a_folder_shares_the_volume_of_what_is_beside_it() {
        let tree = Tree::new(&["a = 1", "folder/"]);
        let path = |name| AbsPath::parse(tree.at(name)).unwrap();
        assert!(is_on_volume_of(&path("a"), &path("folder")).unwrap());
        assert!(is_on_volume_of(&path("gone"), &path("folder")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_a_folder_counts_as_that_folder() {
        let Some(other) = Tree::on_another_volume() else {
            return;
        };
        let tree = Tree::new(&["a = 1"]);
        tree.link("there", other.path().as_path().to_str().unwrap());
        let path = |name| AbsPath::parse(tree.at(name)).unwrap();
        assert!(!is_on_volume_of(&path("a"), &path("there")).unwrap());
        // The link itself is here.
        assert!(is_on_volume_of(&path("there"), &tree.path()).unwrap());
    }
}
