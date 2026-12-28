//! [`ColumnWidths`]: how wide the columns of a list are, and which of them have
//! room. The name takes whatever the others leave.

/// A column beside the name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    /// What kind of file it is.
    Kind,
    /// How large a file is.
    Size,
    /// When it last changed.
    Modified,
}

/// What the user chose for one column. The width is kept while it is hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Choice {
    width: u16,
    is_wanted: bool,
}

/// The widths the user chose, in pixels, and which columns they want to see.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnWidths {
    kind: Choice,
    size: Choice,
    modified: Choice,
}

/// The columns that are shown, with their widths.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Columns {
    /// The width of the column with the kind of file.
    pub kind: Option<u16>,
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
        let column = |width, is_wanted| Choice { width, is_wanted };
        Self {
            kind: column(80, false),
            size: column(88, true),
            modified: column(136, true),
        }
    }
}

impl Column {
    /// All of them, in their order on screen.
    pub const ALL: [Self; 3] = [Self::Kind, Self::Size, Self::Modified];

    /// Which one stays longest when there is little room.
    const BY_USE: [Self; 3] = [Self::Size, Self::Modified, Self::Kind];
}

impl Columns {
    /// The width of a column, if it is shown.
    #[must_use]
    pub const fn get(self, column: Column) -> Option<u16> {
        match column {
            Column::Kind => self.kind,
            Column::Size => self.size,
            Column::Modified => self.modified,
        }
    }

    const fn get_mut(&mut self, column: Column) -> &mut Option<u16> {
        match column {
            Column::Kind => &mut self.kind,
            Column::Size => &mut self.size,
            Column::Modified => &mut self.modified,
        }
    }
}

impl ColumnWidths {
    const fn choice(&self, column: Column) -> Choice {
        match column {
            Column::Kind => self.kind,
            Column::Size => self.size,
            Column::Modified => self.modified,
        }
    }

    const fn choice_mut(&mut self, column: Column) -> &mut Choice {
        match column {
            Column::Kind => &mut self.kind,
            Column::Size => &mut self.size,
            Column::Modified => &mut self.modified,
        }
    }

    /// The width of a column, shown or not.
    #[must_use]
    pub const fn get(self, column: Column) -> u16 {
        self.choice(column).width
    }

    /// Whether the user wants to see a column. There may be no room for it.
    #[must_use]
    pub const fn is_wanted(self, column: Column) -> bool {
        self.choice(column).is_wanted
    }

    /// Shows a column from now on, or hides it.
    #[must_use]
    pub const fn show(mut self, column: Column, is_wanted: bool) -> Self {
        self.choice_mut(column).is_wanted = is_wanted;
        self
    }

    /// The same widths but for one, which gets the nearest that makes sense.
    #[must_use]
    pub fn with(mut self, column: Column, width: u16) -> Self {
        self.choice_mut(column).width = width.clamp(LEAST, MOST);
        self
    }

    /// The same as [`with`](Self::with), for a column that is dragged in a list
    /// of this width. It stops before a column would have to go.
    #[must_use]
    pub fn drag(self, column: Column, width: u16, list: u16) -> Self {
        let shown = self.fitting(list);
        let others = Column::ALL.into_iter().filter(|other| *other != column);
        let others: u16 = others.filter_map(|other| shown.get(other)).sum();
        let room = list.saturating_sub(LEAST_NAME + others);
        self.with(column, width.min(room))
    }

    /// The usual width for one column, and the others as they are.
    #[must_use]
    pub fn reset(self, column: Column) -> Self {
        self.with(column, Self::default().get(column))
    }

    /// The columns that a list of this width has room for. If one has to go, so do all that
    /// are of less use, or a smaller one would take its place while a window is resized.
    #[must_use]
    pub fn fitting(self, list: u16) -> Columns {
        let mut room = list.saturating_sub(LEAST_NAME);
        let mut columns = Columns::default();
        for column in Column::BY_USE {
            let Choice { width, is_wanted } = self.choice(column);
            if !is_wanted {
                continue;
            }
            let Some(rest) = room.checked_sub(width) else {
                break;
            };
            room = rest;
            *columns.get_mut(column) = Some(width);
        }
        columns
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
    fn only_wanted_columns_are_shown() {
        let usual = ColumnWidths::default();
        let all = usual.show(Column::Kind, true).fitting(800);
        assert_eq!(
            Column::ALL.map(|column| all.get(column).is_some()),
            [true; 3]
        );
        // The kind is the first to go.
        assert_eq!(usual.show(Column::Kind, true).fitting(440).kind, None);
        let one = usual.show(Column::Size, false).fitting(400);
        assert_eq!((one.size, one.modified), (None, Some(136)));
        // It comes back as wide as it was.
        let wide = usual.with(Column::Size, 200).show(Column::Size, false);
        assert_eq!(wide.show(Column::Size, true).fitting(800).size, Some(200));
    }

    #[test]
    fn dragging_never_drives_a_column_away() {
        for list in [300, 440, 800, 5000] {
            let before = ColumnWidths::default().show(Column::Kind, true);
            let shown = before.fitting(list);
            for column in Column::ALL {
                let is_shown = shown.get(column).is_some();
                for width in [0, 100, 1000, u16::MAX] {
                    if is_shown {
                        let after = before.drag(column, width, list).fitting(list);
                        // A narrower one can give room to another that had none.
                        let was_shown = |column: &Column| shown.get(*column).is_some();
                        let mut before = Column::ALL.into_iter().filter(was_shown);
                        assert!(before.all(|column| after.get(column).is_some()));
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
