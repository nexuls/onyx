//! [`order`]: sorts the rows of a sheet by one of its columns.

use std::cmp::Ordering;

use super::{Sheet, number};

/// Which end comes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// The smallest first.
    Up,
    /// The largest first.
    Down,
}

enum Key {
    Number(f64),
    Word(String),
    Nothing,
}

/// The rows from `first` on, in the order of a column. Numbers come before words, and empty
/// cells always last. Rows with the same value stay as they are. Takes a moment.
#[must_use]
pub fn order(sheet: &Sheet, first: usize, column: usize, direction: Direction) -> Vec<u32> {
    let rows = u32::try_from(sheet.rows()).unwrap_or(u32::MAX);
    let rows = u32::try_from(first).unwrap_or(u32::MAX)..rows;
    let mut keys: Vec<_> = rows
        .map(|row| (key(sheet.cell(row as usize, column)), row))
        .collect();
    keys.sort_by(|(one, _), (other, _)| compare(one, other, direction));
    keys.into_iter().map(|(_, row)| row).collect()
}

fn key(value: &str) -> Key {
    let value = value.trim();
    if value.is_empty() {
        Key::Nothing
    } else {
        number(value).map_or_else(|| Key::Word(value.to_lowercase()), Key::Number)
    }
}

fn compare(one: &Key, other: &Key, direction: Direction) -> Ordering {
    let turn = |ordering: Ordering| match direction {
        Direction::Up => ordering,
        Direction::Down => ordering.reverse(),
    };
    match (one, other) {
        (Key::Nothing, Key::Nothing) => Ordering::Equal,
        (Key::Nothing, _) => Ordering::Greater,
        (_, Key::Nothing) => Ordering::Less,
        (Key::Number(one), Key::Number(other)) => turn(one.total_cmp(other)),
        (Key::Word(one), Key::Word(other)) => turn(one.cmp(other)),
        (Key::Number(_), Key::Word(_)) => turn(Ordering::Less),
        (Key::Word(_), Key::Number(_)) => turn(Ordering::Greater),
    }
}

#[cfg(test)]
mod tests {
    use super::super::separated::{Sign, parse};
    use super::*;

    #[test]
    fn numbers_are_no_words_and_nothing_comes_last() {
        let sheet = parse("n,x\n10,a\n9,b\n,c\nZoo,d\napple,e\n9,f", Sign::FindOut);
        let sorted = |direction| {
            let rows = order(&sheet, 1, 0, direction);
            let row = |row: u32| sheet.cell(row as usize, 1);
            rows.into_iter().map(row).collect::<String>()
        };
        assert_eq!(sorted(Direction::Up), "bfaedc");
        assert_eq!(sorted(Direction::Down), "deabfc");
    }
}
