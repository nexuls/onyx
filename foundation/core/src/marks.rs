//! [`Marks`]: what version control says about the files on screen.
//!
//! Lists and trees draw these marks, and neither knows where they come from. A
//! repository names its files from its own top folder, and may be reached through
//! a link, so that the user sees another path. Both are brought together here.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::AbsPath;

/// What happened to a file or folder since the last commit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mark {
    /// Something in this folder has a mark, or is gone.
    Inside,
    /// It is not as it was.
    Changed,
    /// It had another name.
    Renamed,
    /// It will be new in the next commit.
    Added,
    /// It is not under version control.
    New,
    /// Two sides changed it, and somebody has to decide.
    Conflict,
}

impl Mark {
    /// Every mark.
    pub const ALL: [Self; 6] = [
        Self::Inside,
        Self::Changed,
        Self::Renamed,
        Self::Added,
        Self::New,
        Self::Conflict,
    ];
}

/// The marks of a whole repository, by paths below its top folder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MarkedPaths {
    marks: HashMap<PathBuf, Mark>,
    /// Whether any mark is [`Mark::New`], which also counts for what is inside.
    has_new: bool,
}

impl MarkedPaths {
    /// Collects what changed, by relative paths. `None` stands for something that is
    /// gone, which only the folders around it can show.
    #[must_use]
    pub fn new<'a>(changes: impl IntoIterator<Item = (&'a Path, Option<Mark>)>) -> Self {
        let mut all = Self::default();
        for (path, mark) in changes {
            if let Some(mark) = mark {
                all.has_new |= mark == Mark::New;
                all.marks.insert(path.to_path_buf(), mark);
            }
            for folder in path.ancestors().skip(1) {
                // Ends with the empty path, which is the top folder.
                if folder.as_os_str().is_empty() || all.marks.contains_key(folder) {
                    break;
                }
                all.marks.insert(folder.to_path_buf(), Mark::Inside);
            }
        }
        all
    }

    fn of(&self, path: &Path) -> Option<Mark> {
        if let Some(mark) = self.marks.get(path) {
            return Some(*mark);
        }
        if !self.has_new {
            return None;
        }
        // A new folder is named once, and not with everything in it.
        let mut around = path.ancestors().skip(1);
        let nearest = around.find_map(|folder| self.marks.get(folder));
        nearest.filter(|mark| **mark == Mark::New).copied()
    }
}

/// The marks of a repository as seen from a folder. Cheap to clone.
#[derive(Clone, Debug)]
pub struct Marks {
    paths: Arc<MarkedPaths>,
    folder: AbsPath,
    below: PathBuf,
}

impl Marks {
    /// `folder` is as the user sees it, and `below` is the same folder in the
    /// repository: empty for its top folder.
    #[must_use]
    pub const fn new(paths: Arc<MarkedPaths>, folder: AbsPath, below: PathBuf) -> Self {
        Self {
            paths,
            folder,
            below,
        }
    }

    /// The mark of something on screen. `None` if nothing happened to it, or if it
    /// is not in the repository.
    #[must_use]
    pub fn of(&self, path: &AbsPath) -> Option<Mark> {
        if self.paths.marks.is_empty() {
            return None;
        }
        let rest = path.as_path().strip_prefix(self.folder.as_path()).ok()?;
        if self.below.as_os_str().is_empty() {
            self.paths.of(rest)
        } else {
            self.paths.of(&self.below.join(rest))
        }
    }
}

/// What is shown of a repository beside the files in it. Cheap to clone.
#[derive(Clone, Debug)]
pub struct Versions {
    /// Which files changed.
    pub marks: Marks,
    /// What is checked out, in a few words.
    pub branch: Arc<str>,
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;

    fn marks(folder: &str, below: &str) -> Marks {
        let changes = [
            ("src/deep/a", Some(Mark::Changed)),
            ("src/new", Some(Mark::New)),
            ("module", Some(Mark::Changed)),
            ("gone/b", None),
            // Taken out of version control, but still there.
            ("kept", None),
            ("kept", Some(Mark::New)),
        ];
        let changes = changes.map(|(path, mark)| (Path::new(path), mark));
        let folder = AbsPath::parse(folder).unwrap();
        Marks::new(Arc::new(MarkedPaths::new(changes)), folder, below.into())
    }

    #[track_caller]
    fn check(marks: &Marks, wanted: &[(&str, Option<Mark>)]) {
        for (path, mark) in wanted {
            assert_eq!(marks.of(&AbsPath::parse(path).unwrap()), *mark, "{path}");
        }
    }

    #[test]
    fn folders_show_what_is_inside_and_new_ones_pass_it_on() {
        let wanted = [
            ("/r/src/deep/a", Some(Mark::Changed)),
            ("/r/src/deep", Some(Mark::Inside)),
            ("/r/src", Some(Mark::Inside)),
            ("/r/src/other", None),
            ("/r/src/new/x/y", Some(Mark::New)),
            ("/r/module/x", None),
            ("/r/gone", Some(Mark::Inside)),
            ("/r/gone/b", None),
            ("/r/kept", Some(Mark::New)),
            ("/r", None),
            ("/src", None),
        ];
        check(&marks("/r", ""), &wanted);
    }

    #[test]
    fn a_link_into_the_repository_shows_the_same_marks() {
        let wanted = [
            ("/home/link/a", Some(Mark::Changed)),
            ("/home/link", Some(Mark::Inside)),
            ("/r/src/deep/a", None),
        ];
        check(&marks("/home/link", "src/deep"), &wanted);
    }

    #[test]
    fn the_order_of_the_changes_does_not_matter() {
        let one = [
            (Path::new("a"), Some(Mark::Changed)),
            (Path::new("a/b"), Some(Mark::New)),
        ];
        let mut other = one;
        other.reverse();
        assert_eq!(MarkedPaths::new(one), MarkedPaths::new(other));
    }
}
