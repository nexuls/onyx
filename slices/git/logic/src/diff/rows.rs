//! [`Row`]: how the lines of a sheet stand below or beside each other.

use super::sheet::Change;
use super::{Sheet, Side};

/// How a diff is laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Columns {
    /// Removed lines stand above the added ones.
    #[default]
    One,
    /// The old file is on the left, and the new one on the right.
    Two,
}

/// One row of a drawn file. The numbers are places in the sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// The start of a hunk. Something is left out above it.
    Hunk(usize),
    /// A line, in one column.
    Line(usize),
    /// A line on each side, or on one of them. A line that stayed is on both.
    Pair(Pair),
}

/// What stands side by side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(missing_docs, reason = "the names say everything")]
pub enum Pair {
    Old(usize),
    New(usize),
    Both { old: usize, new: usize },
}

impl Sheet {
    /// All rows, from top to bottom.
    #[must_use]
    pub fn rows(&self, columns: Columns) -> Vec<Row> {
        let mut rows = Vec::with_capacity(self.lines.len() + self.hunks.len());
        for (place, hunk) in self.hunks.iter().enumerate() {
            // Nothing is above the first line of a file, so there is nothing to say.
            if !self.starts_file(hunk.lines.start) {
                rows.push(Row::Hunk(place));
            }
            match columns {
                Columns::One => rows.extend(hunk.lines.clone().map(Row::Line)),
                Columns::Two => {
                    for change in self.changes(place) {
                        self.pair(&change, &mut rows);
                    }
                }
            }
        }
        rows
    }

    fn starts_file(&self, line: usize) -> bool {
        self.lines.get(line).is_some_and(|line| match line.side {
            Side::Old(number) | Side::New(number) => number <= 1,
            Side::Both { old, new } => old <= 1 && new <= 1,
        })
    }

    /// Changed lines stand beside their other version. The others between them fill up
    /// from the top.
    fn pair(&self, change: &Change, rows: &mut Vec<Row>) {
        let same = change.same.clone();
        rows.extend(same.map(|line| {
            Row::Pair(Pair::Both {
                old: line,
                new: line,
            })
        }));
        let (mut old, mut new) = (change.removed.start, change.added.start);
        loop {
            let partner = |line: usize| self.lines[line].partner;
            let next = (old..change.removed.end).find_map(|line| Some((line, partner(line)?)));
            let (old_end, new_end) = next.unwrap_or((change.removed.end, change.added.end));
            while old < old_end || new < new_end {
                let (left, right) = (old < old_end, new < new_end);
                rows.push(Row::Pair(match (left, right) {
                    (true, true) => Pair::Both { old, new },
                    (true, false) => Pair::Old(old),
                    (false, _) => Pair::New(new),
                }));
                old += usize::from(left);
                new += usize::from(right);
            }
            if next.is_none() {
                return;
            }
            rows.push(Row::Pair(Pair::Both { old, new }));
            old += 1;
            new += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::super::tests::sheet;
    use super::*;

    const CHANGE: &str =
        "@@ -5,4 +5,5 @@\n same\n-gone\n-let a = 1;\n-more\n+first\n+second\n+let a = 2;\n+third\n";

    #[test]
    fn one_column_has_the_lines_in_order() {
        let rows = sheet(CHANGE).rows(Columns::One);
        assert_eq!(rows[..3], [Row::Hunk(0), Row::Line(0), Row::Line(1)]);
        assert_eq!(rows.len(), 9);
    }

    #[test]
    fn changed_lines_stand_side_by_side() {
        let rows = sheet(CHANGE).rows(Columns::Two);
        let both = |old, new| Row::Pair(Pair::Both { old, new });
        assert_eq!(
            rows,
            [
                Row::Hunk(0),
                both(0, 0),
                both(1, 4),
                Row::Pair(Pair::New(5)),
                both(2, 6),
                both(3, 7),
            ]
        );
    }

    #[test]
    fn nothing_is_said_above_the_first_line() {
        let start = sheet("@@ -1 +1,2 @@\n a\n+b\n@@ -9 +10,0 @@\n-c\n");
        let rows = start.rows(Columns::One);
        assert_eq!(rows[0], Row::Line(0));
        assert_eq!(rows[2], Row::Hunk(1));
    }

    proptest! {
        #[test]
        fn each_line_is_shown_once_in_its_column(signs in "[ +-]{0,24}", words in "[a-c]{24}") {
            let signs: Vec<_> = signs.chars().collect();
            let count = |other| signs.iter().filter(|sign| **sign != other).count();
            let mut text = format!("@@ -7,{} +7,{} @@\n", count('+'), count('-'));
            for (sign, word) in signs.iter().zip(words.chars()) {
                text.extend([*sign, word, word, '\n']);
            }
            let sheet = sheet(&text);
            let (mut left, mut right) = (Vec::new(), Vec::new());
            for row in sheet.rows(Columns::Two) {
                match row {
                    Row::Pair(Pair::Old(old)) => left.push(old),
                    Row::Pair(Pair::New(new)) => right.push(new),
                    Row::Pair(Pair::Both { old, new }) => {
                        left.push(old);
                        right.push(new);
                    }
                    Row::Hunk(_) => {}
                    Row::Line(_) => prop_assert!(false),
                }
            }
            let on = |wanted: fn(&Side) -> bool| -> Vec<_> {
                let lines = sheet.lines.iter().enumerate();
                lines.filter(|(_, line)| wanted(&line.side)).map(|(at, _)| at).collect()
            };
            prop_assert_eq!(left, on(|side| !matches!(side, Side::New(_))));
            prop_assert_eq!(right, on(|side| !matches!(side, Side::Old(_))));
        }
    }
}
