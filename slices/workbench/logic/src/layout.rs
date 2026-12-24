//! [`Layout`]: how the panes of a workspace share its space.
//!
//! A binary tree. Each leaf is a pane, and each split gives one part of its
//! space to the first child and the rest to the second. It knows panes only by
//! their id, so it can be tested without any content.

use std::mem;

use crate::{Area, Axis, Share, Side};

/// Names a pane for as long as it exists. Never used again afterwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PaneId(pub(crate) u64);

impl PaneId {
    /// A number that differs between the panes of a workspace.
    #[must_use]
    pub const fn number(self) -> u64 {
        self.0
    }
}

/// Names the border between two neighbours.
///
/// Each pane but the first came with exactly one split, so a split goes by the
/// id of the pane it was made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SplitId(PaneId);

impl SplitId {
    /// A number that differs between the splits of a workspace.
    #[must_use]
    pub const fn number(self) -> u64 {
        self.0.0
    }
}

/// The space of all panes.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    root: Node,
}

#[derive(Clone, Debug, PartialEq)]
enum Node {
    Pane(PaneId),
    Split(Box<Split>),
}

#[derive(Clone, Debug, PartialEq)]
struct Split {
    id: SplitId,
    axis: Axis,
    share: Share,
    first: Node,
    second: Node,
}

/// Where a pane lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// Which pane.
    pub pane: PaneId,
    /// Its part of the workspace, in fractions.
    pub area: Area,
    /// The side turned away from its neighbour in the split. The only pane has
    /// none.
    pub outer: Option<Side>,
}

/// The border inside a split, which the user can drag.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Divider {
    /// Which split.
    pub split: SplitId,
    /// The direction in which its parts lie next to each other.
    pub axis: Axis,
    /// The part of the workspace that is shared here, in fractions.
    pub around: Area,
    /// How it is shared.
    pub share: Share,
}

impl Layout {
    pub(crate) const fn new(pane: PaneId) -> Self {
        Self {
            root: Node::Pane(pane),
        }
    }

    /// Halves the space of a pane and puts a new one on the given side of it.
    pub(crate) fn split(&mut self, pane: PaneId, side: Side, new: PaneId) {
        let Some(node) = self.root.leaf(pane) else {
            return;
        };
        let (old, new_node) = (Node::Pane(pane), Node::Pane(new));
        let (first, second) = if side.is_first() {
            (new_node, old)
        } else {
            (old, new_node)
        };
        *node = Node::Split(Box::new(Split {
            id: SplitId(new),
            axis: side.axis(),
            share: Share::HALF,
            first,
            second,
        }));
    }

    /// Takes a pane out and gives its space to its neighbour. Returns the pane
    /// that is now there, or nothing for the only pane, which has to stay.
    pub(crate) fn remove(&mut self, pane: PaneId) -> Option<PaneId> {
        self.root.remove(pane)
    }

    /// Moves a divider.
    pub fn set_share(&mut self, split: SplitId, share: Share) {
        self.root.visit_splits(&mut |found| {
            if found.id == split {
                found.share = share;
            }
        });
    }

    /// Every pane, in reading order.
    #[must_use]
    pub fn placements(&self) -> Vec<Placement> {
        let mut placements = Vec::new();
        self.walk(&mut |node, area, outer| {
            if let Node::Pane(pane) = node {
                placements.push(Placement {
                    pane: *pane,
                    area,
                    outer,
                });
            }
        });
        placements
    }

    /// Every border between panes.
    #[must_use]
    pub fn dividers(&self) -> Vec<Divider> {
        let mut dividers = Vec::new();
        self.walk(&mut |node, area, _| {
            if let Node::Split(split) = node {
                dividers.push(Divider {
                    split: split.id,
                    axis: split.axis,
                    around: area,
                    share: split.share,
                });
            }
        });
        dividers
    }

