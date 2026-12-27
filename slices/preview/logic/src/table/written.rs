//! [`Written`]: a sheet on its way from the helper, which may be in the hands of a hostile file.

use serde::{Deserialize, Serialize};

use super::sheet::{MOST_COLUMNS, MOST_ROWS, Sheet};

/// The same as a [`Sheet`], with the length of everything instead of its end. That is shorter
/// in numbers, and cannot run backwards.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Written {
    name: String,
    text: String,
    cells: Vec<u32>,
    rows: Vec<u32>,
    is_cut: bool,
}

impl From<Sheet> for Written {
    fn from(sheet: Sheet) -> Self {
        Self {
            name: sheet.name,
            text: sheet.text,
            cells: lengths(sheet.cells),
            rows: lengths(sheet.rows),
            is_cut: sheet.is_cut,
        }
    }
}

impl Written {
    /// `None` if the numbers do not fit together.
    pub(super) fn checked(self) -> Option<Sheet> {
        let columns = self.rows.iter().max().map_or(0, |cells| *cells as usize);
        let cells = ends(self.cells, self.text.len())?;
        let rows = ends(self.rows, cells.len())?;
        let is_whole = |end: &u32| self.text.is_char_boundary(*end as usize);
        let fits = columns <= MOST_COLUMNS && rows.len() <= MOST_ROWS && cells.iter().all(is_whole);
        fits.then_some(Sheet {
            name: self.name,
            text: self.text,
            cells,
            rows,
            columns,
            is_cut: self.is_cut,
        })
    }
}

fn lengths(mut ends: Vec<u32>) -> Vec<u32> {
    let mut before = 0;
    for end in &mut ends {
        (*end, before) = (*end - before, *end);
    }
    ends
}

/// `None` if they do not end where they have to.
fn ends(mut lengths: Vec<u32>, last: usize) -> Option<Vec<u32>> {
    let mut end = 0_u32;
    for length in &mut lengths {
        end = end.checked_add(*length)?;
        *length = end;
    }
    (end as usize == last).then_some(lengths)
}

#[cfg(test)]
mod tests {
    use super::super::sheet::{Filling, Room};
    use super::*;

    fn written() -> Written {
        let mut room = Room::default();
        let mut filling = Filling::new("one", &mut room);
        for (row, column, value) in [(0, 0, "ä"), (0, 2, "b"), (2, 1, "c")] {
            filling.put(row, column, value).unwrap();
        }
        filling.done().into()
    }

    #[test]
    fn a_sheet_survives_the_way() {
        let sheet = written().checked().unwrap();
        assert_eq!((sheet.name(), sheet.rows(), sheet.columns()), ("one", 3, 3));
        let row = |row| sheet.row(row).collect::<Vec<_>>();
        assert_eq!(
            [row(0), row(1), row(2)],
            [vec!["ä", "", "b"], vec![], vec!["", "c"]]
        );
        assert_eq!((sheet.cell(2, 9), sheet.cell(9, 0)), ("", ""));
    }

    #[test]
    fn numbers_that_do_not_fit_are_refused() {
        let wrong: [fn(&mut Written); 5] = [
            |it| it.cells[0] = 1,
            |it| it.cells[0] = u32::MAX,
            |it| it.rows.push(1),
            |it| it.text.push('x'),
            |it| it.rows.truncate(1),
        ];
        for change in wrong {
            let mut written = written();
            change(&mut written);
            assert_eq!(written.checked(), None);
        }
    }
}
