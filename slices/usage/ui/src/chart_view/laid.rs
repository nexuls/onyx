//! [`Laid`]: a chart that was fitted into its place on the screen, ready to be painted.

use gpui_kit::{
    App, Bounds, Path, Pixels, Point, SharedString, TextAlign, TruncateFrom, Window, fill, point,
    px, size,
};
use onyx_ui::tokens::{Color, Palette, text};
use onyx_ui::{ToHsla as _, fitted_line};
use onyx_usage::{Area, HEADER, NodeId, Rings, Segment, Tile, Treemap, UsageTree};

use super::Form;
use super::wheel::{Hit, Wheel};
use crate::{colors, words};

/// Tiles with less room have no words on them.
const ROOM_FOR_WORDS: f32 = 44.0;
/// From this height on there is a second line.
const TWO_LINES: f32 = 38.0;
const LINE: Pixels = px(16.0);

/// See the module's description.
pub(super) struct Laid {
    place: Bounds<Pixels>,
    shapes: Shapes,
}

enum Shapes {
    Rings {
        rings: Rings,
        wheel: Wheel,
        outlines: Vec<(Segment, Path)>,
    },
    Tiles(Treemap),
}

/// What is special in this frame.
pub(super) struct Accents {
    pub(super) top: NodeId,
    pub(super) chosen: NodeId,
    pub(super) pointed: Option<NodeId>,
}

impl Laid {
    pub(super) fn new(tree: &UsageTree, top: NodeId, form: Form, place: Bounds<Pixels>) -> Self {
        let shapes = match form {
            Form::Rings => {
                let rings = Rings::around(tree, top);
                let wheel = Wheel::new(place, &rings);
                let outlines = rings.segments().iter();
                let outlines = outlines.filter_map(|it| Some((*it, wheel.outline(it)?)));
                Shapes::Rings {
                    outlines: outlines.collect(),
                    rings,
                    wheel,
                }
            }
            Form::Tiles => {
                let (width, height) = (place.size.width.into(), place.size.height.into());
                Shapes::Tiles(Treemap::of(tree, top, width, height))
            }
        };
        Self { place, shapes }
    }

    pub(super) fn fits(&self, place: Bounds<Pixels>) -> bool {
        self.place == place
    }

    pub(super) const fn place(&self) -> Bounds<Pixels> {
        self.place
    }

    /// What is at a place. The middle of the rings stands for the folder `around` them.
    pub(super) fn at(&self, at: Point<Pixels>, around: Option<NodeId>) -> Option<NodeId> {
        match &self.shapes {
            Shapes::Rings { rings, wheel, .. } => match wheel.at(at) {
                Hit::Hole => around,
                Hit::Ring(ring, turn) => rings.at(ring, turn).map(|it| it.node),
                Hit::Outside => None,
            },
            Shapes::Tiles(map) => {
                let at = at - self.place.origin;
                map.at(at.x.into(), at.y.into()).map(|tile| tile.node)
            }
        }
    }

    pub(super) fn paint(
        &self,
        tree: &UsageTree,
        accents: &Accents,
        palette: &Palette,
        window: &mut Window,
        cx: &mut App,
    ) {
        let lift = |color: Color, node| {
            if accents.pointed == Some(node) || accents.chosen == node {
                colors::lifted(color, palette)
            } else {
                color
            }
        };
        match &self.shapes {
            Shapes::Rings { outlines, .. } => {
                for (piece, outline) in outlines {
                    let branch = colors::of_branch(tree, accents.top, piece.branch, palette);
                    let color = colors::in_ring(branch, piece.ring, palette);
                    window.paint_path(outline.clone(), lift(color, piece.node).hsla());
                }
            }
            Shapes::Tiles(map) => {
                for tile in map.tiles() {
                    let branch = colors::of_branch(tree, accents.top, tile.branch, palette);
                    let color = colors::on_tile(branch, tile.depth, palette);
                    let bounds = on_screen(self.place.origin, tile.area);
                    let quad = fill(bounds, lift(color, tile.node).hsla());
                    window.paint_quad(quad.corner_radii(px(3.0)));
                    write(tree, tile, bounds, palette, window, cx);
                }
            }
        }
    }
}

/// With a gap of one pixel to the next tile.
fn on_screen(origin: Point<Pixels>, area: Area) -> Bounds<Pixels> {
    let corner = origin + point(px(area.x), px(area.y));
    let extent = size(px(area.width - 1.0), px(area.height - 1.0));
    Bounds::new(corner, extent)
}

/// The name on a tile, and its size if there is room.
fn write(
    tree: &UsageTree,
    tile: &Tile,
    bounds: Bounds<Pixels>,
    palette: &Palette,
    window: &mut Window,
    cx: &mut App,
) {
    if tile.area.width < ROOM_FOR_WORDS || tile.area.height < HEADER {
        return;
    }
    let node = tree.node(tile.node);
    let mut style = window.text_style();
    style.font_size = text::SMALL.into();
    style.color = palette.text.hsla();
    let (beside, above) = (px(6.0), px(1.0));
    let room = bounds.size.width - beside * 2.0;
    let mut line = |words: SharedString, row: f32| {
        let line = fitted_line(words, room, TruncateFrom::End, &style, window, cx);
        let origin = bounds.origin + point(beside, above + LINE * row);
        // Fails only without a font, and then nothing at all can be read.
        let _ = line.paint(origin, LINE, TextAlign::Left, None, window, cx);
    };
    line(words::name(node), 0.0);
    if !tile.is_divided && tile.area.height >= TWO_LINES {
        line(node.size.to_string().into(), 1.0);
    }
}
