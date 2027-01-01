//! [`Wheel`]: where the rings are on the screen, and the outline of each piece.

use std::f32::consts::{FRAC_PI_2, TAU};

use gpui_kit::{Bounds, Path, PathBuilder, Pixels, Point, point, px};
use onyx_usage::{Rings, Segment};

/// Around the whole circle.
const MARGIN: Pixels = px(4.0);
/// Between two pieces.
const GAP: f32 = 1.5;
/// How much of the radius is left in the middle, for the size.
const HOLE: f32 = 0.28;
/// With fewer rings each would be too thick to look like one.
const FEWEST: usize = 3;

/// What lies at a place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Hit {
    /// The middle.
    Hole,
    /// A ring, and where on it in turns.
    Ring(usize, f64),
    /// Nothing.
    Outside,
}

/// See the module's description.
#[derive(Clone, Copy, Debug)]
pub(super) struct Wheel {
    middle: Point<Pixels>,
    hole: f32,
    thick: f32,
}

impl Wheel {
    #[expect(clippy::cast_precision_loss, reason = "there are only a few rings")]
    pub(super) fn new(place: Bounds<Pixels>, rings: &Rings) -> Self {
        let outermost = rings.segments().iter().map(|it| it.ring + 1).max();
        let count = outermost.unwrap_or(0).max(FEWEST);
        let radius = place.size.width.min(place.size.height) / 2.0 - MARGIN;
        let radius = f32::from(radius).max(0.0);
        let hole = radius * HOLE;
        Self {
            middle: place.center(),
            hole,
            thick: (radius - hole) / count as f32,
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "it is not negative, and no screen is that large"
    )]
    pub(super) fn at(&self, place: Point<Pixels>) -> Hit {
        let from = place - self.middle;
        let (x, y) = (f32::from(from.x), f32::from(from.y));
        let distance = x.hypot(y);
        if distance < self.hole {
            return Hit::Hole;
        }
        if self.thick <= 0.0 {
            return Hit::Outside;
        }
        let turn = f64::from((y.atan2(x) + FRAC_PI_2) / TAU).rem_euclid(1.0);
        Hit::Ring(((distance - self.hole) / self.thick) as usize, turn)
    }

    /// The outline of a piece. `None` if it is too thin to be drawn.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "pixels need no more digits"
    )]
    pub(super) fn outline(&self, piece: &Segment) -> Option<Path> {
        let inner = self.hole + self.thick * piece.ring as f32;
        let outer = inner + self.thick - GAP;
        if outer <= inner {
            return None;
        }
        let (start, sweep) = (piece.start as f32 * TAU, piece.sweep as f32 * TAU);
        // The gap is as wide inside as outside, so it takes another angle there.
        let edge = |radius: f32| {
            let gap = (GAP / radius).min(sweep * 0.4);
            // One piece alone goes all around.
            let gap = if piece.sweep > 0.9999 { 0.0 } else { gap };
            (start + gap / 2.0, start + sweep - gap / 2.0)
        };
        let ((far_start, far_end), (near_start, near_end)) = (edge(outer), edge(inner));
        let on = |radius: f32, angle: f32| {
            let (sin, cos) = (angle - FRAC_PI_2).sin_cos();
            self.middle + point(px(cos * radius), px(sin * radius))
        };
        let mut path = PathBuilder::fill();
        path.move_to(on(outer, far_start));
        let arcs = [(outer, far_start, far_end), (inner, near_end, near_start)];
        for (at, (radius, from, to)) in arcs.into_iter().enumerate() {
            if at == 1 {
                path.line_to(on(inner, near_end));
            }
            // An arc of more than half a turn would not know its way.
            for part in 1..=3 {
                let angle = from + (to - from) * part as f32 / 3.0;
                let radii = point(px(radius), px(radius));
                path.arc_to(radii, px(0.0), false, to > from, on(radius, angle));
            }
        }
        path.close();
        path.build().ok()
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::size;

    use super::*;

    #[test]
    fn places_are_found_on_the_rings() {
        let wheel = Wheel {
            middle: point(px(100.0), px(100.0)),
            hole: 20.0,
            thick: 10.0,
        };
        let at = |x, y| wheel.at(point(px(x), px(y)));
        assert_eq!(at(110.0, 110.0), Hit::Hole);
        let near = |hit, ring, turn: f64| matches!(hit, Hit::Ring(a, b) if a == ring && (b - turn).abs() < 1e-3);
        // Up, right, down, left.
        assert!(near(at(100.0, 75.0), 0, 0.0));
        assert!(near(at(135.0, 100.0), 1, 0.25));
        assert!(near(at(100.0, 145.0), 2, 0.5));
        assert!(near(at(75.0, 100.0), 0, 0.75));
    }

    #[test]
    fn pieces_can_be_drawn_in_any_size() {
        let place = Bounds::new(Point::default(), size(px(300.0), px(200.0)));
        let wheel = Wheel {
            middle: place.center(),
            hole: 20.0,
            thick: 20.0,
        };
        for sweep in [0.0015, 0.3, 0.7, 1.0] {
            let piece = Segment {
                node: onyx_usage::UsageTree::ROOT,
                ring: 1,
                start: 0.0,
                sweep,
                branch: 0,
            };
            assert!(wheel.outline(&piece).is_some(), "{sweep}");
        }
    }
}
