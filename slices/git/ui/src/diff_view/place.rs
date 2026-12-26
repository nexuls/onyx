//! [`Place`]: finds what is at the top of the view again when the page is another one.
//!
//! Staging makes lines disappear while somebody reads the next ones. The numbers of the
//! side that it does not touch stay the same, so a line is found by those.

use std::sync::Arc;

use gpui_kit::Pixels;
use onyx_git::{Area, Pair, Row, Sheet, Side};

use super::FileKey;
use super::file::{FilePart, Lines};
use super::metrics::Heights;
use super::moving::Position;
use super::page::{Page, row_top, rows};

/// So many files after one are remembered, in case that it is gone.
const FOLLOWING: usize = 32;

/// What is at the top of the view.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Place {
    file: FileKey,
    /// Those after it.
    following: Vec<FileKey>,
    line: Option<LinePlace>,
    /// How far this is above the view.
    above: Pixels,
}

#[derive(Clone, Debug, PartialEq)]
struct LinePlace {
    sheet: Arc<Sheet>,
    /// The place in the sheet, for as long as that is the same.
    line: usize,
    /// The number of the line or of the next one that has any, on the steady side.
    number: Option<u32>,
}

impl Page {
    /// What is at this height.
    pub(super) fn place_at(&self, at: Pixels, heights: &Heights) -> Option<Place> {
        let sights = self.sights(at..at + heights.row, heights);
        let sight = sights.first()?;
        let part = self.files.get(sight.file)?;
        let into = at - sight.top;
        // The first rows are below the heading, which covers those that are higher.
        let line = part.lines().filter(|_| into > Pixels::ZERO);
        let line = line.and_then(|lines| {
            let mut rest = lines.rows.iter().enumerate().skip(rows(into, heights.row));
            // The start of a hunk is no line, but the next one is close.
            let (row, line) = rest.find_map(|(place, row)| Some((place, line_of(*row)?)))?;
            let mut after = lines.sheet.lines.iter().skip(line);
            let place = LinePlace {
                sheet: Arc::clone(&lines.sheet),
                line,
                number: after.find_map(|line| steady(part.area, line.side)),
            };
            Some((place, into - row_top(row, heights)))
        });
        let (line, above) = match line {
            Some((line, above)) => (Some(line), above),
            None => (None, into),
        };
        let following = self.files.iter().skip(sight.file + 1).take(FOLLOWING);
        Some(Place {
            file: part.key(),
            following: following.map(FilePart::key).collect(),
            line,
            above,
        })
    }

    /// How far to scroll for a place to be at the top again. If its line is gone, the
    /// next one has to do, or else the next file.
    pub(super) fn find(&self, place: &Place, heights: &Heights) -> Pixels {
        match self.locate(place) {
            Some((file, Some(row))) => {
                self.top(file, heights) + row_top(row, heights) + place.above
            }
            Some((file, None)) => {
                let is_same = self.files.get(file).map(FilePart::key).as_ref() == Some(&place.file);
                let above = if is_same && place.line.is_none() {
                    place.above
                } else {
                    Pixels::ZERO
                };
                self.top(file, heights) + above
            }
            // Everything that followed is gone as well.
            None if self.only.is_none() => self.height(heights),
            None => Pixels::ZERO,
        }
    }

    /// The hunk or the file in which a place is now.
    pub(super) fn position_of(&self, place: &Place) -> Option<Position> {
        let (file, row) = self.locate(place)?;
        let lines = self.files.get(file)?.lines();
        let row = lines.zip(row).and_then(|(lines, row)| {
            let mut starts = lines.later_hunks();
            starts.rfind(|start| *start <= row)
        });
        Some(Position { file, row })
    }

    fn locate(&self, place: &Place) -> Option<(usize, Option<usize>)> {
        let find = |wanted: &FileKey| {
            let mut files = self.files.iter().enumerate();
            files.find(|(file, part)| self.shows(*file) && part.is(wanted))
        };
        let Some((file, part)) = find(&place.file) else {
            let (next, _) = place.following.iter().find_map(find)?;
            return Some((next, None));
        };
        let row = place.line.as_ref().zip(part.lines());
        Some((file, row.map(|(line, lines)| line.row_in(lines, part.area))))
    }
}

impl LinePlace {
    fn row_in(&self, lines: &Lines, area: Area) -> usize {
        let is_same = Arc::ptr_eq(&self.sheet, &lines.sheet);
        let is_it = |line: usize| {
            if is_same {
                return line == self.line;
            }
            let side = lines.sheet.lines.get(line).map(|line| line.side);
            let number = side.and_then(|side| steady(area, side));
            number.is_some_and(|number| self.number.is_some_and(|wanted| number >= wanted))
        };
        let row = lines.rows.iter().position(|row| match *row {
            Row::Hunk(_) => false,
            Row::Line(line) | Row::Pair(Pair::Old(line) | Pair::New(line)) => is_it(line),
            Row::Pair(Pair::Both { old, new }) => is_it(old) || is_it(new),
        });
        row.unwrap_or(lines.rows.len().saturating_sub(1))
    }
}

/// The number of a line on the side that stays when lines are staged or taken back.
const fn steady(area: Area, side: Side) -> Option<u32> {
    match (area, side) {
        (Area::Staged, Side::Old(number) | Side::Both { old: number, .. })
        | (Area::Files | Area::Commit, Side::New(number) | Side::Both { new: number, .. }) => {
            Some(number)
        }
        (Area::Staged, Side::New(_)) | (Area::Files | Area::Commit, Side::Old(_)) => None,
    }
}

/// A line that a row shows. The new one, since it stays when others are removed.
const fn line_of(row: Row) -> Option<usize> {
    match row {
        Row::Hunk(_) => None,
        Row::Line(line)
        | Row::Pair(Pair::Old(line) | Pair::New(line) | Pair::Both { new: line, .. }) => Some(line),
    }
}
