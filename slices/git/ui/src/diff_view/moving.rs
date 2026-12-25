//! How the keys go through a diff: from file to file, from change to change, and by
//! lines and pages.

use gpui_kit::{Context, Pixels, point, px};
use onyx_git::{Changed, Edit, Row};

use super::file::FilePart;
use super::metrics::Heights;
use super::page::{Page, row_top};
use super::{DiffEvent, DiffView, FileKey, State};

/// Where the keys went last. The end of the page may be in the way of bringing a small
/// file to the top, and the next key has to go on from there nevertheless.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Stop {
    pub(super) place: Position,
    /// How far everything was scrolled then.
    offset: Pixels,
}

/// The start of a file, or of a run of changes in it. In the order of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Position {
    pub(super) file: usize,
    row: Option<usize>,
}

/// So many lines at once, as with a wheel.
const LINES: f32 = 3.0;

impl DiffView {
    /// Shows a file, now or as soon as it is read. If there is only a folder with this
    /// path, shows the first file in it.
    pub(crate) fn show_file(&mut self, file: &FileKey, cx: &mut Context<Self>) {
        let State::Ready(page) = &self.state else {
            self.wanted = Some(file.clone());
            return;
        };
        if !page.files.is_empty() {
            let file = self.nearest(file);
            self.go_to(Position { file, row: None }, cx);
        }
    }

    /// The file on screen, if there is only one at a time.
    pub(crate) fn file_on_screen(&self) -> Option<FileKey> {
        let State::Ready(page) = &self.state else {
            return None;
        };
        let file = self.changed.get(page.only?)?;
        Some((file.area, file.path.clone()))
    }

    /// The place of a file, or of one that has as much to do with it as possible.
    pub(super) fn nearest(&self, (area, path): &FileKey) -> usize {
        let likeness = |file: &Changed| match file.path == *path {
            true if file.area == *area => 3,
            // It was staged since then, or the other way round.
            true => 2,
            false if file.path.as_path().starts_with(path.as_path()) => 1,
            false => 0,
        };
        let files = self.changed.iter().enumerate();
        // The first of those that are equally good.
        let best = files.rev().max_by_key(|(_, file)| likeness(file));
        best.map_or(0, |(place, _)| place)
    }

    /// Where the keys are: where they went last, or else at the top of the view.
    pub(super) fn position(&self, page: &Page, heights: &Heights) -> Option<Position> {
        let offset = self.scroll.offset().y;
        if let Some(stop) = self.stop.filter(|stop| stop.offset == offset) {
            return Some(stop.place);
        }
        let from = -offset;
        let sights = page.sights(from..from + heights.row, heights);
        let sight = sights.first()?;
        let passed = |row: &usize| sight.top + row_top(*row, heights) - heights.heading <= from;
        let hunks = hunks(page.files.get(sight.file)?);
        Some(Position {
            file: sight.file,
            row: hunks.take_while(passed).last(),
        })
    }

    pub(super) fn go_to(&mut self, place: Position, cx: &mut Context<Self>) {
        let heights = Heights::new(cx);
        let State::Ready(page) = &mut self.state else {
            return;
        };
        if let Some(only) = &mut page.only
            && *only != place.file
        {
            *only = place.file;
            self.chosen = None;
            cx.emit(DiffEvent::FileShown);
        }
        let into = place.row.map_or(Pixels::ZERO, |row| {
            // The heading stays above it.
            row_top(row, &heights) - heights.heading
        });
        let top = page.top(place.file, &heights) + into;
        self.scroll_within(top, &heights);
        self.stop = Some(Stop {
            place,
            offset: self.scroll.offset().y,
        });
        cx.notify();
    }

    /// Scrolls, but not further than the end.
    fn scroll_within(&self, top: Pixels, heights: &Heights) {
        let State::Ready(page) = &self.state else {
            return;
        };
        let height = self
            .bounds
            .map_or(Pixels::ZERO, |bounds| bounds.size.height);
        let most = (page.height(heights) - height).max(Pixels::ZERO);
        self.scroll_to(top.clamp(Pixels::ZERO, most));
    }

    /// Goes to the next file, or to the one before.
    pub(super) fn step_file(&mut self, forward: bool, cx: &mut Context<Self>) {
        let heights = Heights::new(cx);
        let State::Ready(page) = &self.state else {
            return;
        };
        let Some(now) = self.position(page, &heights) else {
            return;
        };
        let file = if forward {
            (now.file + 1).min(page.files.len() - 1)
        } else if now.row.is_some() && page.only.is_none() {
            // First to its own start.
            now.file
        } else {
            now.file.saturating_sub(1)
        };
        self.go_to(Position { file, row: None }, cx);
    }

