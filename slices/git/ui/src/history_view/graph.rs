//! Draws the part of the graph that belongs to one commit.
//!
//! Rows touch each other, so a line that ends at the bottom of one goes on at the top
//! of the next.

use std::cmp::Reverse;
use std::ops::Range;

use gpui_kit::{
    Bounds, Hsla, PathBuilder, Pixels, Point, Window, fill, point, px, size, transparent_black,
};
use onyx_git::{GraphLine, GraphRow, Hue};
use onyx_ui::ToHsla as _;
use onyx_ui::tokens::{Palette, Vein};

use crate::Ground;

/// From one line to the next.
const COLUMN: Pixels = px(14.0);
const LINE: Pixels = px(2.0);
/// The curve of a line that comes from another column, or goes there.
const TURN: Pixels = px(6.0);
const DOT: Pixels = px(8.0);
/// Around the commit that is checked out.
const RING: Pixels = px(12.0);

/// How the dot of a commit looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Dot {
    Ordinary,
    /// Hollow, since it often changes nothing itself.
    Merge,
    CheckedOut,
}

/// How many columns fit into so much room.
pub(super) fn most(room: Pixels) -> usize {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "positive, and no screen is that wide"
    )]
    let most = (room / COLUMN).max(1.0) as usize;
    most
}

/// The room for a row. Lines after so many columns share the last one, so that a wild
/// graph leaves room for the words.
pub(super) fn width(row: &GraphRow, most: usize) -> Pixels {
    COLUMN * row.width().min(most)
}

pub(super) struct Graph<'a> {
    pub(super) row: &'a GraphRow,
    pub(super) dot: Dot,
    pub(super) most: usize,
    pub(super) palette: &'a Palette,
    pub(super) ground: Ground,
}

impl Graph<'_> {
    /// `area` is as high as the row, and the first column begins at its left.
    pub(super) fn paint(&self, area: Bounds<Pixels>, window: &mut Window) {
        let middle = area.top() + (area.size.height / 2.0).floor();
        for line in &self.row.passing {
            self.straight(line, area, area.top()..area.bottom(), window);
        }
        let above = self.row.from_above.iter().map(|line| (line, area.top()));
        let below = self.row.parents.iter().map(|line| (line, area.bottom()));
        let mut lines: Vec<_> = above.chain(below).collect();
        // The farthest first, so that the others are drawn over the way they share.
        lines.sort_by_key(|(line, _)| Reverse(line.column.abs_diff(self.row.dot.column)));
        let dot = point(self.center(self.row.dot.column, area), middle);
        for (line, end) in lines {
            let end = point(self.center(line.column, area), end);
            if end.x == dot.x {
                self.straight(line, area, middle.min(end.y)..middle.max(end.y), window);
            } else {
                self.bent(line, dot, end, window);
            }
        }
        self.paint_dot(dot, window);
    }

    fn straight(
        &self,
        line: &GraphLine,
        area: Bounds<Pixels>,
        height: Range<Pixels>,
        window: &mut Window,
    ) {
        let left = self.center(line.column, area) - LINE / 2.0;
        let corner = point(left, height.start);
        let line_area = Bounds::from_corners(corner, point(left + LINE, height.end));
        window.paint_quad(fill(line_area, self.color(line.hue)));
    }

    /// Goes from the dot to the side, and then up or down.
    fn bent(&self, line: &GraphLine, dot: Point<Pixels>, end: Point<Pixels>, window: &mut Window) {
        let across = if end.x > dot.x { TURN } else { -TURN };
        let along = if end.y > dot.y { TURN } else { -TURN };
        let mut path = PathBuilder::stroke(LINE);
        path.move_to(dot);
        path.line_to(point(end.x - across, dot.y));
        path.curve_to(point(end.x, dot.y + along), point(end.x, dot.y));
        path.line_to(end);
        match path.build() {
            Ok(path) => window.paint_path(path, self.color(line.hue)),
            Err(error) => log::debug!("could not draw a line: {error:#}"),
        }
    }

    fn paint_dot(&self, center: Point<Pixels>, window: &mut Window) {
        let color = self.color(self.row.dot.hue);
        let ground = self.ground.color(self.palette).hsla();
        let mut circle = |diameter: Pixels, inside: Hsla, edge: Pixels| {
            let corner = center - point(diameter / 2.0, diameter / 2.0);
            let circle = fill(Bounds::new(corner, size(diameter, diameter)), inside);
            let circle = circle.corner_radii(diameter / 2.0).border_widths(edge);
            let edge_color = if edge > px(0.0) {
                color
            } else {
                transparent_black()
            };
            window.paint_quad(circle.border_color(edge_color));
        };
        match self.dot {
            Dot::Ordinary => circle(DOT, color, px(0.0)),
            Dot::Merge => circle(DOT, ground, LINE),
            Dot::CheckedOut => {
                circle(RING, ground, LINE);
                circle(DOT / 2.0, color, px(0.0));
            }
        }
    }

    fn center(&self, column: usize, area: Bounds<Pixels>) -> Pixels {
        let column = column.min(self.most.saturating_sub(1));
        area.left() + COLUMN * column + COLUMN / 2.0
    }

    fn color(&self, hue: Hue) -> Hsla {
        // There are as many of both.
        let vein = Vein::ALL.get(hue.index()).copied().unwrap_or(Vein::Jade);
        self.palette.vein(vein).hsla()
    }
}
