//! Choosing lines, to copy or to stage them.
//!
//! Whole lines, since that is also what can be staged. Side by side, the mouse chooses on
//! one of the two sides, so that a copy is a piece of one file. More lines come along
//! with the key for that, also on the other side.

use gpui_kit::{ClipboardItem, Context, MouseDownEvent, MouseMoveEvent, Pixels, Point};
use onyx_git::{Columns, Content, Pair, Row};

use super::chosen::{Chosen, Half};
use super::file::{FilePart, Lines};
use super::metrics::Heights;
use super::page::row_top;
use super::{DiffView, State, page};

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
        let file = &page.files[file].file;
        let before = before.filter(|before| before.is_in(file));
        self.chosen = Some(match before {
            Some(mut before) if event.modifiers.secondary(cx) => {
                before.go_on(half, row);
                before
            }
            Some(mut before) if event.modifiers.shift && before.end().1 == half => {
                before.go_to(row);
                before
            }
            _ => Chosen::new(file, half, row),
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
            && chosen.is_in(&page.files[file].file)
            && chosen.end().0 != row
        {
            chosen.go_to(row);
            cx.notify();
        }
    }

    /// Chooses one more line with the keys, or one less. Begins with the first change where
    /// the keys are.
    pub(super) fn choose_next(&mut self, forward: bool, cx: &mut Context<Self>) {
        let heights = Heights::new(cx);
        let State::Ready(page) = &self.state else {
            return;
        };
        let chosen = self.chosen.as_ref().and_then(|chosen| {
            let file = page
                .files
                .iter()
                .position(|part| chosen.is_in(&part.file))?;
            let lines = page.files[file].lines()?;
            let is_line = |row: &usize| !matches!(lines.rows.get(*row), None | Some(Row::Hunk(_)));
            let (to, _) = chosen.end();
            let next = if forward {
                (to + 1..lines.rows.len()).find(is_line)
            } else {
                (0..to).rfind(is_line)
            };
            let mut chosen = chosen.clone();
            chosen.go_to(next.unwrap_or(to));
            Some((file, chosen))
        });
        let chosen = chosen.or_else(|| {
            let place = self.position(page, &heights)?;
            let part = page.files.get(place.file)?;
            let row = first_change(part.lines()?, place.row.unwrap_or(0))?;
            Some((place.file, Chosen::new(&part.file, Half::Whole, row)))
        });
        let Some((file, chosen)) = chosen else {
            return;
        };
        let top = page.top(file, &heights) + row_top(chosen.end().0, &heights);
        self.reveal(top, &heights);
        self.chosen = Some(chosen);
        cx.notify();
    }

    /// Scrolls as little as possible to have a row in sight.
    fn reveal(&self, row: Pixels, heights: &Heights) {
        let Some(bounds) = self.bounds else {
            return;
        };
        let from = -self.scroll.offset().y;
        let highest = row - heights.heading;
        let lowest = row + heights.row - bounds.size.height;
        self.scroll_within(from.min(highest).max(lowest), heights);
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

    /// The file in which lines are chosen.
    pub(super) fn chosen_part(&self) -> Option<(&Chosen, &FilePart)> {
        let (State::Ready(page), Some(chosen)) = (&self.state, &self.chosen) else {
            return None;
        };
        let part = page.files.iter().find(|part| chosen.is_in(&part.file))?;
        Some((chosen, part))
    }

    /// The chosen lines as they are in the file, and not as they are drawn.
    pub(super) fn chosen_text(&self) -> Option<String> {
        let (chosen, part) = self.chosen_part()?;
        let Content::Text(patch) = &part.file.content else {
            return None;
        };
        // The lines of a sheet are those of all hunks in their order.
        let all: Vec<_> = patch.hunks().iter().flat_map(|hunk| &hunk.lines).collect();
        let lines = chosen.lines(part.lines()?);
        let texts = lines
            .keys()
            .filter_map(|line| Some(patch.text(all.get(*line)?)));
        let texts: Vec<_> = texts.map(String::from_utf8_lossy).collect();
        (!texts.is_empty()).then(|| texts.join("\n"))
    }
}

/// The first row from here on whose line has changed.
fn first_change(lines: &Lines, from: usize) -> Option<usize> {
    let mut rows = lines.rows.iter().enumerate().skip(from);
    let has_changed = |line: usize| {
        let line = lines.sheet.lines.get(line);
        line.is_some_and(|line| !matches!(line.side, onyx_git::Side::Both { .. }))
    };
    let row = rows.find(|(_, row)| match **row {
        Row::Hunk(_) => false,
        Row::Line(line) | Row::Pair(Pair::Old(line) | Pair::New(line)) => has_changed(line),
        Row::Pair(Pair::Both { old, .. }) => has_changed(old),
    });
    row.map(|(place, _)| place)
}
