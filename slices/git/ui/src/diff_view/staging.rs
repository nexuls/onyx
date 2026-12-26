//! Staging hunks and chosen lines, and taking them back.
//!
//! Each hunk has a button that appears with the pointer or when the keys get there. Chosen
//! lines have one that stays, since it says what would happen.

use gpui_kit::component::button::Button;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, MouseButton, SharedString, div};
use onyx_git::{ChosenLines, Way};
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::{button, radius, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::file::{Body, FilePart, Lines};
use super::metrics::Heights;
use super::moving::{Position, Stop};
use super::page::{Page, Sight, row_top};
use super::row::first_number;
use super::{DiffEvent, DiffView, State, words};

impl DiffView {
    /// Stages the chosen lines, or else the hunk where the keys are. A file without lines
    /// goes as a whole.
    pub(crate) fn stage(&mut self, way: Way, cx: &mut Context<Self>) {
        let State::Ready(page) = &self.state else {
            return;
        };
        let chosen = self.chosen_changes(page);
        let place = match &chosen {
            Some((place, _)) => Some(*place),
            // A click on a line that stayed the same means the hunk around it.
            None => self
                .chosen_hunk(page)
                .or_else(|| self.position(page, &Heights::new(cx))),
        };
        let part = place.and_then(|place| page.files.get(place.file));
        let Some((place, part)) = place.zip(part) else {
            return;
        };
        if part.folded || Way::from(part.area) != Some(way) {
            return;
        }
        let lines = match (chosen, &part.body) {
            (Some((_, lines)), _) => Some(lines),
            (None, Body::Lines(lines)) => {
                let row = place.row.unwrap_or(0);
                let hunk = lines.hunks.iter().position(|start| *start == row);
                hunk.and_then(|hunk| changes(part, lines, hunk))
            }
            (None, Body::Note | Body::Large(_)) => {
                cx.emit(whole(part));
                None
            }
        };
        if let Some(lines) = lines {
            // The next key goes on from here.
            let offset = self.scroll.offset().y;
            self.stop = Some(Stop { place, offset });
            self.want(lines, cx);
        }
    }

    /// The hunk in which lines were chosen last.
    fn chosen_hunk(&self, page: &Page) -> Option<Position> {
        let chosen = self.chosen.as_ref()?;
        let file = page
            .files
            .iter()
            .position(|part| chosen.is_in(&part.file))?;
        let (last, _) = chosen.end();
        let mut later = page.files.get(file)?.lines()?.later_hunks();
        let row = later.rfind(|start| *start <= last);
        Some(Position { file, row })
    }

    /// The changes among the chosen lines, and the hunk of the first one.
    fn chosen_changes(&self, page: &Page) -> Option<(Position, ChosenLines)> {
        let chosen = self.chosen.as_ref()?;
        let file = page
            .files
            .iter()
            .position(|part| chosen.is_in(&part.file))?;
        let part = page.files.get(file)?;
        let lines = part.lines()?;
        let (first, _) = self.chosen_rows(part, lines)?;
        let row = lines.later_hunks().rfind(|start| *start <= first);
        let chosen = chosen.lines(lines).into_keys();
        let chosen = ChosenLines::new(Way::from(part.area)?, &part.file, chosen)?;
        Some((Position { file, row }, chosen))
    }

    fn want(&mut self, lines: ChosenLines, cx: &mut Context<Self>) {
        // Whoever presses twice means it once. Later it would be another hunk.
        if self.wanted_lines.contains(&lines) {
            return;
        }
        self.wanted_lines.push(lines.clone());
        self.chosen = None;
        cx.emit(DiffEvent::LinesWanted(lines));
        cx.notify();
    }

    /// The buttons of the hunks in sight, and the one of the chosen lines.
    pub(super) fn staging(
        &self,
        part: &FilePart,
        sight: &Sight,
        heights: &Heights,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        let way = Way::from(part.area).filter(|way| part.file.has_parts(*way));
        let (Some(way), Some(lines)) = (way, part.lines()) else {
            return Vec::new();
        };
        let chosen = self.chosen_rows(part, lines);
        let stop = self.stop.filter(|_| self.stop_at(sight.file));
        // The keys mean the first hunk while they are at the start of a file.
        let stop = stop.map(|stop| stop.place.row.unwrap_or(0));
        let ends = lines.later_hunks().chain([lines.rows.len()]);
        let hunks = lines.hunks.iter().copied().zip(ends).enumerate();
        let in_sight = hunks.filter(|(_, (start, end))| {
            // It can be hidden by the heading.
            *start < sight.rows.end && *end > sight.rows.start
        });
        let buttons = in_sight.map(|(hunk, (start, end))| {
            let group = SharedString::from(format!("hunk-{}-{hunk}", sight.file));
            let first = chosen.filter(|(row, _)| (start..end).contains(row));
            let button = match first {
                Some((_, count)) => lines_button(way, count, cx),
                None => hunk_button(way, part, (sight.file, hunk), cx),
            };
            // Below the heading, which stays in view, for as long as there is a row.
            let highest = sight.heading + heights.heading;
            let top = row_top(first.map_or(start, |(row, _)| row), heights);
            let top = top.max(highest).min(row_top(end, heights) - button::ROW);
            let button = floating(button, cx).top(top - row_top(start, heights));
            let button = if first.is_some() || stop == Some(start) {
                button
            } else {
                let button = button.opacity(0.0);
                let button = button.group_hover(group.clone(), |button| button.opacity(1.0));
                // It is higher than a row, so it can stand out of a hunk of one.
                button.hover(|button| button.opacity(1.0))
            };
            let area = div().id(("hunk", hunk)).group(group);
            let area = area.absolute().left_0().w_full();
            let area = area.top(row_top(start, heights));
            let area = area.h(heights.row * (end - start)).child(button);
            area.into_any_element()
        });
        buttons.collect()
    }

    /// The row of the first chosen change in a file, and how many there are.
    fn chosen_rows(&self, part: &FilePart, lines: &Lines) -> Option<(usize, usize)> {
        let chosen = self.chosen.as_ref()?;
        let rows = chosen.is_in(&part.file).then(|| chosen.lines(lines))?;
        let all = &lines.sheet.lines;
        let is_change = |line: usize| all.get(line).is_some_and(|line| line.side.has_changed());
        let rows = rows.into_iter().filter(|(line, _)| is_change(*line));
        let rows: Vec<_> = rows.map(|(_, row)| row).collect();
        Some((*rows.iter().min()?, rows.len()))
    }

    fn stage_hunk(&mut self, file: usize, hunk: usize, cx: &mut Context<Self>) {
        let State::Ready(page) = &self.state else {
            return;
        };
        let part = page.files.get(file);
        let wanted = part.and_then(|part| changes(part, part.lines()?, hunk));
        if let Some(lines) = wanted {
            self.want(lines, cx);
        }
    }
}

fn lines_button(way: Way, count: usize, cx: &Context<DiffView>) -> Button {
    let button = word_button("stage-lines", words::stage_lines(way, count), Room::Row);
    button.on_click(cx.listener(move |view, _, _, cx| view.stage(way, cx)))
}

fn hunk_button(
    way: Way,
    part: &FilePart,
    (file, hunk): (usize, usize),
    cx: &Context<DiffView>,
) -> Button {
    let number = part
        .lines()
        .and_then(|lines| first_number(&lines.sheet, hunk));
    let words = words::stage_hunk(way, number, &part.file.path);
    let button = word_button("stage-hunk", words::stage(way), Room::Row);
    let button = button.accessibility_label(words);
    button.on_click(cx.listener(move |view, _, _, cx| view.stage_hunk(file, hunk, cx)))
}

/// A button above the code, at its right end.
fn floating(button: Button, cx: &Context<DiffView>) -> Div {
    let palette = cx.strata().palette();
    div()
        .absolute()
        .right(space::MEDIUM)
        .rounded(radius::CONTROL)
        .bg(palette.raised.hsla())
        // A press here chooses no line.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(button)
}

/// For a file whose lines are not there to choose from.
pub(super) fn whole(part: &FilePart) -> DiffEvent {
    DiffEvent::StagingWanted(part.area, part.file.path.clone())
}

/// All changes of a hunk.
fn changes(part: &FilePart, lines: &Lines, hunk: usize) -> Option<ChosenLines> {
    let hunk = lines.sheet.hunks.get(hunk)?;
    ChosenLines::new(Way::from(part.area)?, &part.file, hunk.lines.clone())
}
