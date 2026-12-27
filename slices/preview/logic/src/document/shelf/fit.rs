//! How pages are laid out, and which size fits.

use std::ops::Range;

use super::{GAP, PageSize};

/// An inch has 72 points, and 96 pixels at 100 percent.
pub(super) const REAL: f32 = 96.0 / 72.0;
pub(super) const SMALLEST: f32 = 0.1 * REAL;
pub(super) const LARGEST: f32 = 8.0 * REAL;
pub(super) const STEP: f32 = 1.2;
/// How much of the width pages take at first. Letters up to the edge are hard to read.
const USUAL: f32 = 0.88;

/// How large the pages are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Zoom {
    /// A bit smaller than the room, with some of it at both sides.
    #[default]
    Usual,
    /// The widest page fills the room from left to right.
    Width,
    /// A whole page can be seen.
    Page,
    /// Pixels for each point.
    Scale(f32),
}

impl Zoom {
    /// As large as on paper.
    pub const REAL: Self = Self::Scale(REAL);
}

/// Which pages can be seen without turning.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layout {
    /// All of them, one below the other.
    #[default]
    All,
    /// One at a time.
    One,
    /// Two side by side, as in an open book.
    Two,
}

impl Layout {
    /// The pages that are shown together with one of them.
    pub(super) fn with(self, page: usize, count: usize) -> Range<usize> {
        let page = page.min(count.saturating_sub(1));
        match self {
            Self::All => 0..count,
            Self::One => page..(page + 1).min(count),
            Self::Two => page - page % 2..(page - page % 2 + 2).min(count),
        }
    }
}

/// Pixels for each point. Only the pages that are laid out count: a large one elsewhere must
/// not make the others small.
pub(super) fn scale(pages: &[PageSize], layout: Layout, zoom: Zoom, room: (f32, f32)) -> f32 {
    let most = |length: fn(&PageSize) -> f32| pages.iter().map(length).fold(1.0, f32::max);
    let (widest, highest) = (most(|page| page.width), most(|page| page.height));
    let side_by_side: f32 = if layout == Layout::Two { 2.0 } else { 1.0 };
    let width = (side_by_side + 1.0).mul_add(-GAP, room.0) / (widest * side_by_side);
    let height = 2.0f32.mul_add(-GAP, room.1) / highest;
    let scale = match zoom {
        Zoom::Usual => width * USUAL,
        Zoom::Width => width,
        Zoom::Page => width.min(height),
        Zoom::Scale(scale) => scale,
    };
    let scale = if scale.is_finite() { scale } else { REAL };
    scale.clamp(SMALLEST, LARGEST)
}

/// Which way to zoom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nearer {
    /// Everything gets larger.
    Yes,
    /// Everything gets smaller.
    No,
}
