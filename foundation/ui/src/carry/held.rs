//! [`Held`]: files being carried, wherever they come from, and [`FileDrop`],
//! what is left of them when they are dropped.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::{ExternalPaths, Modifiers};
use onyx_core::{AbsPath, NonEmpty};

use super::CarriedFiles;

/// What the user wants to happen to dropped files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    /// Nothing special: moved if they stay on their drive, else copied.
    Usual,
    /// A key asks for copies.
    Copy,
    /// A key asks to move them.
    Move,
}

impl Wish {
    /// Reads the keys that are held, by the habits of the system.
    #[must_use]
    pub const fn held(keys: Modifiers) -> Self {
        let (copy, move_) = if cfg!(target_os = "macos") {
            (keys.alt, keys.platform)
        } else {
            (keys.control, keys.shift)
        };
        if copy {
            Self::Copy
        } else if move_ {
            Self::Move
        } else {
            Self::Usual
        }
    }
}

/// Files that were dropped, ready to become a job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileDrop {
    /// The files and folders.
    pub items: NonEmpty<AbsPath>,
    /// What to do with them.
    pub wish: Wish,
}

/// Files that are being carried. Cheap to clone.
#[derive(Clone, Debug)]
pub enum Held {
    /// From a list in this app.
    Own(CarriedFiles),
    /// From another app.
    Foreign(Rc<[PathBuf]>),
}

impl From<&CarriedFiles> for Held {
    fn from(files: &CarriedFiles) -> Self {
        Self::Own(files.clone())
    }
}

impl From<&ExternalPaths> for Held {
    fn from(files: &ExternalPaths) -> Self {
        Self::Foreign(files.paths().into())
    }
}

impl Held {
    /// The folder they are in. Files that are dragged together lie together, and
    /// where they do not, the job finds out.
    #[must_use]
    pub fn folder(&self) -> Option<&Path> {
        match self {
            Self::Own(files) => files.0.get()?.first().path.as_path().parent(),
            Self::Foreign(files) => files.first()?.parent(),
        }
    }

    fn holds(&self, path: &Path) -> bool {
        match self {
            Self::Own(files) => {
                let files = files.0.get();
                files.is_some_and(|files| files.iter().any(|file| file.path.as_path() == path))
            }
            Self::Foreign(files) => files.iter().any(|file| file == path),
        }
    }

    /// Whether dropping them into a folder would do anything sensible. Asked for
    /// every target in every frame, so it looks at all files only when the target
    /// could be one of them. The job checks again, and properly.
    #[must_use]
    pub fn fits(&self, into: &AbsPath, wish: Wish) -> bool {
        let into = into.as_path();
        let Some(folder) = self.folder() else {
            return false;
        };
        let Ok(way) = into.strip_prefix(folder) else {
            return true;
        };
        match way.components().next() {
            // They are there already. Copies beside them have to be asked for.
            None => matches!(self, Self::Own(_)) && wish == Wish::Copy,
            // No folder goes into itself.
            Some(step) => !self.holds(&folder.join(step)),
        }
    }

    /// Takes them out of the hand.
    #[must_use]
    pub fn dropped(&self, wish: Wish) -> Option<FileDrop> {
        let (items, wish) = match self {
            Self::Own(files) => {
                let paths = files.0.get()?.iter().map(|file| file.path.clone());
                (NonEmpty::from_items(paths), wish)
            }
            // The other app was promised a copy: GPUI offers nothing else on
            // Wayland. Moving would take away files that it still counts on.
            Self::Foreign(files) => {
                let paths = files.iter().filter_map(|path| AbsPath::parse(path).ok());
                (NonEmpty::from_items(paths), Wish::Copy)
            }
        };
        items.map(|items| FileDrop { items, wish })
    }
}

#[cfg(test)]
mod tests {
    use onyx_core::Category;

    use super::*;
    use crate::CarriedFile;

    fn path(name: &str) -> AbsPath {
        AbsPath::parse(std::env::temp_dir().join(name)).unwrap()
    }

    fn own(names: &[&str]) -> Held {
        let files = names.iter().map(|name| CarriedFile {
            path: path(name),
            category: Category::Folder,
        });
        let carried = CarriedFiles::default();
        carried.0.set(NonEmpty::from_items(files).unwrap()).unwrap();
        Held::from(&carried)
    }

    fn foreign(names: &[&str]) -> Held {
        let paths = names.iter().map(|name| path(name).as_path().to_path_buf());
        Held::from(&ExternalPaths(paths.collect()))
    }

    #[test]
    fn files_go_anywhere_but_into_themselves() {
        let held = own(&["home/a", "home/b"]);
        for (into, fits) in [
            ("home/c", true),
            ("home/ab", true),
            ("home/b", false),
            ("home/b/deep", false),
            ("other", true),
        ] {
            assert_eq!(held.fits(&path(into), Wish::Usual), fits, "{into}");
            assert_eq!(held.fits(&path(into), Wish::Copy), fits, "{into}");
        }
    }

    #[test]
    fn beside_themselves_they_are_only_copied() {
        let held = own(&["home/a"]);
        assert!(!held.fits(&path("home"), Wish::Usual));
        assert!(!held.fits(&path("home"), Wish::Move));
        assert!(held.fits(&path("home"), Wish::Copy));
    }

    #[test]
    fn files_of_other_apps_are_copied() {
        let held = foreign(&["home/a"]);
        assert!(!held.fits(&path("home"), Wish::Copy));
        assert!(held.fits(&path("other"), Wish::Usual));
        assert_eq!(held.dropped(Wish::Move).unwrap().wish, Wish::Copy);
        assert_eq!(own(&["a"]).dropped(Wish::Move).unwrap().wish, Wish::Move);
    }

    #[test]
    fn an_empty_hand_drops_nothing() {
        let held = Held::from(&CarriedFiles::default());
        assert!(!held.fits(&path("home"), Wish::Copy));
        assert_eq!(held.dropped(Wish::Copy), None);
        assert_eq!(foreign(&[]).dropped(Wish::Copy), None);
    }
}
