//! [`Outline`]: one folder of a [`UsageTree`] as rows.
//!
//! There are two ways to look into a folder. Opened, its contents are between the other rows.
//! Entered, it is the only thing that is shown, and is the first row itself.

use std::collections::HashSet;

use crate::tree::{NodeId, NodeKind, UsageTree};

/// One line of the outline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    /// What it shows.
    pub node: NodeId,
    /// How many folders it is in, below the one that was entered.
    pub depth: usize,
}

/// Which folder is shown, what is open in it, and which row is chosen. One row always is.
#[derive(Debug)]
pub struct Outline {
    top: NodeId,
    /// Those that were opened by hand, or around something that was chosen.
    open: HashSet<NodeId>,
    rows: Vec<Row>,
    chosen: usize,
}

impl Outline {
    /// Starts with the folder that was analysed.
    #[must_use]
    pub fn new(tree: &UsageTree) -> Self {
        let mut outline = Self {
            top: UsageTree::ROOT,
            open: HashSet::new(),
            rows: Vec::new(),
            chosen: 0,
        };
        outline.arrange(tree, UsageTree::ROOT);
        outline
    }

    /// The folder that was entered. It is the first row.
    #[must_use]
    pub const fn top(&self) -> NodeId {
        self.top
    }

    /// What is seen, from the top.
    #[must_use]
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// The node of the chosen row.
    #[must_use]
    pub fn chosen(&self) -> NodeId {
        self.rows[self.chosen].node
    }

    /// Where the chosen row is.
    #[must_use]
    pub const fn chosen_row(&self) -> usize {
        self.chosen
    }

    /// Whether what is in a folder is seen. The one that was entered cannot be closed.
    #[must_use]
    pub fn is_open(&self, node: NodeId) -> bool {
        node == self.top || self.open.contains(&node)
    }

    /// Enters a folder, and only chooses anything else.
    pub fn visit(&mut self, tree: &UsageTree, node: NodeId) {
        match tree.node(node).kind {
            NodeKind::Folder(_) => self.enter(tree, node),
            NodeKind::File | NodeKind::Rest { .. } => self.choose(tree, node),
        }
    }

    /// Goes to the folder around the one that was entered. Says whether there is one.
    pub fn up(&mut self, tree: &UsageTree) -> bool {
        let parent = tree.node(self.top).parent;
        if let Some(parent) = parent {
            self.enter(tree, parent);
        }
        parent.is_some()
    }

    fn enter(&mut self, tree: &UsageTree, folder: NodeId) {
        // On the way out, the choice shows where one was.
        let mut way = std::iter::once(self.top).chain(tree.around(self.top));
        let left = way.find(|id| tree.node(*id).parent == Some(folder));
        self.top = folder;
        self.arrange(tree, left.unwrap_or(folder));
    }

    /// Chooses a node, and opens the folders around it so that it is seen.
    fn choose(&mut self, tree: &UsageTree, node: NodeId) {
        if node != self.top && !tree.around(node).any(|id| id == self.top) {
            self.top = tree.folder_of(node);
        }
        let around = tree.around(node).take_while(|id| *id != self.top);
        self.open.extend(around);
        self.arrange(tree, node);
    }

    /// Moves the choice by some rows, and stops at the ends.
    pub fn step(&mut self, by: isize) {
        let last = self.rows.len() - 1;
        self.chosen = self.chosen.saturating_add_signed(by).min(last);
    }

    /// Opens a closed folder, or closes an open one.
    pub fn toggle(&mut self, tree: &UsageTree, node: NodeId) {
        let chosen = self.chosen();
        if node == self.top {
            return;
        }
        if self.open.remove(&node) {
            // What was chosen in it cannot be seen any more.
            let inside = tree.around(chosen).any(|folder| folder == node);
            self.arrange(tree, if inside { node } else { chosen });
        } else if !tree.children(node).is_empty() {
            self.open.insert(node);
            self.arrange(tree, chosen);
        }
    }

    /// Opens the chosen folder. If it is open, goes to the first thing in it.
    pub fn inward(&mut self, tree: &UsageTree) {
        let chosen = self.chosen();
        if self.is_open(chosen) {
            self.step(1);
        } else {
            self.toggle(tree, chosen);
        }
    }

