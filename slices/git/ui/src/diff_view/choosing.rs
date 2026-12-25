//! Choosing lines with the mouse, to copy them.
//!
//! Whole lines, since that is also what can be staged. Side by side, only one of the
//! two sides is chosen, so that the copy is a piece of one file.

use std::sync::Arc;

use gpui_kit::{ClipboardItem, Context, MouseDownEvent, MouseMoveEvent, Pixels, Point};
use onyx_git::{Columns, Content, FileDiff, Pair, Row};

use super::metrics::Heights;
use super::{DiffView, State, page};

/// Lines of one file.
#[derive(Clone, Debug)]
pub(super) struct Chosen {
    /// The very same one, since another version has other lines.
    file: Arc<FileDiff>,
    half: Half,
    /// The row where the mouse went down, and where it is now.
    from: usize,
    to: usize,
}

/// Which part of a row is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Half {
    /// All of it, in one column.
    Whole,
    Old,
    New,
}

impl Chosen {
    /// What is chosen in a row of a file.
    pub(super) fn part_of(&self, file: &Arc<FileDiff>, row: usize) -> Option<Half> {
        let rows = self.from.min(self.to)..=self.from.max(self.to);
        (Arc::ptr_eq(file, &self.file) && rows.contains(&row)).then_some(self.half)
    }
}

impl DiffView {
    /// The file and the row at a place in the window, if it is no heading.
    fn row_at(&self, at: Point<Pixels>, cx: &Context<Self>) -> Option<(usize, usize, Half)> {
        let (State::Ready(page), Some(bounds)) = (&self.state, self.bounds) else {
            return None;
        };
        let heights = Heights::new(cx);
        let within = at - bounds.origin;
        let from = -self.scroll.offset().y;
        let at = from + within.y;
        // As they were drawn, since their headings depend on it.
        let sights = page.sights(from..from + bounds.size.height, &heights);
        let mut sights = sights.into_iter();
        let sight = sights.find(|sight| (sight.top..sight.top + sight.height).contains(&at))?;
        let into = at - sight.top;
        let covered = sight.heading..sight.heading + heights.heading;
        let row = page::rows(into - heights.heading, heights.row);
        let count = page.files.get(sight.file)?.lines()?.rows.len();
        if covered.contains(&into) || row >= count {
            return None;
        }
        let half = match self.columns {
            Columns::One => Half::Whole,
            Columns::Two if within.x < bounds.size.width / 2.0 => Half::Old,
            Columns::Two => Half::New,
        };
        Some((sight.file, row, half))
    }

    pub(super) fn start_choosing(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        let place = self.row_at(event.position, cx);
        let before = self.chosen.take();
        cx.notify();
        let (State::Ready(page), Some((file, row, half))) = (&self.state, place) else {
            return;
        };
        let file = Arc::clone(&page.files[file].file);
        let before = before.filter(|before| {
            event.modifiers.shift && Arc::ptr_eq(&before.file, &file) && before.half == half
        });
        self.chosen = Some(Chosen {
            file,
            half,
            from: before.map_or(row, |before| before.from),
            to: row,
        });
    }

    /// Follows the pointer while the button is down. Other files are left out.
    pub(super) fn go_on_choosing(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if !event.dragging() {
            return;
        }
        let place = self.row_at(event.position, cx);
        if let (State::Ready(page), Some(chosen), Some((file, row, _))) =
            (&self.state, &mut self.chosen, place)
            && Arc::ptr_eq(&page.files[file].file, &chosen.file)
            && chosen.to != row
        {
            chosen.to = row;
            cx.notify();
        }
    }

    pub(super) fn choose_nothing(&mut self, cx: &mut Context<Self>) {
        self.chosen = None;
        cx.notify();
    }

    pub(super) fn copy(&self, cx: &mut Context<Self>) {
        if let Some(text) = self.chosen_text() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    /// The chosen lines as they are in the file, and not as they are drawn.
    pub(super) fn chosen_text(&self) -> Option<String> {
        let (State::Ready(page), Some(chosen)) = (&self.state, &self.chosen) else {
            return None;
        };
        let Content::Text(patch) = &chosen.file.content else {
            return None;
        };
        let mut parts = page.files.iter();
        let part = parts.find(|part| Arc::ptr_eq(&part.file, &chosen.file))?;
        let rows = chosen.from.min(chosen.to)..=chosen.from.max(chosen.to);
        let rows = part.lines()?.rows.get(rows)?.iter();
        let lines = rows.filter_map(|row| line(*row, chosen.half));
        // The lines of a sheet are those of all hunks in their order.
        let all: Vec<_> = patch.hunks().iter().flat_map(|hunk| &hunk.lines).collect();
        let texts = lines.filter_map(|line| Some(patch.text(all.get(line)?)));
        let texts: Vec<_> = texts.map(String::from_utf8_lossy).collect();
        (!texts.is_empty()).then(|| texts.join("\n"))
    }
}

const fn line(row: Row, half: Half) -> Option<usize> {
    match (row, half) {
        (Row::Hunk(_), _)
        | (Row::Pair(Pair::New(_)), Half::Old)
        | (Row::Pair(Pair::Old(_)), Half::New) => None,
        (Row::Line(line) | Row::Pair(Pair::Old(line) | Pair::New(line)), _)
        | (Row::Pair(Pair::Both { old: line, .. }), Half::Old)
        | (Row::Pair(Pair::Both { new: line, .. }), Half::New | Half::Whole) => Some(line),
    }
}
