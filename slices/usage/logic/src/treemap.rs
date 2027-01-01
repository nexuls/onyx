//! [`Treemap`]: a folder as a box, divided by what is in it.
//!
//! The boxes are laid out in strips so that they are as close to squares as possible, the
//! "squarified" way of Bruls, Huizing and van Wijk. Squares are easier to compare and to hit
//! than thin stripes.

use crate::tree::{NodeId, UsageTree};

/// The height of the strip for the name of a folder, above what is in it.
pub const HEADER: f32 = 18.0;

/// How many levels are shown.
const LEVELS: usize = 3;
/// The space between a folder and what is in it.
const EDGE: f32 = 3.0;
/// Folders need this much room before what is in them is shown.
const ROOMY: (f32, f32) = (56.0, 44.0);
/// Smaller boxes are left out.
const SPECK: f32 = 3.0;

/// A box, in the units of whoever asks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    /// The left edge.
    pub x: f32,
    /// The upper edge.
    pub y: f32,
    /// How wide it is.
    pub width: f32,
    /// How high it is.
    pub height: f32,
}

impl Area {
    fn contains(&self, x: f32, y: f32) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }

    /// The part of a folder that is left for what is in it.
    fn inside(&self) -> Option<Self> {
        (self.width >= ROOMY.0 && self.height >= ROOMY.1).then_some(Self {
            x: self.x + EDGE,
            y: self.y + HEADER,
            width: self.width - 2.0 * EDGE,
            height: self.height - HEADER - EDGE,
        })
    }
}

/// A box of the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    /// What it stands for.
    pub node: NodeId,
    /// Where it is.
    pub area: Area,
    /// How many boxes it is in.
    pub depth: usize,
    /// Which child of the folder it is, or is in. 0 is the largest.
    pub branch: usize,
    /// Whether others are drawn on it, so that only its [`HEADER`] is free.
    pub is_divided: bool,
}

/// See the module's description.
#[derive(Debug)]
pub struct Treemap {
    tiles: Vec<Tile>,
}

impl Treemap {
    /// Lays out what is in `folder`.
    #[must_use]
    pub fn of(tree: &UsageTree, folder: NodeId, width: f32, height: f32) -> Self {
        let mut map = Self { tiles: Vec::new() };
        let area = Area {
            width,
            height,
            ..Area::default()
        };
        map.divide(tree, folder, area, 0, None);
        map
    }

    fn divide(
        &mut self,
        tree: &UsageTree,
        folder: NodeId,
        area: Area,
        depth: usize,
        branch: Option<usize>,
    ) {
        for (at, (node, area)) in squarified(tree, folder, area).into_iter().enumerate() {
            if area.width < SPECK || area.height < SPECK {
                continue;
            }
            let branch = branch.unwrap_or(at);
            let inside = area.inside().filter(|_| {
                let children = tree.children(node).iter();
                let mut sizes = children.map(|id| tree.node(*id).size.bytes());
                depth + 1 < LEVELS && sizes.any(|size| size > 0)
            });
            self.tiles.push(Tile {
                node,
                area,
                depth,
                branch,
                is_divided: inside.is_some(),
            });
            if let Some(inside) = inside {
                self.divide(tree, node, inside, depth + 1, Some(branch));
            }
        }
    }

    /// All boxes. Each comes after the one that it is in.
    #[must_use]
    pub fn tiles(&self) -> &[Tile] {
        &self.tiles
    }

    /// The innermost box at a place.
    #[must_use]
    pub fn at(&self, x: f32, y: f32) -> Option<Tile> {
        let mut tiles = self.tiles.iter().rev().copied();
        tiles.find(|tile| tile.area.contains(x, y))
    }
}

/// Divides an area among what is in a folder.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the areas are as large as a screen"
)]
fn squarified(tree: &UsageTree, folder: NodeId, mut area: Area) -> Vec<(NodeId, Area)> {
    let mut children = tree.children(folder);
    let inside: f64 = children.iter().map(|id| tree.share(*id, folder)).sum();
    if inside <= 0.0 || area.width <= 0.0 || area.height <= 0.0 {
        return Vec::new();
    }
    let room = area.width * area.height;
    let room_of = |id: &NodeId| (tree.share(*id, folder) / inside) as f32 * room;
    let mut placed = Vec::with_capacity(children.len());
    while !children.is_empty() {
        let side = area.width.min(area.height);
        // The strip takes more, until that would make its boxes less square.
        let (mut count, mut sum, mut shape) = (0, 0.0, f32::INFINITY);
        let largest = room_of(&children[0]);
        for child in children {
            let (next, smallest) = (sum + room_of(child), room_of(child));
            let thick = next / side;
            let worst = (largest / (thick * thick)).max(thick * thick / smallest);
            if smallest <= 0.0 || (count > 0 && worst > shape) {
                break;
            }
            (count, sum, shape) = (count + 1, next, worst);
        }
        // The rest takes no room at all.
        if count == 0 || side <= 0.0 {
            break;
        }
        let (strip, rest) = children.split_at(count);
        let thick = sum / side;
        let mut along = 0.0;
        let is_wide = area.width >= area.height;
        for id in strip {
            let length = room_of(id) / thick;
            let tile = if is_wide {
                Area {
                    x: area.x,
                    y: area.y + along,
                    width: thick,
                    height: length,
                }
            } else {
                Area {
                    x: area.x + along,
                    y: area.y,
                    width: length,
                    height: thick,
                }
            };
            placed.push((*id, tile));
            along += length;
        }
        if is_wide {
            area.x += thick;
            area.width -= thick;
        } else {
            area.y += thick;
            area.height -= thick;
        }
        children = rest;
    }
    placed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::tests::{find, sample};

    #[test]
    fn boxes_are_as_large_as_their_share() {
        let sizes = [60, 60, 40, 30, 20, 20, 10];
        let names = ["a", "b", "c", "d", "e", "f", "g"];
        let lines: Vec<_> = names.into_iter().zip(sizes).collect();
        let tree = sample(&lines);
        let map = Treemap::of(&tree, UsageTree::ROOT, 600.0, 400.0);
        assert_eq!(map.tiles().len(), 7);
        for tile in map.tiles() {
            let area = tile.area;
            let part = f64::from(area.width * area.height / (600.0 * 400.0));
            assert!((part - tree.share(tile.node, UsageTree::ROOT)).abs() < 1e-3);
            assert!(area.x + area.width < 600.1 && area.y + area.height < 400.1);
            let shape = area.width / area.height;
            assert!((0.3..3.4).contains(&shape), "{shape}");
        }
    }

    #[test]
    fn folders_show_what_is_in_them_while_there_is_room() {
        let tree = sample(&[("a/", 0), ("a/b", 60), ("c", 40), ("none", 0)]);
        let map = Treemap::of(&tree, UsageTree::ROOT, 500.0, 300.0);
        let at = |x, y| map.at(x, y).map(|tile| (tile.node, tile.is_divided));
        assert_eq!(at(100.0, 5.0), Some((find(&tree, "a"), true)));
        assert_eq!(at(100.0, 100.0), Some((find(&tree, "a/b"), false)));
        assert_eq!(at(450.0, 100.0), Some((find(&tree, "c"), false)));
        assert_eq!(at(501.0, 100.0), None);
        let small = Treemap::of(&tree, UsageTree::ROOT, 60.0, 40.0);
        assert_eq!(small.tiles().len(), 2);
        let empty = Treemap::of(&tree, UsageTree::ROOT, 0.0, 0.0);
        assert_eq!(empty.tiles(), []);
    }
}