    /// Goes to the next run of changes, or to the one before, also in another file.
    pub(super) fn step_change(&mut self, forward: bool, cx: &mut Context<Self>) {
        let heights = Heights::new(cx);
        let State::Ready(page) = &self.state else {
            return;
        };
        let Some(now) = self.position(page, &heights) else {
            return;
        };
        let mut all = page.files.iter().enumerate().flat_map(|(file, part)| {
            let start = std::iter::once(None);
            let rows = start.chain(hunks(part).map(Some));
            rows.map(move |row| Position { file, row })
        });
        let next = if forward {
            all.find(|place| *place > now)
        } else {
            all.by_ref().take_while(|place| *place < now).last()
        };
        drop(all);
        if let Some(next) = next {
            self.go_to(next, cx);
        }
    }

    pub(super) fn scroll_lines(&mut self, forward: bool, cx: &mut Context<Self>) {
        self.scroll_by(Heights::new(cx).row * LINES, forward, cx);
    }

    /// Scrolls by what fits, less a line that stays in sight.
    pub(super) fn scroll_page(&mut self, forward: bool, cx: &mut Context<Self>) {
        let heights = Heights::new(cx);
        let height = self
            .bounds
            .map_or(Pixels::ZERO, |bounds| bounds.size.height);
        let page = height - heights.heading - heights.row;
        self.scroll_by(page.max(heights.row), forward, cx);
    }

    fn scroll_by(&self, by: Pixels, forward: bool, cx: &mut Context<Self>) {
        let by = if forward { by } else { -by };
        self.scroll_within(-self.scroll.offset().y + by, &Heights::new(cx));
        cx.notify();
    }

    pub(super) fn scroll_to_end(&self, end: bool, cx: &mut Context<Self>) {
        let top = if end { Pixels::MAX } else { Pixels::ZERO };
        self.scroll_within(top, &Heights::new(cx));
        cx.notify();
    }

    pub(super) fn scroll_across(&self, forward: bool, cx: &mut Context<Self>) {
        let step = if forward { px(-80.0) } else { px(80.0) };
        let (offset, most) = (self.scroll.offset(), self.scroll.max_offset().x);
        let across = (offset.x + step).clamp(-most.max(Pixels::ZERO), Pixels::ZERO);
        self.scroll.set_offset(point(across, offset.y));
        cx.notify();
    }

    /// Whether the keys went to this file last, which can be somewhere in the middle.
    pub(super) fn stop_at(&self, file: usize) -> bool {
        let here = self.scroll.offset().y;
        let stop = self.stop.filter(|stop| stop.offset == here);
        stop.is_some_and(|stop| stop.place.file == file)
    }

    fn file_at_keys(&self, cx: &Context<Self>) -> Option<usize> {
        let State::Ready(page) = &self.state else {
            return None;
        };
        Some(self.position(page, &Heights::new(cx))?.file)
    }

    /// Folds the file at the keys, or shows its lines.
    pub(super) fn toggle_file(&mut self, cx: &mut Context<Self>) {
        if let Some(file) = self.file_at_keys(cx) {
            self.toggle(file, cx);
            self.go_to(Position { file, row: None }, cx);
        }
    }

    pub(super) fn open_file(&self, file: Option<usize>, cx: &mut Context<Self>) {
        let State::Ready(page) = &self.state else {
            return;
        };
        let file = file.or_else(|| self.file_at_keys(cx));
        let part = file.and_then(|file| page.files.get(file));
        // There is nothing to open where a file was.
        if let Some(part) = part.filter(|part| part.file.edit != Edit::Deleted) {
            cx.emit(DiffEvent::FileWanted(part.file.path.clone()));
        }
    }
}

/// The rows where a run of changes starts. The first run is where the file starts.
fn hunks(part: &FilePart) -> impl Iterator<Item = usize> {
    let rows = part.lines().into_iter().flat_map(|lines| lines.rows.iter());
    let rows = rows.enumerate().skip(1);
    rows.filter_map(|(place, row)| match row {
        Row::Hunk(_) => Some(place),
        Row::Line(_) | Row::Pair(_) => None,
    })
}