    fn walk(&self, visit: &mut impl FnMut(&Node, Area, Option<Side>)) {
        self.root.walk(Area::WHOLE, None, visit);
    }
}

impl Node {
    /// The place of a pane in the tree.
    fn leaf(&mut self, pane: PaneId) -> Option<&mut Self> {
        match self {
            Self::Pane(id) if *id == pane => Some(self),
            Self::Pane(_) => None,
            Self::Split(split) => split.first.leaf(pane).or_else(|| split.second.leaf(pane)),
        }
    }

    fn remove(&mut self, pane: PaneId) -> Option<PaneId> {
        let Self::Split(split) = self else {
            return None;
        };
        let gone = Self::Pane(pane);
        let heir = if split.first == gone {
            &mut split.second
        } else if split.second == gone {
            &mut split.first
        } else {
            let first = split.first.remove(pane);
            return first.or_else(|| split.second.remove(pane));
        };
        // What stays in `heir` is dropped together with the split.
        let heir = mem::replace(heir, gone);
        let next = heir.first_pane();
        *self = heir;
        Some(next)
    }

    fn first_pane(&self) -> PaneId {
        match self {
            Self::Pane(pane) => *pane,
            Self::Split(split) => split.first.first_pane(),
        }
    }

    fn visit_splits(&mut self, visit: &mut impl FnMut(&mut Split)) {
        if let Self::Split(split) = self {
            visit(split);
            split.first.visit_splits(visit);
            split.second.visit_splits(visit);
        }
    }

    fn walk(
        &self,
        area: Area,
        outer: Option<Side>,
        visit: &mut impl FnMut(&Self, Area, Option<Side>),
    ) {
        visit(self, area, outer);
        if let Self::Split(split) = self {
            let (first, second) = area.cut(split.axis, split.share);
            let (before, after) = match split.axis {
                Axis::Horizontal => (Side::Left, Side::Right),
                Axis::Vertical => (Side::Top, Side::Bottom),
            };
            split.first.walk(first, Some(before), visit);
            split.second.walk(second, Some(after), visit);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: PaneId = PaneId(0);
    const B: PaneId = PaneId(1);
    const C: PaneId = PaneId(2);

    fn panes(layout: &Layout) -> Vec<PaneId> {
        layout.placements().iter().map(|found| found.pane).collect()
    }

    /// A on the left; B above C on the right.
    fn three() -> Layout {
        let mut layout = Layout::new(A);
        layout.split(A, Side::Right, B);
        layout.split(B, Side::Bottom, C);
        layout
    }

    #[test]
    fn splits_put_the_new_pane_where_it_was_asked_for() {
        let layout = three();
        assert_eq!(panes(&layout), [A, B, C]);
        let last = layout.placements()[2];
        let Area {
            left,
            top,
            width,
            height,
        } = last.area;
        assert_eq!((left, top, width, height), (0.5, 0.5, 0.5, 0.5));
        assert_eq!(last.outer, Some(Side::Bottom));

        let mut layout = Layout::new(A);
        layout.split(A, Side::Top, B);
        assert_eq!(panes(&layout), [B, A]);
    }

    #[test]
    fn a_removed_pane_leaves_its_space_to_the_neighbour() {
        let mut layout = three();
        assert_eq!(layout.remove(A), Some(B));
        assert_eq!(panes(&layout), [B, C]);
        assert_eq!(layout.remove(C), Some(B));
        assert_eq!(layout, Layout::new(B));
        assert_eq!(layout.remove(B), None);
    }

    #[test]
    fn only_the_chosen_divider_moves() {
        let mut layout = three();
        let dividers = layout.dividers();
        assert_eq!(dividers.len(), 2);
        layout.set_share(dividers[1].split, Share::new(0.25));
        let heights: Vec<_> = layout.placements().iter().map(|p| p.area.height).collect();
        assert_eq!(heights, [1.0, 0.25, 0.75]);
    }
}
