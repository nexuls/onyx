//! [`ColumnWidths`]: how wide the columns of a list are, and which of them have
//! room. The name takes whatever the others leave.

/// A column beside the name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    /// How large a file is.
    Size,
    /// When it last changed.
    Modified,
}

/// The widths the user chose, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnWidths {
    size: u16,
    modified: u16,
}

/// The columns that are shown, with their widths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Columns {
    /// The width of the size column.
    pub size: Option<u16>,
    /// The width of the date column.
    pub modified: Option<u16>,
}

/// A name with less room than this, together with its icon, is hard to tell from
/// others.
const LEAST_NAME: u16 = 212;
/// Narrower columns could not be caught again.
const LEAST: u16 = 48;
/// Nothing in a column is longer.
const MOST: u16 = 400;

impl Default for ColumnWidths {
    fn default() -> Self {
        Self {
            size: 88,
            modified: 136,
        }
    }
}

impl ColumnWidths {
    /// The width of a column, shown or not.
    #[must_use]
    pub const fn get(self, column: Column) -> u16 {
        match column {
            Column::Size => self.size,
            Column::Modified => self.modified,
        }
    }

    /// The same widths but for one, which gets the nearest that makes sense.
    #[must_use]
    pub fn with(mut self, column: Column, width: u16) -> Self {
        let width = width.clamp(LEAST, MOST);
        match column {
            Column::Size => self.size = width,
            Column::Modified => self.modified = width,
        }
        self
    }

    /// The same as [`with`](Self::with), for a column that is dragged in a list
    /// of this width. It stops before a column would have to go.
    #[must_use]
    pub fn drag(self, column: Column, width: u16, list: u16) -> Self {
        let other = match column {
            Column::Size => self.fitting(list).modified,
            Column::Modified => Some(self.size),
        };
        let room = list.saturating_sub(LEAST_NAME + other.unwrap_or_default());
        self.with(column, width.min(room))
    }

    /// The usual width for one column, and the others as they are.
    #[must_use]
    pub fn reset(self, column: Column) -> Self {
        self.with(column, Self::default().get(column))
    }

    /// The columns that a list of this width has room for. The date goes first,
    /// as it usually takes the most.
    #[must_use]
    pub fn fitting(self, list: u16) -> Columns {
        let room = list.saturating_sub(LEAST_NAME);
        Columns {
            size: (room >= self.size).then_some(self.size),
            modified: (room >= self.size + self.modified).then_some(self.modified),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_lists_keep_the_most_useful_columns() {
        let shown = |list| {
            let columns = ColumnWidths::default().fitting(list);
            (columns.size.is_some(), columns.modified.is_some())
        };
        assert_eq!(shown(800), (true, true));
        assert_eq!(shown(400), (true, false));
        assert_eq!(shown(250), (false, false));
    }

    #[test]
    fn dragging_never_drives_a_column_away() {
        for list in [300, 440, 800, 5000] {
            let before = ColumnWidths::default();
            let shown = before.fitting(list);
            for (column, is_shown) in [
                (Column::Size, shown.size.is_some()),
                (Column::Modified, shown.modified.is_some()),
            ] {
                for width in [0, 100, 1000, u16::MAX] {
                    if is_shown {
                        let after = before.drag(column, width, list).fitting(list);
                        assert_eq!(after.size.is_some(), shown.size.is_some());
                        assert_eq!(after.modified.is_some(), shown.modified.is_some());
                    }
                }
            }
        }
    }

    #[test]
    fn widths_stay_useful_and_go_back() {
        let wide = ColumnWidths::default().with(Column::Size, u16::MAX);
        assert_eq!(wide.get(Column::Size), MOST);
        assert_eq!(wide.with(Column::Size, 0).get(Column::Size), LEAST);
        assert_eq!(wide.reset(Column::Size), ColumnWidths::default());
    }
}
