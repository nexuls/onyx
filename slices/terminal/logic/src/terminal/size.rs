//! [`ScreenSize`]: how much fits on the screen of a terminal.

use alacritty_terminal::event::WindowSize;
use alacritty_terminal::grid::Dimensions;

/// How much fits on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenSize {
    columns: u16,
    rows: u16,
    /// The size of a cell in pixels, for programs that show pictures.
    cell: (u16, u16),
}

impl ScreenSize {
    /// As many as fit, but never less than a program can bear.
    #[must_use]
    pub fn new(columns: usize, rows: usize, cell: (u16, u16)) -> Self {
        // A screen of thousands would only be a mistake, and takes much memory.
        let fit =
            |count: usize, least: u16| u16::try_from(count).unwrap_or(1000).clamp(least, 1000);
        Self {
            columns: fit(columns, 2),
            rows: fit(rows, 1),
            cell,
        }
    }

    pub(super) const fn window(self) -> WindowSize {
        WindowSize {
            num_lines: self.rows,
            num_cols: self.columns,
            cell_width: self.cell.0,
            cell_height: self.cell.1,
        }
    }
}

impl Dimensions for ScreenSize {
    fn total_lines(&self) -> usize {
        self.screen_lines()
    }

    fn screen_lines(&self) -> usize {
        self.rows.into()
    }

    fn columns(&self) -> usize {
        self.columns.into()
    }
}
