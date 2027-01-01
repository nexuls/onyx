//! [`UsageTree`]: a folder with all that is in it, and the room that each part takes.
//!
//! A drive holds millions of files. All nodes are in one list, where the children of a folder
//! lie next to each other, and small files are only counted ([`NodeKind::Rest`]): nobody
//! looks for room in them one by one.

use std::time::SystemTime;

use onyx_core::{AbsPath, ByteSize, Category, EntryName};
use onyx_fs::category_by_name;

mod growing;
pub(crate) use growing::{Growing, Seed};

/// A node of one [`UsageTree`]. It means nothing in another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(u32);

impl NodeId {
    /// Another one for each node of a tree.
    #[must_use]
    pub const fn number(self) -> usize {
        self.index()
    }

    const fn index(self) -> usize {
        self.0 as usize
    }
}

/// How much of a folder was counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// All of it, except for what its own folders say.
    Whole,
    /// It could not be read, or only a part of it.
    Unreadable,
    /// It is on another drive, or can be seen at another place too. It was not entered.
    Elsewhere,
}

/// What a node stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    /// A folder.
    Folder(Reach),
    /// One file.
    File,
    /// The small files of a folder together.
    Rest {
        /// How many there are.
        files: u64,
    },
}

/// A part of the tree.
#[derive(Clone, Debug)]
pub struct Node {
    /// What it is called. Only the small files together have no name, and the root of a drive.
    pub name: Option<EntryName>,
    /// What it is.
    pub kind: NodeKind,
    /// The room that it takes with all that is in it.
    pub size: ByteSize,
    /// How many files and folders are in it, at all levels.
    pub items: u64,
    /// The latest change in it.
    pub modified: Option<SystemTime>,
    /// The folder that it is in.
    pub parent: Option<NodeId>,
    first: u32,
    count: u32,
}

impl Node {
    /// Which icon fits.
    #[must_use]
    pub fn category(&self) -> Category {
        match (self.kind, &self.name) {
            (NodeKind::Folder(_), _) => Category::Folder,
            (NodeKind::File, Some(name)) => category_by_name(name),
            (NodeKind::File | NodeKind::Rest { .. }, _) => Category::Other,
        }
    }
}

/// A folder that was analysed.
#[derive(Debug)]
pub struct UsageTree {
    folder: AbsPath,
    nodes: Vec<Node>,
    /// The nodes, with those of one folder sorted by size.
    order: Vec<NodeId>,
    missed: u64,
    elsewhere: u64,
}

impl UsageTree {
    /// The folder itself.
    pub const ROOT: NodeId = NodeId(0);

    /// The folder that was analysed.
    #[must_use]
    pub const fn folder(&self) -> &AbsPath {
        &self.folder
    }

    /// One part.
    #[must_use]
    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.index()]
    }

    /// What is in a folder, the largest first. Nothing for files.
    #[must_use]
    pub fn children(&self, id: NodeId) -> &[NodeId] {
        let node = self.node(id);
        let first = node.first as usize;
        &self.order[first..first + node.count as usize]
    }

    /// Where a part is. The small files together have the path of their folder.
    #[must_use]
    pub fn path(&self, id: NodeId) -> AbsPath {
        let node = self.node(id);
        match (node.parent, &node.name) {
            (Some(parent), Some(name)) => self.path(parent).join(name),
            (Some(parent), None) => self.path(parent),
            (None, _) => self.folder.clone(),
        }
    }

    /// The folders around a part, from the nearest one.
    pub fn around(&self, id: NodeId) -> impl Iterator<Item = NodeId> {
        std::iter::successors(self.node(id).parent, |id| self.node(*id).parent)
    }

    /// The nearest folder: the node itself, or the one that the file is in.
    #[must_use]
    pub fn folder_of(&self, id: NodeId) -> NodeId {
        let node = self.node(id);
        match node.kind {
            NodeKind::Folder(_) => id,
            NodeKind::File | NodeKind::Rest { .. } => node.parent.unwrap_or(Self::ROOT),
        }
    }

    /// Which share of `of` a part takes, from 0 to 1.
    #[must_use]
    pub fn share(&self, id: NodeId, of: NodeId) -> f64 {
        share(self.node(id).size, self.node(of).size)
    }

    /// How many folders and files could not be read. Their size is missing in the sums.
    #[must_use]
    pub const fn missed(&self) -> u64 {
        self.missed
    }

    /// How many folders were left out since they are on other drives.
    #[must_use]
    pub const fn elsewhere(&self) -> u64 {
        self.elsewhere
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a share needs no more than a few digits"
)]
fn share(part: ByteSize, whole: ByteSize) -> f64 {
    if whole == ByteSize::default() {
        return 0.0;
    }
    part.bytes() as f64 / whole.bytes() as f64
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Folders end in `/`. Each line is a path and a size in megabytes.
    pub(crate) fn sample(lines: &[(&str, u64)]) -> UsageTree {
        let root = AbsPath::parse(std::env::temp_dir()).unwrap();
        let mut growing = Growing::new(root, ByteSize::default(), None);
        grow(&mut growing, UsageTree::ROOT, lines);
        growing.finish()
    }

    fn grow(growing: &mut Growing, into: NodeId, lines: &[(&str, u64)]) {
        let here = lines
            .iter()
            .filter(|(path, _)| !path.trim_end_matches('/').contains('/'));
        let here: Vec<_> = here.collect();
        let seeds = here.iter().map(|(path, size)| Seed {
            name: EntryName::parse(path.trim_end_matches('/')).unwrap(),
            size: ByteSize::new(size * 1_000_000),
            modified: None,
            folder: path.ends_with('/').then_some(Reach::Whole),
        });
        let added = growing.add(into, seeds.collect());
        for (path, id) in here.iter().zip(added) {
            let below = lines
                .iter()
                .filter_map(|(line, size)| Some((line.strip_prefix(path.0)?, *size)))
                .filter(|(line, _)| path.0.ends_with('/') && !line.is_empty());
            grow(growing, id, &below.collect::<Vec<_>>());
        }
    }

    /// Finds a node by its path in the sample.
    pub(crate) fn find(tree: &UsageTree, path: &str) -> NodeId {
        let named = |id: &NodeId, part: &str| {
            let name = tree.node(*id).name.as_ref();
            name.is_some_and(|name| name.as_os_str() == part)
        };
        path.split('/').fold(UsageTree::ROOT, |at, part| {
            let mut children = tree.children(at).iter();
            *children.find(|id| named(id, part)).unwrap()
        })
    }

    #[test]
    fn sizes_add_up_and_the_largest_comes_first() {
        let tree = sample(&[("a/", 0), ("a/x", 3), ("a/y", 4), ("b", 5), ("c/", 1)]);
        let root = tree.node(UsageTree::ROOT);
        assert_eq!(root.size, ByteSize::new(13_000_000));
        assert_eq!(root.items, 5);
        let sizes = tree.children(UsageTree::ROOT).iter();
        let sizes: Vec<_> = sizes.map(|id| tree.node(*id).size.bytes()).collect();
        assert_eq!(sizes, [7_000_000, 5_000_000, 1_000_000]);
        let y = find(&tree, "a/y");
        assert!(tree.path(y).as_path().ends_with("a/y"));
        assert_eq!(tree.folder_of(y), find(&tree, "a"));
        assert!((tree.share(y, find(&tree, "a")) - 4.0 / 7.0).abs() < 1e-9);
    }
}
