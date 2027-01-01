//! Adds up what is in folders (BRW-13).
//!
//! Links are counted but not followed, and a drive that is mounted inside is passed over:
//! emptying the folder would not free its room. A file with several names is counted once.

use std::collections::HashSet;
use std::fs::{self, Metadata};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use onyx_core::{AbsPath, ByteSize};

use crate::details::on_disk;

/// How often `each` hears of the sum so far.
const TELL_EVERY: u64 = 512;

/// What a walk through folders found.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Measured {
    /// Files, links and rarer things.
    pub files: u64,
    /// Folders, without those the walk began with.
    pub folders: u64,
    /// The length of all content.
    pub size: ByteSize,
    /// How much room it takes. `None` if the system does not say.
    pub on_disk: Option<ByteSize>,
    /// Folders and files that could not be read, so the sums are too small.
    pub unreadable: u64,
    /// Folders on another drive, which were passed over.
    pub elsewhere: u64,
}

/// Adds up these items with everything in them. `each` hears of the sum now and then, and
/// may end the walk. `None` if it did.
pub fn measure<'a>(
    items: impl IntoIterator<Item = &'a AbsPath>,
    mut each: impl FnMut(&Measured) -> ControlFlow<()>,
) -> Option<Measured> {
    let mut walk = Walk::default();
    for item in items {
        let path = item.as_path();
        let Ok(metadata) = fs::symlink_metadata(path) else {
            walk.sum.unreadable += 1;
            continue;
        };
        let volume = volume_of(&metadata);
        if !metadata.is_dir() {
            walk.add(&metadata);
            continue;
        }
        walk.waiting.push(path.to_path_buf());
        while let Some(folder) = walk.waiting.pop() {
            walk.folder(&folder, volume, &mut each).continue_value()?;
        }
    }
    Some(walk.sum)
}

#[derive(Default)]
struct Walk {
    sum: Measured,
    /// How many entries were seen, to know when to tell.
    seen: u64,
    /// Folders still to be read. A list of our own, because a deep tree would exhaust
    /// the stack.
    waiting: Vec<PathBuf>,
    /// Files with more than one name.
    known: HashSet<(u64, u64)>,
}

impl Walk {
    fn folder(
        &mut self,
        folder: &Path,
        volume: u64,
        each: &mut impl FnMut(&Measured) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let Ok(list) = fs::read_dir(folder) else {
            self.sum.unreadable += 1;
            return ControlFlow::Continue(());
        };
        for found in list {
            if self.seen.is_multiple_of(TELL_EVERY) {
                each(&self.sum)?;
            }
            self.seen += 1;
            // Does not follow links.
            let Ok((path, metadata)) =
                found.and_then(|found| Ok((found.path(), found.metadata()?)))
            else {
                self.sum.unreadable += 1;
                continue;
            };
            if !metadata.is_dir() {
                self.add(&metadata);
            } else if volume_of(&metadata) == volume {
                self.sum.folders += 1;
                self.room(&metadata);
                self.waiting.push(path);
            } else {
                self.sum.elsewhere += 1;
            }
        }
        ControlFlow::Continue(())
    }

    fn add(&mut self, metadata: &Metadata) {
        self.sum.files += 1;
        if let Some(identity) = shared_identity(metadata)
            && !self.known.insert(identity)
        {
            return;
        }
        if metadata.is_file() {
            self.sum.size = plus(self.sum.size, ByteSize::new(metadata.len()));
        }
        self.room(metadata);
    }

    fn room(&mut self, metadata: &Metadata) {
        if let Some(more) = on_disk(metadata) {
            let sum = self.sum.on_disk.unwrap_or_default();
            self.sum.on_disk = Some(plus(sum, more));
        }
    }
}

const fn plus(one: ByteSize, other: ByteSize) -> ByteSize {
    ByteSize::new(one.bytes().saturating_add(other.bytes()))
}

#[cfg(unix)]
pub(crate) fn volume_of(metadata: &Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt as _;
    metadata.dev()
}

/// The standard library hides it. Mounted drives appear as links there, and links are
/// not followed.
#[cfg(not(unix))]
pub(crate) const fn volume_of(_: &Metadata) -> u64 {
    0
}

/// What a file with several names has in common under all of them.
#[cfg(unix)]
pub(crate) fn shared_identity(metadata: &Metadata) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt as _;
    (metadata.nlink() > 1).then(|| (metadata.dev(), metadata.ino()))
}

#[cfg(not(unix))]
pub(crate) const fn shared_identity(_: &Metadata) -> Option<(u64, u64)> {
    None
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    fn all(items: &[AbsPath]) -> Measured {
        measure(items, |_| ControlFlow::Continue(())).unwrap()
    }

    #[test]
    fn everything_inside_is_added_up() {
        let tree = Tree::new(&["a/b/c = 123", "a/d = 12", "a/e/", "other = 1234"]);
        let at = |name| AbsPath::parse(tree.at(name)).unwrap();
        let sum = all(&[at("a"), at("other"), at("gone")]);
        assert_eq!((sum.files, sum.folders, sum.unreadable), (3, 2, 1));
        assert_eq!(sum.size, ByteSize::new(9));
    }

    #[cfg(unix)]
    #[test]
    fn links_and_second_names_add_nothing() {
        let tree = Tree::new(&["a/big = 12345", "outside/more = 123"]);
        tree.link("a/link", "../outside");
        tree.link("a/up", "..");
        rustix::fs::link(tree.at("a/big"), tree.at("a/again")).unwrap();
        let sum = all(&[AbsPath::parse(tree.at("a")).unwrap()]);
        assert_eq!((sum.files, sum.folders), (4, 0));
        assert_eq!(sum.size, ByteSize::new(5));
    }

    #[cfg(unix)]
    #[test]
    fn what_cannot_be_read_is_told() {
        if rustix::process::geteuid().is_root() {
            return;
        }
        let tree = Tree::new(&["a/closed/x = 1", "a/b = 1"]);
        tree.chmod("a/closed", 0);
        let sum = all(&[AbsPath::parse(tree.at("a")).unwrap()]);
        tree.chmod("a/closed", 0o700);
        assert_eq!((sum.unreadable, sum.files, sum.folders), (1, 1, 1));
    }

    #[test]
    fn it_can_be_stopped() {
        let tree = Tree::new(&["a/b = 1"]);
        assert_eq!(measure(&[tree.path()], |_| ControlFlow::Break(())), None);
    }
}
