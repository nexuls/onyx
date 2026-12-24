//! [`Lattice`]: where entries lie on the page, and which of them a box touches.
//!
//! Only entries on screen are ever drawn, but a box can reach far beyond that
//! while the page scrolls. So the entries it touches are calculated, and never
//! asked from what was drawn.

use std::ops::Range;

/// A point on the page, in pixels right and down from its first entry.
pub type PagePoint = (f32, f32);

/// Entries in lines of equal height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lattice {
    count: usize,
    lines: Track,
    /// `None` when an entry takes a whole line. Then it does not matter how far
    /// to the side a point is.
    columns: Option<(usize, Track)>,
}

/// One direction: cells of equal size with a gap after each.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Track {
    /// From the start of a cell to the start of the next.
    pub step: f32,
    /// The part of a step that belongs to no cell.
    pub gap: f32,
}

impl Track {
    /// The cells touched between two points, of `count` in total.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "converting to a position cuts off at zero, as intended"
    )]
    fn touched(self, from: f32, to: f32, count: usize) -> Range<usize> {
        if to < 0.0 {
            return 0..0;
        }
        let first = ((from + self.gap) / self.step) as usize;
        let end = (to / self.step) as usize + 1;
        // Between two cells the first lies after the end.
        first.min(count)..end.min(count).max(first.min(count))
    }
}

impl Lattice {
    /// One entry in each line.
    #[must_use]
    pub fn list(count: usize, lines: Track) -> Self {
        Self {
            count,
            lines,
            columns: None,
        }
    }

    /// Several entries beside each other.
    #[must_use]
    pub fn grid(count: usize, lines: Track, columns: usize, across: Track) -> Self {
        Self {
            count,
            lines,
            columns: Some((columns.max(1), across)),
        }
    }

    /// The entry at a point, if it is not in a gap or beyond the last one.
    #[must_use]
    pub fn at(&self, point: PagePoint) -> Option<usize> {
        self.touched(point, point).first().copied()
    }

    /// The entries that the box between two corners touches, from the corner
    /// `from` towards the corner `to`.
    #[must_use]
    pub fn touched(&self, from: PagePoint, to: PagePoint) -> Vec<usize> {
        let (per_line, across) = match self.columns {
            None => (1, 0..1),
            Some((columns, track)) => {
                let (left, right) = (from.0.min(to.0), from.0.max(to.0));
                (columns, track.touched(left, right, columns))
            }
        };
        let (top, bottom) = (from.1.min(to.1), from.1.max(to.1));
        let lines = self.count.div_ceil(per_line);
        let lines = self.lines.touched(top, bottom, lines);
        let mut touched: Vec<_> = lines
            .flat_map(|line| across.clone().map(move |column| line * per_line + column))
            // The last line may not be full.
            .filter(|position| *position < self.count)
            .collect();
        if to.1 < from.1 {
            touched.reverse();
        }
        touched
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTHING: [usize; 0] = [];
    const LINES: Track = Track {
        step: 30.0,
        gap: 0.0,
    };

    /// Ten tiles of 90 by 40 with gaps of 10, four in a line.
    fn grid() -> Lattice {
        let lines = Track {
            step: 50.0,
            gap: 10.0,
        };
        let across = Track {
            step: 100.0,
            gap: 10.0,
        };
        Lattice::grid(10, lines, 4, across)
    }

    #[test]
    fn a_list_only_looks_at_the_height() {
        let list = Lattice::list(5, LINES);
        assert_eq!(list.touched((-50.0, 35.0), (-20.0, 95.0)), [1, 2, 3]);
        // Upwards the last one is again where the pointer is.
        assert_eq!(list.touched((0.0, 95.0), (9.0, 35.0)), [3, 2, 1]);
        assert_eq!(list.touched((0.0, -20.0), (9.0, -5.0)), NOTHING);
        assert_eq!(list.touched((0.0, 151.0), (9.0, 999.0)), NOTHING);
        assert_eq!(list.touched((0.0, 140.0), (9.0, 999.0)), [4]);
    }

    #[test]
    fn a_grid_looks_at_both_directions() {
        let grid = grid();
        assert_eq!(grid.touched((150.0, 20.0), (250.0, 60.0)), [1, 2, 5, 6]);
        // Touching the gaps alone chooses nothing.
        assert_eq!(grid.touched((92.0, 0.0), (98.0, 200.0)), NOTHING);
        assert_eq!(grid.touched((0.0, 42.0), (400.0, 48.0)), NOTHING);
        // The last line holds two.
        assert_eq!(grid.touched((0.0, 105.0), (400.0, 110.0)), [8, 9]);
        assert_eq!(grid.touched((410.0, 0.0), (500.0, 200.0)), NOTHING);
    }

    #[test]
    fn a_point_belongs_to_one_entry_at_most() {
        assert_eq!(Lattice::list(5, LINES).at((3.0, 30.0)), Some(1));
        assert_eq!(Lattice::list(5, LINES).at((3.0, 150.0)), None);
        assert_eq!(grid().at((105.0, 55.0)), Some(5));
        assert_eq!(grid().at((95.0, 55.0)), None);
        assert_eq!(Lattice::list(0, LINES).at((3.0, 3.0)), None);
    }
}
