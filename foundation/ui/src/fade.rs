//! [`scroll_fade`] and [`edge_fade`]: let content fade out where it goes on beyond an edge.
//!
//! A hard cut looks like the end of a list. The fade is as long as the way that is
//! left to scroll, up to a limit, so it is gone when an edge is reached.

use gpui_kit::prelude::*;
use gpui_kit::{
    App, Axis, Bounds, Hsla, IntoElement, Pixels, ScrollHandle, canvas, fill, linear_color_stop,
    linear_gradient, point, px, size,
};

/// The longest a fade gets.
const LONGEST: Pixels = px(24.0);
/// How much of the surface covers the content, from the edge inwards. Soft at both
/// ends, so that neither shows as a line.
const CURVE: [f32; 5] = [1.0, 0.844, 0.5, 0.156, 0.0];

/// Covers the edges of a scrolled area. Put it into the parent of what `handle`
/// scrolls, after it, and before a scrollbar. `surface` is the colour behind the
/// content. The parent has to be `relative`.
#[must_use]
pub fn scroll_fade(handle: &ScrollHandle, axis: Axis, surface: Hsla) -> impl IntoElement + use<> {
    let handle = handle.clone();
    edge_fade(axis, surface, move |_| {
        let (offset, most) = (handle.offset(), handle.max_offset());
        // Counts down from 0 while the content moves, to `most` below it.
        let (offset, most) = match axis {
            Axis::Horizontal => (offset.x, most.x),
            Axis::Vertical => (offset.y, most.y),
        };
        (-offset, most + offset)
    })
}

/// The same for what scrolls without a `ScrollHandle`. `beyond` tells how far the
/// content goes on before the start and after the end of the area.
pub fn edge_fade(
    axis: Axis,
    surface: Hsla,
    beyond: impl FnOnce(&App) -> (Pixels, Pixels) + 'static,
) -> impl IntoElement {
    // Drawn with the content, whose position is known only then. It takes no
    // part in clicks.
    canvas(
        |_, _, _| {},
        move |bounds, (), window, cx| {
            let (start, end) = beyond(cx);
            for (left, at_end) in [(start, false), (end, true)] {
                for (part, from, to) in parts(bounds, axis, length(left), at_end) {
                    let angle = match axis {
                        Axis::Horizontal => 90.0,
                        Axis::Vertical => 180.0,
                    };
                    let stop = |at, amount| linear_color_stop(surface.opacity(amount), at);
                    let shade = linear_gradient(angle, stop(0.0, from), stop(1.0, to));
                    window.paint_quad(fill(part, shade));
                }
            }
        },
    )
    .absolute()
    .inset_0()
}

/// How long a fade is, with so much `left` to scroll. It is less than nothing while
/// the content is pulled beyond its end.
fn length(left: Pixels) -> Pixels {
    left.clamp(px(0.0), LONGEST).floor()
}

/// The pieces of one fade, each with its strength at its start and its end. A
/// gradient has only two colours, so a curve takes several.
fn parts(
    bounds: Bounds<Pixels>,
    axis: Axis,
    length: Pixels,
    at_end: bool,
) -> impl Iterator<Item = (Bounds<Pixels>, f32, f32)> {
    let steps = CURVE.windows(2).zip([0.0, 0.25, 0.5, 0.75]);
    steps.filter_map(move |(strength, at)| {
        // Whole pixels, or a line would show between two pieces.
        let from = (length * at).round();
        let to = (length * (at + 0.25)).round();
        if to <= from {
            return None;
        }
        let (whole, from, to, first, last) = match axis {
            Axis::Horizontal => (bounds.size.width, from, to, strength[0], strength[1]),
            Axis::Vertical => (bounds.size.height, from, to, strength[0], strength[1]),
        };
        let (from, to, first, last) = if at_end {
            (whole - to, whole - from, last, first)
        } else {
            (from, to, first, last)
        };
        let part = match axis {
            Axis::Horizontal => Bounds::new(
                bounds.origin + point(from, px(0.0)),
                size(to - from, bounds.size.height),
            ),
            Axis::Vertical => Bounds::new(
                bounds.origin + point(px(0.0), from),
                size(bounds.size.width, to - from),
            ),
        };
        Some((part, first, last))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fade_is_as_long_as_the_way_that_is_left() {
        assert_eq!(length(px(0.0)), px(0.0));
        assert_eq!(length(px(10.5)), px(10.0));
        assert_eq!(length(px(100.0)), LONGEST);
        assert_eq!(length(px(-4.0)), px(0.0));
    }

    #[test]
    fn pieces_touch_and_are_strongest_at_the_edge() {
        let bounds = Bounds::new(point(px(10.0), px(20.0)), size(px(50.0), px(200.0)));
        for length in [24.0, 7.0, 1.0] {
            let start: Vec<_> = parts(bounds, Axis::Vertical, px(length), false).collect();
            assert_eq!(start[0].0.top(), px(20.0));
            assert!((start[0].1 - 1.0).abs() < f32::EPSILON || length < 2.0);
            let sum: Pixels = start.iter().map(|part| part.0.size.height).sum();
            assert_eq!(sum, px(length));
            for pair in start.windows(2) {
                assert_eq!(pair[0].0.bottom(), pair[1].0.top());
            }
            let end: Vec<_> = parts(bounds, Axis::Vertical, px(length), true).collect();
            assert_eq!(end[0].0.bottom(), px(220.0));
        }
    }
}
