//! [`Rings`]: a folder as a circle, with the levels below it as rings around.

use crate::tree::{NodeId, UsageTree};

/// How many levels are shown.
pub const RINGS: usize = 5;

/// What takes less of the circle cannot be seen, and could not be hit with the pointer.
const SLIVER: f64 = 0.0015;

/// A piece of a ring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    /// What it stands for.
    pub node: NodeId,
    /// Which ring it is in. 0 is the innermost.
    pub ring: usize,
    /// Where it starts, in turns from the top, clockwise.
    pub start: f64,
    /// How far it goes, in turns.
    pub sweep: f64,
    /// Which child of the folder in the middle it is, or is in. 0 is the largest.
    pub branch: usize,
}

/// See the module's description.
#[derive(Debug)]
pub struct Rings {
    segments: Vec<Segment>,
}

impl Rings {
    /// Lays out what is in `middle`.
    #[must_use]
    pub fn around(tree: &UsageTree, middle: NodeId) -> Self {
        let mut rings = Self {
            segments: Vec::new(),
        };
        let mut start = 0.0;
        for (branch, child) in tree.children(middle).iter().enumerate() {
            let segment = Segment {
                node: *child,
                ring: 0,
                start,
                sweep: tree.share(*child, middle),
                branch,
            };
            start += segment.sweep;
            rings.add(tree, segment);
        }
        rings
    }

    fn add(&mut self, tree: &UsageTree, segment: Segment) {
        if segment.sweep < SLIVER {
            return;
        }
        self.segments.push(segment);
        if segment.ring + 1 == RINGS {
            return;
        }
        let mut start = segment.start;
        for child in tree.children(segment.node) {
            let sweep = segment.sweep * tree.share(*child, segment.node);
            self.add(
                tree,
                Segment {
                    node: *child,
                    ring: segment.ring + 1,
                    start,
                    sweep,
                    branch: segment.branch,
                },
            );
            start += sweep;
        }
    }

    /// All pieces. Each comes after the one that it is in.
    #[must_use]
    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// The piece at a place, with `turn` as in [`Segment::start`].
    #[must_use]
    pub fn at(&self, ring: usize, turn: f64) -> Option<Segment> {
        let mut segments = self.segments.iter().copied();
        segments.find(|it| it.ring == ring && (it.start..it.start + it.sweep).contains(&turn))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::tests::{find, sample};

    #[test]
    fn pieces_lie_over_what_they_are_in() {
        let tree = sample(&[("a/", 0), ("a/b", 60), ("a/c", 20), ("d", 20)]);
        let rings = Rings::around(&tree, UsageTree::ROOT);
        let node = |ring, turn| rings.at(ring, turn).map(|it| (it.node, it.branch));
        assert_eq!(rings.segments().len(), 4);
        assert_eq!(node(0, 0.79), Some((find(&tree, "a"), 0)));
        assert_eq!(node(1, 0.59), Some((find(&tree, "a/b"), 0)));
        assert_eq!(node(1, 0.61), Some((find(&tree, "a/c"), 0)));
        assert_eq!(node(0, 0.81), Some((find(&tree, "d"), 1)));
        // Nothing is in a file.
        assert_eq!(node(1, 0.81), None);
    }

    #[test]
    fn deep_levels_and_slivers_are_left_out() {
        let tree = sample(&[
            ("a/", 0),
            ("a/a/", 0),
            ("a/a/a/", 0),
            ("a/a/a/a/", 0),
            ("a/a/a/a/a/", 0),
            ("a/a/a/a/a/deep", 5000),
            ("tiny", 1),
        ]);
        let rings = Rings::around(&tree, UsageTree::ROOT);
        assert_eq!(rings.segments().len(), RINGS);
        // The one in the middle can be any folder, also an empty one.
        let deep = find(&tree, "a/a/a/a/a");
        assert_eq!(Rings::around(&tree, deep).segments().len(), 1);
        let empty = Rings::around(&tree, find(&tree, "tiny"));
        assert_eq!(empty.segments(), []);
    }
}
