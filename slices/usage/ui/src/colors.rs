//! Which colour a part of the tree has, in the chart and in the list beside it.
//!
//! The largest parts of the folder in the chart have a colour each, and everything in them
//! has it too, a little weaker. So the eye finds a part of the chart again in the list.

use onyx_ui::tokens::{Appearance, Color, Palette, Vein};
use onyx_usage::{NodeId, NodeKind, UsageTree};

/// Beside each other these can be told apart best, also by people who see fewer colours.
/// There is no sixth: everything smaller is gray, and has its name beside it.
const VEINS: [Vein; 5] = [
    Vein::Azure,
    Vein::Coral,
    Vein::Orchid,
    Vein::Amber,
    Vein::Jade,
];

/// On dark ground the veins are made for thin lines. As large areas they would glare.
const DIMMED: f32 = 0.15;

/// The colour of the part of `top` with this rank, and of all that is in it.
pub(crate) fn of_branch(tree: &UsageTree, top: NodeId, rank: usize, palette: &Palette) -> Color {
    let node = tree.children(top).get(rank).map(|id| tree.node(*id));
    let is_rest = node.is_none_or(|node| matches!(node.kind, NodeKind::Rest { .. }));
    let vein = VEINS.get(rank).filter(|_| !is_rest);
    let color = vein.map_or(palette.muted, |vein| palette.vein(*vein));
    match palette.appearance {
        Appearance::Light => color,
        Appearance::Dark => color.mix(palette.sheet, DIMMED),
    }
}

/// The colour of any part, as it has in the chart of `top`. Gray for what is not in there.
pub(crate) fn of_node(tree: &UsageTree, top: NodeId, node: NodeId, palette: &Palette) -> Color {
    let way = std::iter::once(node).chain(tree.around(node));
    let branch = way
        .into_iter()
        .find(|id| tree.node(*id).parent == Some(top));
    // No others have a colour, so there is no need to look through thousands.
    let largest = tree.children(top).iter().take(VEINS.len());
    let rank = branch.and_then(|branch| largest.into_iter().position(|id| *id == branch));
    rank.map_or(palette.muted, |rank| of_branch(tree, top, rank, palette))
}

/// What lies further out in the rings is weaker.
#[expect(clippy::cast_precision_loss, reason = "there are only a few rings")]
pub(crate) fn in_ring(branch: Color, ring: usize, palette: &Palette) -> Color {
    branch.mix(palette.sheet, 0.13 * ring as f32)
}

/// Words are written on tiles, so these are only tinted.
#[expect(clippy::cast_precision_loss, reason = "there are only a few levels")]
pub(crate) fn on_tile(branch: Color, depth: usize, palette: &Palette) -> Color {
    palette
        .sheet
        .mix(branch, 0.10f32.mul_add(depth as f32, 0.22))
}

/// Below the pointer, or chosen.
pub(crate) fn lifted(color: Color, palette: &Palette) -> Color {
    color.mix(palette.text, 0.22)
}