    /// Closes the chosen folder. If it is closed, goes to the one that it is in.
    pub fn outward(&mut self, tree: &UsageTree) {
        let chosen = self.chosen();
        if chosen == self.top {
            self.up(tree);
        } else if self.is_open(chosen) {
            self.toggle(tree, chosen);
        } else if let Some(parent) = tree.node(chosen).parent {
            self.choose(tree, parent);
        }
    }

    fn arrange(&mut self, tree: &UsageTree, chosen: NodeId) {
        self.rows.clear();
        let mut waiting = vec![Row {
            node: self.top,
            depth: 0,
        }];
        while let Some(row) = waiting.pop() {
            self.rows.push(row);
            if self.is_open(row.node) {
                let children = tree.children(row.node).iter().rev();
                waiting.extend(children.map(|node| Row {
                    node: *node,
                    depth: row.depth + 1,
                }));
            }
        }
        let at = self.rows.iter().position(|row| row.node == chosen);
        self.chosen = at.unwrap_or(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::tests::{find, sample};

    #[test]
    fn folders_open_and_close() {
        let tree = sample(&[("a/", 0), ("a/b/", 0), ("a/b/x", 3), ("a/y", 2), ("c", 1)]);
        let at = |path| find(&tree, path);
        let mut outline = Outline::new(&tree);
        let seen = |outline: &Outline| -> Vec<_> {
            let rows = outline.rows().iter();
            rows.map(|row| (row.node, row.depth)).collect()
        };
        let root = (UsageTree::ROOT, 0);
        assert_eq!(seen(&outline), [root, (at("a"), 1), (at("c"), 1)]);

        // To choose something opens what is around it.
        outline.visit(&tree, at("a/b/x"));
        assert_eq!(outline.chosen(), at("a/b/x"));
        assert_eq!(outline.chosen_row(), 3);
        assert_eq!(outline.rows().len(), 6);
        // To close what is around the choice moves it.
        outline.toggle(&tree, at("a"));
        assert_eq!(outline.chosen(), at("a"));
        assert_eq!(outline.rows().len(), 3);

        outline.inward(&tree);
        outline.inward(&tree);
        assert_eq!(outline.chosen(), at("a/b"));
        outline.outward(&tree);
        outline.outward(&tree);
        assert_eq!(outline.chosen(), at("a"));
        outline.step(-9);
        assert_eq!(outline.chosen(), UsageTree::ROOT);
        outline.step(99);
        assert_eq!(outline.chosen(), at("c"));
        // A file has nothing to open.
        outline.inward(&tree);
        assert!(!outline.is_open(at("c")));
    }

    #[test]
    fn a_folder_is_entered_and_left() {
        let tree = sample(&[("a/", 0), ("a/b/", 0), ("a/b/x", 3), ("a/y", 2), ("c", 1)]);
        let at = |path| find(&tree, path);
        let mut outline = Outline::new(&tree);
        outline.visit(&tree, at("a/b"));
        assert_eq!(outline.top(), at("a/b"));
        let rows: Vec<_> = outline
            .rows()
            .iter()
            .map(|it| (it.node, it.depth))
            .collect();
        assert_eq!(rows, [(at("a/b"), 0), (at("a/b/x"), 1)]);
        // It is the page now, and cannot be closed.
        outline.toggle(&tree, at("a/b"));
        assert_eq!(outline.rows().len(), 2);

        // On the way out it is chosen, but not open.
        outline.outward(&tree);
        assert_eq!((outline.top(), outline.chosen()), (at("a"), at("a/b")));
        assert!(!outline.is_open(at("a/b")));
        assert!(outline.up(&tree));
        assert_eq!(
            (outline.top(), outline.chosen()),
            (UsageTree::ROOT, at("a"))
        );
        assert!(!outline.up(&tree));

        // Several steps at once end at the part that one was in.
        outline.visit(&tree, at("a/b"));
        outline.visit(&tree, UsageTree::ROOT);
        assert_eq!(outline.chosen(), at("a"));
        // A file is only chosen.
        outline.visit(&tree, at("c"));
        assert_eq!(
            (outline.top(), outline.chosen()),
            (UsageTree::ROOT, at("c"))
        );
    }
}
