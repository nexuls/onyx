//! [`Growing`]: a [`UsageTree`] while it is being built, folder by folder in any order.
//!
//! A folder is always added before what is in it. So one pass from the end to the start is
//! enough to add up all sizes, however deep the tree is.

use std::time::SystemTime;

use onyx_core::{AbsPath, ByteSize, EntryName};

use super::{Node, NodeId, NodeKind, Reach, UsageTree};

/// Files below this size are only counted together.
const SMALL: u64 = 1_000_000;

/// Something found in a folder.
pub(crate) struct Seed {
    pub(crate) name: EntryName,
    pub(crate) size: ByteSize,
    pub(crate) modified: Option<SystemTime>,
    /// For folders, whether they will be entered.
    pub(crate) folder: Option<Reach>,
}

/// See the module's description.
pub(crate) struct Growing {
    folder: AbsPath,
    nodes: Vec<Node>,
    missed: u64,
    elsewhere: u64,
}

impl Growing {
    pub(crate) fn new(folder: AbsPath, size: ByteSize, modified: Option<SystemTime>) -> Self {
        let root = Node {
            name: folder.name(),
            kind: NodeKind::Folder(Reach::Whole),
            size,
            items: 0,
            modified,
            parent: None,
            first: 0,
            count: 0,
        };
        Self {
            folder,
            nodes: vec![root],
            missed: 0,
            elsewhere: 0,
        }
    }

    /// Adds what is in a folder. Only once for each. Returns the nodes of the folders and the
    /// larger files, in the order in which they were given; small files have none.
    pub(crate) fn add(&mut self, parent: NodeId, found: Vec<Seed>) -> Vec<NodeId> {
        let is_small = |seed: &Seed| seed.folder.is_none() && seed.size.bytes() < SMALL;
        // One alone is better shown with its name.
        let gather = found.iter().filter(|seed| is_small(seed)).count() > 1;
        let first = self.nodes.len();
        let (mut files, mut small, mut latest) = (0, 0, None);
        for seed in found {
            if gather && is_small(&seed) {
                files += 1;
                small += seed.size.bytes();
                latest = latest.max(seed.modified);
                continue;
            }
            if seed.folder == Some(Reach::Elsewhere) {
                self.elsewhere += 1;
            }
            self.nodes.push(Node {
                name: Some(seed.name),
                kind: seed.folder.map_or(NodeKind::File, NodeKind::Folder),
                size: seed.size,
                items: 0,
                modified: seed.modified,
                parent: Some(parent),
                first: 0,
                count: 0,
            });
        }
        let added = (first..self.nodes.len()).map(id).collect();
        if files > 0 {
            self.nodes.push(Node {
                name: None,
                kind: NodeKind::Rest { files },
                size: ByteSize::new(small),
                items: 0,
                modified: latest,
                parent: Some(parent),
                first: 0,
                count: 0,
            });
        }
        let count = id(self.nodes.len() - first).0;
        let folder = &mut self.nodes[parent.index()];
        folder.first = id(first).0;
        folder.count = count;
        added
    }

    /// Notes that a folder could not be read to its end.
    pub(crate) fn unreadable(&mut self, folder: NodeId) {
        self.nodes[folder.index()].kind = NodeKind::Folder(Reach::Unreadable);
        self.missed += 1;
    }

    /// Notes something else whose size is not known.
    pub(crate) const fn missed(&mut self) {
        self.missed += 1;
    }

    /// Adds everything up.
    pub(crate) fn finish(mut self) -> UsageTree {
        for index in (1..self.nodes.len()).rev() {
            let node = &self.nodes[index];
            let (size, modified) = (node.size.bytes(), node.modified);
            let items = match node.kind {
                NodeKind::Folder(_) => node.items + 1,
                NodeKind::File => 1,
                NodeKind::Rest { files } => files,
            };
            if let Some(parent) = node.parent {
                let parent = &mut self.nodes[parent.index()];
                // Sparse or broken drives can claim sizes that no drive has.
                parent.size = ByteSize::new(parent.size.bytes().saturating_add(size));
                parent.items += items;
                parent.modified = parent.modified.max(modified);
            }
        }
        let mut order: Vec<_> = (0..self.nodes.len()).map(id).collect();
        for folder in &self.nodes {
            let first = folder.first as usize;
            order[first..first + folder.count as usize].sort_by(|a, b| {
                let [a, b] = [a, b].map(|id| &self.nodes[id.index()]);
                let names = || {
                    let [a, b] = [a, b].map(|it| it.name.as_ref().map(EntryName::as_os_str));
                    a.cmp(&b)
                };
                b.size.bytes().cmp(&a.size.bytes()).then_with(names)
            });
        }
        UsageTree {
            folder: self.folder,
            nodes: self.nodes,
            order,
            missed: self.missed,
            elsewhere: self.elsewhere,
        }
    }
}

fn id(index: usize) -> NodeId {
    NodeId(u32::try_from(index).expect("no drive holds four thousand million large files"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_files_are_counted_together() {
        let folder = AbsPath::parse(std::env::temp_dir()).unwrap();
        let mut growing = Growing::new(folder, ByteSize::new(1), None);
        let seed = |name, size, folder| Seed {
            name: EntryName::parse(name).unwrap(),
            size: ByteSize::new(size),
            modified: None,
            folder,
        };
        let found = vec![
            seed("big", 5_000_000, None),
            seed("s", 10, None),
            seed("t", 20, None),
            seed("sub", 0, Some(Reach::Whole)),
            seed("mnt", 0, Some(Reach::Elsewhere)),
        ];
        let added = growing.add(UsageTree::ROOT, found);
        assert_eq!(added.len(), 3);
        // One small file alone keeps its name.
        growing.add(added[1], vec![seed("one", 7, None)]);
        growing.unreadable(added[1]);
        let tree = growing.finish();
        assert_eq!(tree.node(UsageTree::ROOT).size, ByteSize::new(5_000_038));
        assert_eq!(tree.node(UsageTree::ROOT).items, 6);
        let kinds = tree.children(UsageTree::ROOT).iter();
        let kinds: Vec<_> = kinds.map(|id| tree.node(*id).kind).collect();
        let (unread, away) = (Reach::Unreadable, Reach::Elsewhere);
        assert_eq!(
            kinds,
            [
                NodeKind::File,
                NodeKind::Rest { files: 2 },
                NodeKind::Folder(unread),
                NodeKind::Folder(away),
            ]
        );
        assert!(tree.node(tree.children(added[1])[0]).name.is_some());
        assert_eq!((tree.missed(), tree.elsewhere()), (1, 1));
    }
}
