//! [`Outline`]: a [`UsageTree`] as rows, of which folders can be opened and closed.

use std::collections::HashSet;

use crate::tree::{NodeId, UsageTree};

/// One line of the outline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    /// What it shows.
    pub node: NodeId,
    /// How many folders it is in, below the one that was analysed.
    pub depth: usize,
}

/// Which folders are open, and which row is chosen. One row always is.
#[derive(Debug)]
pub struct Outline {
    open: HashSet<NodeId>,
    rows: Vec<Row>,
    chosen: usize,
}

impl Outline {
    /// Starts with what is directly in the folder.
    #[must_use]
    pub fn new(tree: &UsageTree) -> Self {
        let mut outline = Self {
            open: HashSet::from([UsageTree::ROOT]),
            rows: Vec::new(),
            chosen: 0,
        };
        outline.arrange(tree, UsageTree::ROOT);
        outline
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

    /// Whether a folder is open.
    #[must_use]
    pub fn is_open(&self, node: NodeId) -> bool {
        self.open.contains(&node)
    }

    /// Chooses a node, and opens the folders around it so that it is seen.
    pub fn choose(&mut self, tree: &UsageTree, node: NodeId) {
        let closed = tree.around(node).filter(|id| !self.open.contains(id));
        let closed: Vec<_> = closed.collect();
        self.open.extend(closed);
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
        if self.is_open(chosen) {
            self.toggle(tree, chosen);
        } else if let Some(parent) = tree.node(chosen).parent {
            self.choose(tree, parent);
        }
    }

    fn arrange(&mut self, tree: &UsageTree, chosen: NodeId) {
        self.rows.clear();
        let mut waiting = vec![Row {
            node: UsageTree::ROOT,
            depth: 0,
        }];
        while let Some(row) = waiting.pop() {
            self.rows.push(row);
            if self.open.contains(&row.node) {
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
        outline.choose(&tree, at("a/b/x"));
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
}
