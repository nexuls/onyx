//! [`Vantage`]: how a repository lies on the paths that the user sees.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use onyx_core::{AbsPath, MarkedPaths, Marks};

use crate::{RepoPath, Repository};

/// A folder on screen, and the same folder in its repository.
///
/// Git resolves links, so it calls a folder that was reached through one by another
/// path. Finding out blocks, and so it is done once, and not for each mark.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vantage {
    /// As near to the top folder as no link is in the way, so that this also holds for
    /// the folders around the one it was found from.
    folder: AbsPath,
    below: PathBuf,
}

impl Vantage {
    /// Compares a folder on screen with its repository. `None` if it is not in there,
    /// or not any more. Blocks.
    #[must_use]
    pub fn find(folder: &AbsPath, repository: &Repository) -> Option<Self> {
        // Both, since systems differ in how they write a resolved path.
        let root = repository.root().as_path().canonicalize().ok()?;
        let real = folder.as_path().canonicalize().ok()?;
        let mut below = real.strip_prefix(&root).ok()?.to_path_buf();
        let mut folder = folder.clone();
        while !below.as_os_str().is_empty()
            && let Some(parent) = folder.parent()
            && let Ok(real) = parent.as_path().canonicalize()
            && below
                .parent()
                .is_some_and(|below| real == inside(&root, below))
        {
            folder = parent;
            below.pop();
        }
        Some(Self { folder, below })
    }

    /// Whether something on screen is seen from here, so that what is known about the
    /// repository says something about it.
    #[must_use]
    pub fn has(&self, path: &AbsPath) -> bool {
        *path == self.folder || path.is_below(&self.folder)
    }

    /// Where something on screen is in the repository. `None` for its top folder, and for
    /// what is not seen from here.
    #[must_use]
    pub fn path_of(&self, path: &AbsPath) -> Option<RepoPath> {
        let rest = path.as_path().strip_prefix(self.folder.as_path()).ok()?;
        RepoPath::inside(&self.below.join(rest))
    }

    /// The marks of the repository, for the paths on screen.
    #[must_use]
    pub fn marks(&self, paths: &Arc<MarkedPaths>) -> Marks {
        Marks::new(Arc::clone(paths), self.folder.clone(), self.below.clone())
    }
}

/// `join` would add a separator for the top folder itself.
fn inside(root: &Path, below: &Path) -> PathBuf {
    root.components().chain(below.components()).collect()
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use onyx_jobs::Control;
    use onyx_testkit::{Repo, Tree};

    use super::*;
    use crate::Git;

    #[test]
    fn a_folder_is_brought_together_with_its_repository() {
        let repo = Repo::new();
        repo.write("a/b/c", "");
        let git = Git::find().unwrap().with_users_settings(repo.settings());
        let found = Repository::around(&repo.path(), &git, &Control::default());
        let repository = found.unwrap().unwrap();
        let elsewhere = Tree::new(&["b/"]);
        elsewhere.link("top", repo.path().as_path().to_str().unwrap());
        elsewhere.link("deep", repo.at("a/b").to_str().unwrap());
        elsewhere.link("b/b", repo.at("a/b").to_str().unwrap());

        let path = |path| AbsPath::parse(path).unwrap();
        for (seen, folder, below) in [
            (repo.at(""), repo.at(""), ""),
            (repo.at("a/b"), repo.at(""), ""),
            (elsewhere.at("top/a"), elsewhere.at("top"), ""),
            (elsewhere.at("deep"), elsewhere.at("deep"), "a/b"),
            // The folder around it has the right name, but is another one.
            (elsewhere.at("b/b"), elsewhere.at("b/b"), "a/b"),
        ] {
            let wanted = Vantage {
                folder: path(folder),
                below: below.into(),
            };
            let found = Vantage::find(&path(seen.clone()), &repository);
            assert_eq!(found, Some(wanted), "{seen:?}");
        }
        assert_eq!(Vantage::find(&elsewhere.path(), &repository), None);

        let deep = Vantage::find(&path(elsewhere.at("deep")), &repository).unwrap();
        let seen = |place| deep.path_of(&path(elsewhere.at(place)));
        assert_eq!(seen("deep/c"), RepoPath::parse("a/b/c").ok());
        assert_eq!(seen("deep"), RepoPath::parse("a/b").ok());
        assert_eq!(seen("b"), None);
        let top = Vantage::find(&repo.path(), &repository).unwrap();
        assert_eq!(top.path_of(&repo.path()), None);
    }
}
