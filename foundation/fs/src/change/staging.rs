//! [`Staging`]: a folder in which files can be finished before they are seen.
//!
//! Whoever writes straight to the place of the user leaves half a file there when the
//! drive is full or it is stopped. From here only what is complete gets its name.

use onyx_core::AbsPath;

use super::{
    ChangeError, Copying, Stamp, copy_file, copy_link, create_folder, remove_empty_folder, rename,
};

/// A folder of our own, which is gone with everything in it when this is dropped.
#[derive(Debug)]
pub struct Staging {
    path: AbsPath,
    _folder: tempfile::TempDir,
}

impl Staging {
    /// Makes one in a folder, under a hidden name. It should be on the volume where the
    /// files go, or they have to be copied. Nobody else may look into it.
    ///
    /// # Errors
    ///
    /// Fails when the system refuses.
    pub fn inside(folder: &AbsPath) -> Result<Self, ChangeError> {
        let made = tempfile::Builder::new()
            .prefix(".onyx-")
            .tempdir_in(folder.as_path())?;
        let path = AbsPath::parse(made.path()).map_err(|_| ChangeError::Missing)?;
        Ok(Self {
            path,
            _folder: made,
        })
    }

    /// Where to write.
    #[must_use]
    pub const fn path(&self) -> &AbsPath {
        &self.path
    }

    /// Gives a finished file its place `to`, which must be free. It lies in here as `to`
    /// lies in `root`. Folders below `root` are made where they are missing.
    ///
    /// # Errors
    ///
    /// Fails when the name is taken, when something other than a folder is on the way
    /// there, even a link to one, or when the system refuses. Nothing is left there then.
    pub fn hand_over(&self, root: &AbsPath, to: &AbsPath) -> Result<(), ChangeError> {
        let from = to.moved_along(root, &self.path);
        let from = from.ok_or(ChangeError::Missing)?;
        // Without the file there is no reason to make folders.
        Stamp::of(&from)?;
        let mut made = Vec::new();
        let result = make_way(root, to, &mut made).and_then(|()| place(&from, to));
        if result.is_err() {
            for folder in made.iter().rev() {
                // Fails if somebody has used it by now, and then it stays.
                let _ = remove_empty_folder(folder);
            }
        }
        result
    }
}

/// Folders that lock out their owner would stay, with all that is in them.
#[cfg(unix)]
impl Drop for Staging {
    fn drop(&mut self) {
        unlock(self.path.as_path());
    }
}

/// Lets the owner into a folder and all those in it. Links are not followed.
#[cfg(unix)]
#[allow(
    clippy::disallowed_methods,
    reason = "only for folders that are about to go"
)]
fn unlock(folder: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt as _;

    let mut pending = vec![folder.to_owned()];
    while let Some(folder) = pending.pop() {
        // Whatever fails here shows as a folder that stays, and loses nothing.
        let Ok(metadata) = folder.symlink_metadata() else {
            continue;
        };
        let mode = metadata.permissions().mode();
        if mode & 0o700 != 0o700 {
            let open = std::fs::Permissions::from_mode(mode | 0o700);
            let _ = std::fs::set_permissions(&folder, open);
        }
        let inside = std::fs::read_dir(&folder).into_iter().flatten().flatten();
        let folders = inside.filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()));
        pending.extend(folders.map(|entry| entry.path()));
    }
}

