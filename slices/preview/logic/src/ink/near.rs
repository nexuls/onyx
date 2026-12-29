//! Whether something that moves over a slide touches what is drawn there.
//!
//! The eraser of a guest comes from another computer and may jump about over thousands of
//! lines. So each part of its way is looked at once, however long it is.

use super::{LINE, Mark, Spot};

/// A straight part of a way.
#[derive(Clone, Copy)]
struct Part(Spot, Spot);

impl Part {
    /// Whether the two are so near that it is worth to look closely.
    fn may_reach(self, other: Self, reach: f32) -> bool {
        let is_apart = |a: f32, b: f32, c: f32, d: f32| {
            a.max(b) + reach < c.min(d) || c.max(d) + reach < a.min(b)
        };
        !is_apart(self.0.x, self.1.x, other.0.x, other.1.x)
            && !is_apart(self.0.y, self.1.y, other.0.y, other.1.y)
    }

    fn crosses(self, other: Self) -> bool {
        // On which side of the line through `a` and `b` something is.
        let side =
            |Self(a, b): Self, c: Spot| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        side(self, other.0) * side(self, other.1) < 0.0
            && side(other, self.0) * side(other, self.1) < 0.0
    }

    fn reaches(self, other: Self, reach: f32) -> bool {
        self.may_reach(other, reach)
            && (self.crosses(other)
                || from_line(self.0, other) <= reach
                || from_line(self.1, other) <= reach
                || from_line(other.0, self) <= reach
                || from_line(other.1, self) <= reach)
    }
}

impl Mark {
    /// Whether something round touches it on its way from one place to another.
    pub(super) fn is_touched(&self, (from, to): (Spot, Spot), reach: f32) -> bool {
        let way = Part(from, to);
        let touches = |line: &[Spot], reach| match line {
            [only] => way.reaches(Part(*only, *only), reach),
            line => line
                .windows(2)
                .any(|ends| way.reaches(Part(ends[0], ends[1]), reach)),
        };
        match self {
            Self::Text {
                at, height, length, ..
            } => {
                let (right, bottom) = (at.x + length.max(0.0), at.y + height * LINE);
                let is_in = |spot: Spot| {
                    (at.x..=right).contains(&spot.x) && (at.y..=bottom).contains(&spot.y)
                };
                let corner = |x, y| Spot { x, y };
                let edge = [
                    *at,
                    corner(right, at.y),
                    corner(right, bottom),
                    corner(at.x, bottom),
                    *at,
                ];
                is_in(from) || touches(&edge, reach)
            }
            Self::Stroke { points, pen } => touches(points, reach + pen.width / 2.0),
            Self::Shape { pen, .. } => {
                let reach = reach + pen.width / 2.0;
                self.lines().iter().any(|line| touches(line, reach))
            }
        }
    }
}

/// How far a spot is from a line between two others.
fn from_line(spot: Spot, Part(a, b): Part) -> f32 {
    let (x, y) = (b.x - a.x, b.y - a.y);
    let square = x * x + y * y;
    let along = if square > 0.0 {
        (((spot.x - a.x) * x + (spot.y - a.y) * y) / square).clamp(0.0, 1.0)
    } else {
        0.0
    };
    spot.distance(Spot {
        x: a.x + along * x,
        y: a.y + along * y,
    })
}

#[cfg(test)]
mod tests {
    use super::super::{Ink, Pen};
    use super::*;
    use crate::Hue;

    const fn at(x: f32, y: f32) -> Spot {
        Spot { x, y }
    }

    const PEN: Pen = Pen {
        hue: Hue::Red,
        width: 2.0,
    };

    fn line(points: &[Spot]) -> Mark {
        Mark::Stroke {
            points: points.to_vec(),
            pen: PEN,
        }
    }

    #[test]
    fn a_quick_eraser_leaves_nothing_on_its_way() {
        let across = line(&[at(50.0, 0.0), at(50.0, 100.0)]);
        let dot = line(&[at(30.0, 55.0)]);
        let far = line(&[at(50.0, 70.0), at(90.0, 70.0)]);
        let way = (at(0.0, 50.0), at(100.0, 50.0));
        assert!(across.is_touched(way, 1.0));
        assert!(dot.is_touched(way, 4.0) && !dot.is_touched(way, 3.0));
        assert!(!far.is_touched(way, 10.0) && far.is_touched(way, 19.0));
        let words = Mark::Text {
            at: at(40.0, 40.0),
            words: "here".into(),
            hue: Hue::Blue,
            height: 16.0,
            length: 20.0,
        };
        assert!(words.is_touched(way, 0.0));
        let inside = at(45.0, 45.0);
        assert!(words.is_touched((inside, inside), 0.0));
        assert!(!words.is_touched((at(0.0, 0.0), at(100.0, 0.0)), 30.0));
    }

    /// What was drawn has a weight, so that somebody can be told that it is enough.
    #[test]
    fn everything_drawn_has_a_weight() {
        let mut ink = Ink::default();
        assert_eq!(ink.weight(), 0);
        ink.add(0, line(&[at(0.0, 0.0); 100]));
        ink.add(7, line(&[at(0.0, 0.0)]));
        assert!(ink.weight() > 101);
        ink.clear_all();
        assert_eq!(ink.weight(), 0);
    }
}
