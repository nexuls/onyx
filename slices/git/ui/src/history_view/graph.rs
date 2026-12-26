//! Draws the part of the graph that belongs to one commit.
//!
//! Rows touch each other, so a line that ends at the bottom of one goes on at the top
//! of the next. The measures and the shape of the curves are those of VS Code
//! (`scmHistory.ts`, MIT License).

use std::cmp::Reverse;
use std::ops::Range;

use gpui_kit::{
    Bounds, Hsla, PathBuilder, Pixels, Point, Window, fill, point, px, size, transparent_black,
};
use onyx_git::{GraphRow, Hue, Passing};
use onyx_ui::ToHsla as _;
use onyx_ui::tokens::{Palette, Vein};

use crate::Ground;

/// From one line to the next.
const COLUMN: Pixels = px(11.0);
const LINE: Pixels = px(1.0);
/// The curve of a line between a commit and another column.
const TURN: Pixels = COLUMN;
/// Each of the two curves of a line that moves over.
const SMALL_TURN: Pixels = px(5.0);
/// How far the handles of a curve reach to its corner, so that it is part of a circle.
const ROUND: f32 = 0.552;
const DOT: Pixels = px(8.0);
/// Around the dot of a merge.
const RING: Pixels = px(11.0);
const HOLLOW: Pixels = px(12.0);

/// How the dot of a commit looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Dot {
    Ordinary,
    /// A small one in a ring.
    Merge,
    /// A thick ring.
    CheckedOut,
}

/// How many columns fit into so much room.
pub(super) fn most(room: Pixels) -> usize {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "positive, and no screen is that wide"
    )]
    let most = (room / COLUMN - 1.0).max(1.0) as usize;
    most
}

/// The room for a row. Lines after so many columns share the last one, so that a wild
/// graph leaves room for the words.
pub(super) fn width(row: &GraphRow, most: usize) -> Pixels {
    COLUMN * (row.width().min(most) + 1)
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
        // Half of the thickness further, so that straight lines fill whole pixels.
        let middle = area.top() + (area.size.height / 2.0).floor() + LINE / 2.0;
        for line in &self.row.passing {
            self.pass(*line, area, middle, window);
        }
        let above = self.row.from_above.iter().map(|line| (line, area.top()));
        let below = self.row.parents.iter().map(|line| (line, area.bottom()));
        let mut lines: Vec<_> = above.chain(below).collect();
        // The farthest first, so that the others are drawn over the way they share.
        lines.sort_by_key(|(line, _)| Reverse(line.column));
        let dot = point(self.center(self.row.dot.column, area), middle);
        for (line, end) in lines {
            let end = point(self.center(line.column, area), end);
            if end.x == dot.x {
                let height = middle.min(end.y)..middle.max(end.y);
                self.straight(line.hue, end.x, height, window);
            } else {
                // Goes from the dot to the right, and then up or down.
                let mut path = PathBuilder::stroke(LINE);
                path.move_to(dot);
                let along = if end.y > dot.y { TURN } else { -TURN };
                path.line_to(point(end.x - TURN, dot.y));
                turn(
                    &mut path,
                    point(end.x - TURN, dot.y),
                    point(end.x, dot.y),
                    point(end.x, dot.y + along),
                );
                path.line_to(end);
                self.stroke(path, line.hue, window);
            }
        }
        self.paint_dot(dot, window);
    }

    /// Goes from top to bottom, and in the middle over to its new column.
    fn pass(&self, line: Passing, area: Bounds<Pixels>, middle: Pixels, window: &mut Window) {
        let [from, to] = [line.from, line.to].map(|column| self.center(column, area));
        if from == to {
            self.straight(line.hue, from, area.top()..area.bottom(), window);
            return;
        }
        let mut path = PathBuilder::stroke(LINE);
        path.move_to(point(from, area.top()));
        let start = point(from, middle - SMALL_TURN);
        let end = point(from - SMALL_TURN, middle);
        path.line_to(start);
        turn(&mut path, start, point(from, middle), end);
        let start = point(to + SMALL_TURN, middle);
        let end = point(to, middle + SMALL_TURN);
        path.line_to(start);
        turn(&mut path, start, point(to, middle), end);
        path.line_to(point(to, area.bottom()));
        self.stroke(path, line.hue, window);
    }

    fn straight(&self, hue: Hue, x: Pixels, height: Range<Pixels>, window: &mut Window) {
        let left = x - LINE / 2.0;
        let area = Bounds::from_corners(point(left, height.start), point(left + LINE, height.end));
        window.paint_quad(fill(area, self.color(hue)));
    }

    fn stroke(&self, path: PathBuilder, hue: Hue, window: &mut Window) {
        match path.build() {
            Ok(path) => window.paint_path(path, self.color(hue)),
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
            Dot::Merge => {
                circle(RING, ground, LINE);
                circle(DOT / 2.0 + LINE, color, px(0.0));
            }
            Dot::CheckedOut => circle(HOLLOW, ground, LINE * 2.0),
        }
    }

    fn center(&self, column: usize, area: Bounds<Pixels>) -> Pixels {
        let column = column.min(self.most.saturating_sub(1));
        area.left() + COLUMN * (column + 1) + LINE / 2.0
    }

    fn color(&self, hue: Hue) -> Hsla {
        // There are as many of both.
        let vein = Vein::ALL.get(hue.index()).copied().unwrap_or(Vein::Jade);
        self.palette.vein(vein).hsla()
    }
}

/// A quarter of a circle. The path is at `start` already.
fn turn(path: &mut PathBuilder, start: Point<Pixels>, corner: Point<Pixels>, end: Point<Pixels>) {
    let handle = |from: Point<Pixels>| from + (corner - from) * ROUND;
    path.cubic_bezier_to(end, handle(start), handle(end));
}
