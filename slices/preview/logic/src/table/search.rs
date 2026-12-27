//! [`find_cells`]: the cells of a sheet that have some words in them.

use super::Sheet;

/// Where a cell is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cell {
    /// The row, from 0.
    pub row: usize,
    /// The column, from 0.
    pub column: usize,
}

/// All cells with these words, whether large or small letters, from the first row on. Ends
/// early when `goes_on` says so. Takes a moment.
#[must_use]
pub fn find_cells(sheet: &Sheet, words: &str, goes_on: impl Fn() -> bool) -> Vec<Cell> {
    let words = words.trim().to_lowercase();
    if words.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    for row in (0..sheet.rows()).take_while(|_| goes_on()) {
        let cells = sheet.row(row).enumerate();
        let fitting = cells.filter(|(_, value)| has(value, &words));
        found.extend(fitting.map(|(column, _)| Cell { row, column }));
    }
    found
}

/// Most cells are plain and short, and need no copy.
fn has(value: &str, words: &str) -> bool {
    if value.is_ascii() {
        let mut parts = value.as_bytes().windows(words.len());
        return parts.any(|part| part.eq_ignore_ascii_case(words.as_bytes()));
    }
    value.to_lowercase().contains(words)
}

#[cfg(test)]
mod tests {
    use super::super::separated::{Sign, parse};
    use super::*;

    #[test]
    fn small_and_large_letters_are_the_same() {
        let sheet = parse("Name,Ort\nÄnne,Bonn\nTom,bonner\n", Sign::FindOut);
        let found = |words| {
            let cells = find_cells(&sheet, words, || true);
            cells
                .iter()
                .map(|it| (it.row, it.column))
                .collect::<Vec<_>>()
        };
        assert_eq!(found("BONN "), [(1, 1), (2, 1)]);
        assert_eq!(found("änn"), [(1, 0)]);
        assert_eq!(found(" "), []);
        assert_eq!(find_cells(&sheet, "bonn", || false), []);
    }
}
