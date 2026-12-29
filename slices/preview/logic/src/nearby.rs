//! [`Nearby`]: a file in its folder, with the pictures before and after it.
//!
//! They are in the order of their names, as in a folder that nobody has sorted. A tab may
//! come back at the next start, long after the folder that it was opened from.

use std::ops::ControlFlow;
use std::time::SystemTime;

use onyx_core::{AbsPath, ByteSize, Category, EntryName, NameKey};
use onyx_fs::{read_entry, read_folder};

/// The next one, or the one before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Towards the end of the folder.
    On,
    /// Towards its beginning.
    Back,
}

/// What was found the last time somebody looked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Nearby {
    /// `None` if the file is gone.
    state: Option<State>,
    pictures: Vec<(NameKey, EntryName)>,
}

/// Differs when the content of a file does.
type State = (Option<ByteSize>, Option<SystemTime>);

impl Nearby {
    /// Looks at the folder around a file. Blocks.
    #[must_use]
    pub fn read(file: &AbsPath) -> Self {
        let (Some(folder), Some(name)) = (file.parent(), file.name()) else {
            return Self::default();
        };
        let own = read_entry(&folder, &name);
        // Whoever looks at a hidden one wants to see those as well.
        let with_hidden = own.as_ref().is_some_and(|entry| entry.hidden);
        let mut pictures = Vec::new();
        let read = read_folder(&folder, |entry| {
            let is_picture = entry.category == Category::Image && !entry.kind.opens_as_folder();
            // The file itself is one, whatever its name says.
            if entry.name == name || is_picture && (with_hidden || !entry.hidden) {
                pictures.push(keyed(entry.name));
            }
            ControlFlow::Continue(())
        });
        if let Err(error) = read {
            log::info!("there are no pictures beside this one: {error}");
        }
        pictures.sort_unstable();
        Self {
            state: own.map(|entry| (entry.kind.size(), entry.modified)),
            pictures,
        }
    }

    /// Whether the file is the same as at another time. Others may have come or gone.
    #[must_use]
    pub fn has_same_file(&self, other: &Self) -> bool {
        self.state == other.state
    }

    /// The number of a file, counted from 1, and how many there are.
    #[must_use]
    pub fn position(&self, file: &AbsPath) -> Option<(usize, usize)> {
        let position = self.locate(file)?.ok()?;
        Some((position + 1, self.pictures.len()))
    }

    /// The picture next to a file, which may be gone itself. `None` at the ends.
    #[must_use]
    pub fn beside(&self, file: &AbsPath, way: Way) -> Option<AbsPath> {
        let place = self.locate(file)?;
        let next = match (way, place) {
            (Way::On, Ok(own)) => own + 1,
            (Way::On, Err(gap)) => gap,
            (Way::Back, Ok(place) | Err(place)) => place.checked_sub(1)?,
        };
        let (_, name) = self.pictures.get(next)?;
        Some(file.parent()?.join(name))
    }

    fn locate(&self, file: &AbsPath) -> Option<Result<usize, usize>> {
        Some(self.pictures.binary_search(&keyed(file.name()?)))
    }
}

fn keyed(name: EntryName) -> (NameKey, EntryName) {
    let key = NameKey::new(&name.display().to_string().to_lowercase());
    (key, name)
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    #[test]
    fn pictures_follow_each_other_by_name() {
        let tree = Tree::new(&["a10.png = 1", "a2.png = 1", "a3.txt = 1", "b.png/"]);
        // Windows hides files by a mark, not by their name.
        if !cfg!(windows) {
            tree.write(".c.png", "1");
        }
        let path = |name| AbsPath::parse(tree.at(name)).unwrap();
        let nearby = Nearby::read(&path("a2.png"));
        assert_eq!(nearby.position(&path("a2.png")), Some((1, 2)));
        let beside = |name, way| nearby.beside(&path(name), way);
        assert_eq!(beside("a2.png", Way::On), Some(path("a10.png")));
        assert_eq!(beside("a10.png", Way::On), None);
        assert_eq!(beside("a10.png", Way::Back), Some(path("a2.png")));
        assert_eq!(beside("a2.png", Way::Back), None);
        // One that was deleted has neighbours all the same.
        assert_eq!(beside("a5.png", Way::On), Some(path("a10.png")));
        assert_eq!(beside("a5.png", Way::Back), Some(path("a2.png")));
        // Hidden ones, and one without an ending, if that is where somebody is.
        if !cfg!(windows) {
            assert_eq!(
                Nearby::read(&path(".c.png")).position(&path(".c.png")),
                Some((1, 3))
            );
        }
        assert_eq!(
            Nearby::read(&path("a3.txt")).position(&path("a3.txt")),
            Some((2, 3))
        );
    }

    #[test]
    fn a_new_state_of_the_file_is_noticed() {
        let tree = Tree::new(&["a.png = 1", "b.png = 1"]);
        let path = AbsPath::parse(tree.at("a.png")).unwrap();
        let before = Nearby::read(&path);
        tree.remove("b.png");
        assert!(Nearby::read(&path).has_same_file(&before));
        tree.write("a.png", "longer");
        assert!(!Nearby::read(&path).has_same_file(&before));
        tree.remove("a.png");
        let gone = Nearby::read(&path);
        assert!(!gone.has_same_file(&before));
        assert_eq!(gone.position(&path), None);
    }
}
