//! [`Shelf`]: where each page of a document lies, one below the other.
//!
//! Lengths are in pixels of the interface, from the upper left corner of everything, and
//! those on a page in points.

use std::ops::Range;

use self::fit::{LARGEST, REAL, SMALLEST, STEP, scale};
pub use self::fit::{Layout, Nearer, Zoom};
use super::{Area, PageSize, Place};

mod fit;

/// Between two pages, and around all of them.
const GAP: f32 = 12.0;

/// Pages in a certain size, for a certain room.
#[derive(Clone, Debug, PartialEq)]
pub struct Shelf {
    layout: Layout,
    scale: f32,
    size: (f32, f32),
    /// The number of the first page that is laid out here.
    first: usize,
    pages: Vec<Area>,
}

impl Shelf {
    /// Puts pages into a room of this width and height. Unless all of them are shown, it is
    /// those with `page`.
    #[must_use]
    pub fn new(
        pages: &[PageSize],
        (layout, page): (Layout, usize),
        zoom: Zoom,
        room: (f32, f32),
    ) -> Self {
        let shown = layout.with(page, pages.len());
        let first = shown.start;
        let sizes = pages.get(shown).unwrap_or_default();
        let scale = scale(sizes, layout, zoom, room);
        let sizes = sizes
            .iter()
            .map(|page| ((page.width * scale).round(), (page.height * scale).round()));
        let (size, pages) = match layout {
            Layout::All => below(sizes, room),
            Layout::One | Layout::Two => beside(sizes, room),
        };
        Self {
            layout,
            scale,
            size,
            first,
            pages,
        }
    }

    /// The pages that are laid out here.
    #[must_use]
    pub const fn shown(&self) -> Range<usize> {
        self.first..self.first + self.pages.len()
    }

    /// Pixels for each point.
    #[must_use]
    pub const fn scale(&self) -> f32 {
        self.scale
    }

    /// The scale in percent of the real size.
    #[must_use]
    pub fn percent(&self) -> f32 {
        (self.scale / REAL * 100.0).round()
    }

    /// A step nearer, or further away.
    #[must_use]
    pub fn step(&self, is_nearer: Nearer) -> Zoom {
        self.by(match is_nearer {
            Nearer::Yes => STEP,
            Nearer::No => STEP.recip(),
        })
    }

    /// Another scale, as many times as large.
    #[must_use]
    pub fn by(&self, factor: f32) -> Zoom {
        Zoom::Scale((self.scale * factor).clamp(SMALLEST, LARGEST))
    }

    /// Width and height of everything.
    #[must_use]
    pub const fn size(&self) -> (f32, f32) {
        self.size
    }

    /// Where a page lies. One that is not here has no size.
    #[must_use]
    pub fn page(&self, number: usize) -> Area {
        let here = number.checked_sub(self.first);
        let area = here.and_then(|here| self.pages.get(here));
        area.copied().unwrap_or_default()
    }

    /// The pages between two heights.
    #[must_use]
    pub fn visible(&self, from: f32, to: f32) -> Range<usize> {
        if self.layout != Layout::All {
            return self.shown();
        }
        let first = self.at(from);
        first..self.pages.partition_point(|page| page.top < to).max(first)
    }

    /// The page at a height, or the nearest one. The first of two that lie side by side.
    #[must_use]
    pub fn at(&self, height: f32) -> usize {
        if self.layout != Layout::All {
            return self.first;
        }
        let below = self.pages.partition_point(|page| page.top <= height + GAP);
        below.saturating_sub(1)
    }

    /// The nearest page to a point, and the point on it.
    #[must_use]
    pub fn point(&self, (across, down): (f32, f32)) -> (usize, (f32, f32)) {
        let mut number = self.at(down);
        if self.layout == Layout::Two && self.pages.len() > 1 {
            let is_right = across > self.page(number + 1).left - GAP / 2.0;
            number += usize::from(is_right);
        }
        let page = self.page(number);
        let on_page = (across - page.left, down - page.top);
        (number, (on_page.0 / self.scale, on_page.1 / self.scale))
    }

    /// The page that shows most of itself between two heights, and the first of several. One
    /// that fills the room counts as seen, however high it is.
    #[must_use]
    pub fn most_seen(&self, from: f32, to: f32) -> usize {
        let mut best = (self.at(from), 0.0);
        for number in self.visible(from, to) {
            let page = self.page(number);
            let seen = page.bottom.min(to) - page.top.max(from);
            let seen = seen / (page.bottom - page.top).min(to - from).max(1.0);
            // Nobody sees so small a difference. Of two side by side, it is the first.
            if self.layout == Layout::All && seen > best.1 + 0.005 {
                best = (number, seen);
            }
        }
        best.0
    }

    /// Where a point lies after the pages got another size. What is beside the pages stays
    /// as wide as it is. Both have to show the page.
    #[must_use]
    pub fn follow(&self, (across, down): (f32, f32), to: &Self) -> (f32, f32) {
        let (number, _) = self.point((across, down));
        let (before, after) = (self.page(number), to.page(number));
        let growth = to.scale / self.scale;
        let along = |at: f32, from: (f32, f32), new: f32| {
            let inside = at.clamp(from.0, from.1.max(from.0));
            (inside - from.0).mul_add(growth, new) + (at - inside)
        };
        (
            along(across, (before.left, before.right), after.left),
            along(down, (before.top, before.bottom), after.top),
        )
    }

    /// Where a point of a page lies.
    #[must_use]
    pub fn place(&self, page: usize, (across, down): (f32, f32)) -> (f32, f32) {
        let area = self.page(page);
        (
            across.mul_add(self.scale, area.left),
            down.mul_add(self.scale, area.top),
        )
    }

    /// The height to begin at, to see a place first.
    #[must_use]
    pub fn height_of(&self, place: Place) -> f32 {
        let page = self.page(place.page);
        let down = (place.top * self.scale).min(page.bottom - page.top);
        page.top + down - GAP
    }
}

/// One below the other, each in the middle. Also gives the size of everything.
fn below(
    sizes: impl Iterator<Item = (f32, f32)> + Clone,
    room: (f32, f32),
) -> ((f32, f32), Vec<Area>) {
    let widest = sizes.clone().map(|(width, _)| width).fold(1.0, f32::max);
    let all = 2.0f32.mul_add(GAP, widest).max(room.0);
    // Many small roundings would add up.
    let mut next = f64::from(GAP);
    let pages = sizes.map(|(width, height)| {
        let (left, top) = (((all - width) / 2.0).round(), short(next));
        next += f64::from(height + GAP);
        Area {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    });
    let pages: Vec<_> = pages.collect();
    ((all, short(next)), pages)
}

/// Side by side in the middle of the room, as far as they fit into it.
fn beside(
    sizes: impl Iterator<Item = (f32, f32)> + Clone,
    room: (f32, f32),
) -> ((f32, f32), Vec<Area>) {
    let width = sizes.clone().map(|(width, _)| width + GAP).sum::<f32>() + GAP;
    let highest = sizes.clone().map(|(_, height)| height).fold(1.0, f32::max);
    let all = (width.max(room.0), 2.0f32.mul_add(GAP, highest).max(room.1));
    let mut next = ((all.0 - width) / 2.0).round() + GAP;
    let pages = sizes.map(|(width, height)| {
        let (left, top) = (next, ((all.1 - height) / 2.0).round());
        next += width + GAP;
        Area {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    });
    let pages = pages.collect();
    (all, pages)
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a whole pixel more or less matters to nobody that far down"
)]
const fn short(length: f64) -> f32 {
    length as f32
}

#[cfg(test)]
mod tests;
