//! [`Sheet`]: cells in rows and columns, kept so that a million of them take little room.

/// The most cells of a file, with the empty ones between others. Enough for a million rows
/// with eleven columns.
const MOST_CELLS: usize = 12_000_000;

/// The most bytes in the cells of a file.
const MOST_TEXT: usize = 64 << 20;

/// As many as Excel has. No other program has more.
pub(super) const MOST_COLUMNS: usize = 16_384;

/// As many as Excel has.
pub(super) const MOST_ROWS: usize = 1 << 20;

/// One page of a spreadsheet, or a whole text with values.
///
/// Rows may be longer than others. Of what is behind the last value of a row nothing is kept.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sheet {
    pub(super) name: String,
    /// All cells one after the other.
    pub(super) text: String,
    /// Where each cell ends in the text.
    pub(super) cells: Vec<u32>,
    /// Where each row ends among the cells.
    pub(super) rows: Vec<u32>,
    pub(super) columns: usize,
    pub(super) is_cut: bool,
}

impl Sheet {
    /// Its name. Empty if the file has no names.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// How many rows it has, with empty ones above others.
    #[must_use]
    pub const fn rows(&self) -> usize {
        self.rows.len()
    }

    /// How many columns the longest row has.
    #[must_use]
    pub const fn columns(&self) -> usize {
        self.columns
    }

    /// Whether the file has more than what is here.
    #[must_use]
    pub const fn is_cut(&self) -> bool {
        self.is_cut
    }

    /// What is written in a cell. Empty where there is none.
    #[must_use]
    pub fn cell(&self, row: usize, column: usize) -> &str {
        let cells = self.cells_of(row);
        let at = cells.start + column;
        if at >= cells.end {
            return "";
        }
        let start = at.checked_sub(1).map_or(0, |before| self.cells[before]);
        let letters = start as usize..self.cells[at] as usize;
        self.text.get(letters).unwrap_or_default()
    }

    /// The cells of a row up to its last value.
    pub fn row(&self, row: usize) -> impl Iterator<Item = &str> {
        let count = self.cells_of(row).len();
        (0..count).map(move |column| self.cell(row, column))
    }

    /// Whether the first row says what is in the columns: each has a word there, no two have
    /// the same, and none is a number.
    #[must_use]
    pub fn has_titles(&self) -> bool {
        let titles: Vec<_> = self.row(0).collect();
        let is_word = |title: &&str| !title.trim().is_empty() && super::number(title).is_none();
        let mut sorted = titles.clone();
        sorted.sort_unstable();
        sorted.dedup();
        self.rows() > 1
            && titles.len() == self.columns
            && sorted.len() == titles.len()
            && titles.iter().all(is_word)
    }

    fn cells_of(&self, row: usize) -> std::ops::Range<usize> {
        let end_of = |row: usize| self.rows.get(row).map_or(0, |end| *end as usize);
        let start = row.checked_sub(1).map_or(0, end_of);
        // Behind the last row there is nothing.
        start..end_of(row).max(start)
    }
}

/// The letters of a column, as every spreadsheet has them: A to Z, then AA.
#[must_use]
pub fn letters(column: usize) -> String {
    let mut letters = Vec::new();
    let mut rest = column + 1;
    while rest > 0 {
        rest -= 1;
        letters.push(char::from(
            b'A' + u8::try_from(rest % 26).unwrap_or_default(),
        ));
        rest /= 26;
    }
    letters.iter().rev().collect()
}

/// How much of a file may still be taken. All of its sheets share it.
pub(super) struct Room {
    cells: usize,
    text: usize,
}

impl Default for Room {
    fn default() -> Self {
        Self {
            cells: MOST_CELLS,
            text: MOST_TEXT,
        }
    }
}

/// Why a cell was not taken.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Refused {
    /// There is no more room, and so none for any later cell.
    Full,
    /// It stands before one that was given already.
    Disorder,
}

/// Fills a sheet from the first cell to the last.
pub(super) struct Filling<'a> {
    sheet: Sheet,
    room: &'a mut Room,
}

impl<'a> Filling<'a> {
    pub(super) fn new(name: &str, room: &'a mut Room) -> Self {
        let sheet = Sheet {
            name: name.into(),
            ..Sheet::default()
        };
        Self { sheet, room }
    }

    /// Puts a value into a cell. Cells are given in the order in which they are read.
    pub(super) fn put(&mut self, row: usize, column: usize, value: &str) -> Result<(), Refused> {
        if value.is_empty() {
            return Ok(());
        }
        if column >= MOST_COLUMNS {
            // The other rows may still have something.
            self.sheet.is_cut = true;
            return Ok(());
        }
        let last = self.sheet.rows.len().checked_sub(1);
        if last.is_some_and(|last| row < last) {
            return Err(Refused::Disorder);
        }
        let in_row = if last == Some(row) {
            self.sheet.cells_of(row).len()
        } else {
            0
        };
        if column < in_row {
            return Err(Refused::Disorder);
        }
        let new = column + 1 - in_row;
        // An empty row takes as much as a cell.
        let taken = new + row - last.unwrap_or(0);
        if row >= MOST_ROWS || taken > self.room.cells || value.len() > self.room.text {
            self.cut();
            return Err(Refused::Full);
        }
        self.room.cells -= taken;
        self.room.text -= value.len();
        let sheet = &mut self.sheet;
        sheet.rows.resize(row + 1, length(sheet.cells.len()));
        let end = length(sheet.text.len());
        sheet.cells.resize(sheet.cells.len() + new - 1, end);
        // Other signs have no form, and would only make the way from the helper longer.
        let shown = |letter: char| match letter {
            '\n' | '\t' => letter,
            _ if letter.is_control() => ' ',
            _ => letter,
        };
        sheet
            .text
            .extend(value.trim_end_matches(['\r', '\n']).chars().map(shown));
        sheet.cells.push(length(sheet.text.len()));
        sheet.rows[row] = length(sheet.cells.len());
        sheet.columns = sheet.columns.max(column + 1);
        Ok(())
    }

    /// Notes that the file has more.
    pub(super) const fn cut(&mut self) {
        self.sheet.is_cut = true;
    }

    pub(super) fn done(self) -> Sheet {
        self.sheet
    }
}

/// [`Room`] keeps all of them far below the limit.
fn length(length: usize) -> u32 {
    u32::try_from(length).unwrap_or(u32::MAX)
}