/// Makes the folders around `to`, from the top.
fn make_way(root: &AbsPath, to: &AbsPath, made: &mut Vec<AbsPath>) -> Result<(), ChangeError> {
    let above = std::iter::successors(to.parent(), AbsPath::parent);
    let mut folders: Vec<_> = above.take_while(|folder| folder.is_below(root)).collect();
    folders.reverse();
    for folder in folders {
        match Stamp::of(&folder) {
            Ok(stamp) if stamp.is_folder() => {}
            // Behind a link the file would land somewhere else.
            Ok(_) => return Err(ChangeError::Exists),
            Err(ChangeError::Missing) => {
                create_folder(&folder)?;
                made.push(folder);
            }
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn place(from: &AbsPath, to: &AbsPath) -> Result<(), ChangeError> {
    match rename(from, to) {
        Err(ChangeError::OtherVolume) => {}
        result => return result,
    }
    let is_link = from.as_path().is_symlink();
    let copied = if is_link {
        copy_link(from, to)
    } else {
        copy_file(from, to, Copying::ToKeep, &mut |_| {
            std::ops::ControlFlow::Continue(())
        })
    };
    copied.map(drop)
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    /// Puts one file, `in/deep/a`, into a new staging folder.
    #[allow(clippy::disallowed_methods, reason = "plays the other program")]
    fn staging(folder: &AbsPath) -> Staging {
        let staging = Staging::inside(folder).unwrap();
        let deep = staging.path().as_path().join("in/deep");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(deep.join("a"), "1").unwrap();
        staging
    }

    fn hand_over(staging: &Staging, tree: &Tree, name: &str) -> Result<(), ChangeError> {
        let to = AbsPath::parse(tree.at("root").join(name)).unwrap();
        staging.hand_over(&AbsPath::parse(tree.at("root")).unwrap(), &to)
    }

    #[test]
    fn a_file_gets_its_place_and_the_rest_is_gone() {
        let tree = Tree::new(&["own/", "root/"]);
        let staging = staging(&AbsPath::parse(tree.at("own")).unwrap());
        hand_over(&staging, &tree, "in/deep/a").unwrap();
        let missing = hand_over(&staging, &tree, "other/b");
        assert!(matches!(missing, Err(ChangeError::Missing)), "{missing:?}");
        drop(staging);
        let wanted = ["own/", "root/", "root/in/", "root/in/deep/"];
        let mut wanted: Vec<_> = wanted.map(ToOwned::to_owned).into();
        wanted.push("root/in/deep/a = 1".into());
        assert_eq!(tree.list(), wanted);
    }

    #[test]
    fn what_is_in_the_way_stays() {
        for around in [
            &[
                "own/",
                "root/",
                "root/in/",
                "root/in/deep/",
                "root/in/deep/a = 2",
            ][..],
            &["own/", "root/", "root/in/", "root/in/deep = 2"],
            &["own/", "root/", "root/in = 2"],
        ] {
            let tree = Tree::new(around);
            let before = tree.list();
            let staging = staging(&AbsPath::parse(tree.at("own")).unwrap());
            let result = hand_over(&staging, &tree, "in/deep/a");
            assert!(matches!(result, Err(ChangeError::Exists)), "{result:?}");
            drop(staging);
            assert_eq!(tree.list(), before);
        }
    }

    #[cfg(unix)]
    #[test]
    fn nothing_goes_through_a_link() {
        let tree = Tree::new(&["own/", "root/", "elsewhere/"]);
        tree.link("root/in", "../elsewhere");
        let before = tree.list();
        let staging = staging(&AbsPath::parse(tree.at("own")).unwrap());
        let result = hand_over(&staging, &tree, "in/deep/a");
        assert!(matches!(result, Err(ChangeError::Exists)), "{result:?}");
        drop(staging);
        assert_eq!(tree.list(), before);
    }

    #[cfg(unix)]
    #[test]
    fn locked_folders_do_not_stay() {
        let tree = Tree::new(&["own/", "elsewhere/"]);
        tree.chmod("elsewhere", 0o500);
        let staging = staging(&AbsPath::parse(tree.at("own")).unwrap());
        let name = staging.path().name().unwrap();
        let inside = format!("own/{}/in", name.display());
        tree.link(&format!("{inside}/link"), "../../../elsewhere");
        tree.chmod(&format!("{inside}/deep"), 0);
        tree.chmod(&inside, 0o500);
        drop(staging);
        assert_eq!(tree.list(), ["elsewhere/", "own/"]);
        // What a link leads to is not ours.
        let metadata = std::fs::metadata(tree.at("elsewhere")).unwrap();
        assert!(metadata.permissions().readonly());
    }

    #[test]
    fn another_volume_gets_a_copy() {
        let Some(other) = Tree::on_another_volume() else {
            return;
        };
        let tree = Tree::new(&["root/"]);
        let staging = staging(&other.path());
        hand_over(&staging, &tree, "in/deep/a").unwrap();
        assert!(tree.list().contains(&"root/in/deep/a = 1".to_owned()));
    }
}
