//! [`Page`]: where everything is, from the top of the first file to the last line.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use gpui_kit::Pixels;
use onyx_git::{Area, Columns, FileDiff, Sheet};

use super::FileKey;
use super::file::{Body, FilePart, Prepared};
use super::metrics::Heights;
use super::moving::Position;

/// All files below each other.
pub(super) struct Page {
    pub(super) files: Vec<FilePart>,
    /// The file to show, or else all of them.
    pub(super) only: Option<usize>,
    /// The length of the highest number of a line.
    pub(super) digits: usize,
    /// The length of the longest line, in letters.
    pub(super) longest: usize,
}

/// A file that can be seen, or a part of it.
#[derive(Debug, PartialEq)]
pub(super) struct Sight {
    pub(super) file: usize,
    /// Its start.
    pub(super) top: Pixels,
    pub(super) height: Pixels,
    /// How far its heading is below its start, to stay in view.
    pub(super) heading: Pixels,
    pub(super) rows: Range<usize>,
}

impl Page {
    /// Files that were there before stay folded, and keep their colours.
    pub(super) fn new(files: &[Prepared], old: Vec<FilePart>, columns: Columns) -> Self {
        // The same file is there twice if it has become a link. The last one is taken
        // first, so the list is turned around.
        let mut known: HashMap<FileKey, Vec<FilePart>> = HashMap::new();
        for part in old.into_iter().rev() {
            known.entry(part.key()).or_default().push(part);
        }
        let keys = files.iter().map(Prepared::key);
        let old: Vec<_> = keys
            .map(|key| known.get_mut(&key).and_then(Vec::pop))
            .collect();
        let files = files.iter().zip(old).map(|(prepared, old)| {
            // One that is not there any more was staged as a whole, or taken back.
            let old = old.or_else(|| {
                let (_, path) = prepared.key();
                let mut areas = [Area::Files, Area::Staged].into_iter();
                areas.find_map(|area| known.get_mut(&(area, path.clone()))?.pop())
            });
            FilePart::new(prepared, old, columns)
        });
        let mut page = Self {
            files: files.collect(),
            only: None,
            digits: 0,
            longest: 0,
        };
        page.measure();
        page
    }

    pub(super) fn measure(&mut self) {
        let (mut number, mut longest) = (0, 0);
        for part in &self.files {
            if let Body::Lines(lines) = &part.body {
                let (last, length) = lines.extent();
                number = number.max(last);
                longest = longest.max(length);
            }
        }
        self.digits = number.checked_ilog10().map_or(1, |tens| tens as usize + 1);
        self.longest = longest;
    }

    pub(super) fn lay_out(&mut self, columns: Columns) {
        for part in &mut self.files {
            part.lay_out(columns);
        }
    }

    /// The files whose lines are prepared.
    pub(super) fn sheets(&self) -> Vec<(Arc<FileDiff>, Arc<Sheet>)> {
        let files = self.files.iter();
        let sheets = files.filter_map(|part| match &part.body {
            Body::Lines(lines) => Some((Arc::clone(&part.file), Arc::clone(&lines.sheet))),
            Body::Note | Body::Large(_) => None,
        });
        sheets.collect()
    }

    pub(super) fn height(&self, heights: &Heights) -> Pixels {
        self.top(self.files.len(), heights)
    }

    /// The height of a file, with the space below it. Nothing if it is not shown.
    fn height_of(&self, file: usize, part: &FilePart, heights: &Heights) -> Pixels {
        if self.shows(file) {
            height(part, heights)
        } else {
            Pixels::ZERO
        }
    }

    pub(super) fn shows(&self, file: usize) -> bool {
        self.only.is_none_or(|only| only == file)
    }

    pub(super) fn top(&self, file: usize, heights: &Heights) -> Pixels {
        let above = self.files.iter().enumerate().take(file);
        above
            .map(|(file, part)| self.height_of(file, part, heights))
            .sum()
    }

    /// Where to scroll to for a position of the keys.
    pub(super) fn top_of(&self, position: Position, heights: &Heights) -> Pixels {
        let into = position.row.map_or(Pixels::ZERO, |row| {
            // The heading stays above it.
            row_top(row, heights) - heights.heading
        });
        self.top(position.file, heights) + into
    }

    /// Everything between two heights.
    pub(super) fn sights(&self, view: Range<Pixels>, heights: &Heights) -> Vec<Sight> {
        let mut sights = Vec::new();
        let mut top = Pixels::ZERO;
        for (file, part) in self.files.iter().enumerate() {
            let height = self.height_of(file, part, heights);
            let end = top + height;
            if top >= view.end {
                break;
            }
            if end > view.start && self.shows(file) {
                // It leaves together with the last line.
                let last = height - heights.heading - gap(part, heights);
                let hidden = (view.start - top).clamp(Pixels::ZERO, last);
                let count = part.lines().map_or(0, |lines| lines.rows.len());
                let first_row = top + heights.heading;
                let row = |at: Pixels| rows(at - first_row, heights.row);
                sights.push(Sight {
                    file,
                    top,
                    height,
                    heading: hidden,
                    rows: row(view.start).min(count)..(row(view.end) + 1).min(count),
                });
            }
            top = end;
        }
        sights
    }
}

pub(super) fn row_top(row: usize, heights: &Heights) -> Pixels {
    heights.heading + heights.row * row
}

/// The space below a file. Folded ones stand close together.
const fn gap(part: &FilePart, heights: &Heights) -> Pixels {
    if part.folded {
        Pixels::ZERO
    } else {
        heights.gap
    }
}

fn height(part: &FilePart, heights: &Heights) -> Pixels {
    let body = match &part.body {
        _ if part.folded => Pixels::ZERO,
        Body::Lines(lines) => heights.row * lines.rows.len(),
        Body::Note | Body::Large(_) => heights.note,
    };
    heights.heading + body + gap(part, heights)
}

/// How many whole rows fit above a height.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the conversion ends at zero, and that is what is wanted"
)]
pub(super) fn rows(height: Pixels, row: Pixels) -> usize {
    (height / row).max(0.0) as usize
}
