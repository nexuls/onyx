//! Chooses text on the screen, to copy it.

use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};

use super::Terminal;

/// A place on the screen, as the mouse finds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    /// The line, from the top.
    pub row: usize,
    /// The column.
    pub column: usize,
    /// Whether it is in the right half of the cell. A character is chosen only
    /// if the mouse passed its middle.
    pub right_half: bool,
}

/// How much is chosen at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectBy {
    /// Single characters.
    Character,
    /// Words, or whole paths and addresses.
    Word,
    /// Lines.
    Line,
}

impl Terminal {
    /// Begins to choose text, in place of what is chosen.
    pub fn select(&self, by: SelectBy, from: Place) {
        let mut screen = self.screen.lock();
        let kind = match by {
            SelectBy::Character => SelectionType::Simple,
            SelectBy::Word => SelectionType::Semantic,
            SelectBy::Line => SelectionType::Lines,
        };
        let (point, side) = point(from, screen.grid().display_offset(), &*screen);
        screen.selection = Some(Selection::new(kind, point, side));
    }

    /// Chooses everything up to a place.
    pub fn select_to(&self, to: Place) {
        let mut screen = self.screen.lock();
        let (point, side) = point(to, screen.grid().display_offset(), &*screen);
        if let Some(selection) = &mut screen.selection {
            selection.update(point, side);
        }
    }

    /// Chooses everything, also what is above the screen.
    pub fn select_everything(&self) {
        let mut screen = self.screen.lock();
        let first = Point::new(screen.topmost_line(), Column(0));
        let last = Point::new(screen.bottommost_line(), screen.last_column());
        let mut selection = Selection::new(SelectionType::Lines, first, Side::Left);
        selection.update(last, Side::Right);
        screen.selection = Some(selection);
    }

    /// The chosen text, if there is any.
    #[must_use]
    pub fn selected(&self) -> Option<String> {
        let text = self.screen.lock().selection_to_string();
        text.filter(|text| !text.is_empty())
    }
}

fn point(
    place: Place,
    below: usize,
    screen: &impl alacritty_terminal::grid::Dimensions,
) -> (Point, Side) {
    let row = place.row.min(screen.screen_lines() - 1);
    let below = i32::try_from(below).unwrap_or(0);
    let line = Line(i32::try_from(row).unwrap_or(0) - below);
    let column = Column(place.column).min(screen.last_column());
    let side = if place.right_half {
        Side::Right
    } else {
        Side::Left
    };
    (Point::new(line, column), side)
}
