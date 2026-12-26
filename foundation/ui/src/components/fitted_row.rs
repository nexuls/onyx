//! A line that shows as much as there is room for, and the most important first.
//!
//! What a part needs depends on its words and on the font, so it is measured and not
//! guessed. A part is shown whole or not at all, since half a number is misleading.
//! Only the most important one is shortened when not even that one fits.

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, AvailableSpace, Bounds, Pixels, Window, canvas, point, px, size};

/// Parts from both ends of a line towards its middle.
///
/// Every part has a rank, which has nothing to do with its place: the higher the
/// number, the earlier it is left out.
#[derive(Default, IntoElement)]
pub struct FittedRow {
    parts: Vec<Part>,
}

struct Part {
    side: Side,
    rank: u8,
    element: AnyElement,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

/// Between two parts.
const APART: Pixels = px(12.0);

impl FittedRow {
    /// A part after those that are already on the left.
    #[must_use]
    pub fn left(self, rank: u8, part: impl IntoElement) -> Self {
        self.with(Side::Left, rank, part)
    }

    /// A part after those that are already on the right. The last one is at the end.
    #[must_use]
    pub fn right(self, rank: u8, part: impl IntoElement) -> Self {
        self.with(Side::Right, rank, part)
    }

    fn with(mut self, side: Side, rank: u8, part: impl IntoElement) -> Self {
        self.parts.push(Part {
            side,
            rank,
            element: part.into_any_element(),
        });
        self
    }
}

impl RenderOnce for FittedRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        canvas(
            move |bounds, window, cx| place(self.parts, bounds, window, cx),
            |_, parts, window, cx| {
                for mut part in parts {
                    part.paint(window, cx);
                }
            },
        )
        .size_full()
    }
}

/// Puts the parts that fit where they belong.
fn place(
    mut parts: Vec<Part>,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let room = bounds.size.width;
    let whole = size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
    let measured = parts.iter_mut().map(|part| {
        let width = part.element.layout_as_root(whole, window, cx).width;
        (part.rank, width)
    });
    let measured: Vec<_> = measured.collect();
    let shown = fitting(&measured, room);
    let (mut left, mut right) = (bounds.left(), bounds.right());
    // Those on the right are placed from the end.
    let from_left = |(part, _): &(Part, bool)| part.side == Side::Left;
    let (lefts, rights): (Vec<_>, Vec<_>) = parts.into_iter().zip(shown).partition(from_left);
    let mut placed = Vec::new();
    for (mut part, shown) in lefts.into_iter().chain(rights.into_iter().rev()) {
        if !shown {
            continue;
        }
        let mut taken = part.element.layout_as_root(whole, window, cx);
        if taken.width > room {
            let narrow = size(AvailableSpace::Definite(room), AvailableSpace::MaxContent);
            taken = part.element.layout_as_root(narrow, window, cx);
        }
        let start = match part.side {
            Side::Left => left,
            Side::Right => right - taken.width,
        };
        let top = bounds.top() + ((bounds.size.height - taken.height) / 2.0).floor();
        part.element.prepaint_at(point(start, top), window, cx);
        match part.side {
            Side::Left => left = start + taken.width + APART,
            Side::Right => right = start - APART,
        }
        placed.push(part.element);
    }
    placed
}

/// Which parts are shown, by their ranks and widths. After the first one that does not
/// fit there are no others, so that nothing outlives something more important.
fn fitting(parts: &[(u8, Pixels)], room: Pixels) -> Vec<bool> {
    // Empty parts take no room, not even a gap.
    let some = |(_, (_, width)): &(usize, (u8, Pixels))| *width > px(0.0);
    let mut order: Vec<_> = parts.iter().copied().enumerate().filter(some).collect();
    order.sort_by_key(|(_, (rank, _))| *rank);
    let mut shown = vec![false; parts.len()];
    let mut taken = px(0.0);
    for (count, (position, (_, width))) in order.into_iter().enumerate() {
        taken += width;
        if count > 0 {
            taken += APART;
            if taken > room {
                break;
            }
        }
        if let Some(shown) = shown.get_mut(position) {
            *shown = true;
        }
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn check(parts: &[(u8, f32)], room: f32, wanted: &[usize]) {
        let parts: Vec<_> = parts
            .iter()
            .map(|(rank, width)| (*rank, px(*width)))
            .collect();
        let shown = fitting(&parts, px(room));
        let shown = shown.into_iter().enumerate().filter(|(_, shown)| *shown);
        let shown: Vec<_> = shown.map(|(position, _)| position).collect();
        assert_eq!(shown, wanted, "{room}");
    }

    #[test]
    fn the_least_important_part_goes_first() {
        let parts = [(1, 50.0), (3, 20.0), (0, 30.0), (2, 40.0)];
        // Three gaps.
        check(&parts, 176.0, &[0, 1, 2, 3]);
        check(&parts, 175.0, &[0, 2, 3]);
        check(&parts, 143.0, &[0, 2]);
        check(&parts, 91.0, &[2]);
        // Something is always shown.
        check(&parts, 5.0, &[2]);
        check(&[], 5.0, &[]);
    }

    #[test]
    fn nothing_outlives_something_more_important() {
        check(&[(0, 30.0), (1, 100.0), (2, 10.0)], 80.0, &[0]);
    }

    #[test]
    fn empty_parts_take_no_room() {
        check(&[(0, 0.0), (1, 30.0), (2, 0.0), (3, 30.0)], 72.0, &[1, 3]);
    }
}
