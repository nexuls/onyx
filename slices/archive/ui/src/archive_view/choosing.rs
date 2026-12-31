//! Which things are chosen, by mouse and keys.

use std::collections::HashSet;

use gpui_kit::{Context, Modifiers, ScrollStrategy, Window};
use onyx_archive::{Id, Nature};

use super::{ArchiveView, Around};

/// What is chosen, in no order.
#[derive(Default)]
pub(super) struct Chosen {
    ids: HashSet<Id>,
    /// Where the keys are.
    cursor: Option<Id>,
    /// The fixed end of a range.
    anchor: Option<Id>,
}

/// What a click or key does with what was chosen before.
#[derive(Clone, Copy)]
pub(super) enum How {
    Only,
    Toggle,
    /// Everything from the last single choice to here.
    Range,
}

/// Where the cursor goes.
#[derive(Clone, Copy)]
pub(super) enum Step {
    By(isize),
    Page(isize),
    First,
    Last,
}

impl Chosen {
    pub(super) fn contains(&self, id: Id) -> bool {
        self.ids.contains(&id)
    }

    pub(super) fn count(&self) -> usize {
        self.ids.len()
    }

    pub(super) const fn cursor(&self) -> Option<Id> {
        self.cursor
    }

    /// Chooses only this one.
    pub(super) fn put_cursor(&mut self, id: Id) {
        self.ids = HashSet::from([id]);
        (self.cursor, self.anchor) = (Some(id), Some(id));
    }

    pub(super) fn in_order(&self, rows: &[Id]) -> Vec<Id> {
        let rows = rows.iter().copied();
        rows.filter(|id| self.contains(*id)).collect()
    }

    fn click(&mut self, rows: &[Id], place: usize, how: How) {
        let Some(id) = rows.get(place).copied() else {
            return;
        };
        match how {
            How::Only => self.put_cursor(id),
            How::Toggle => {
                if !self.ids.remove(&id) {
                    self.ids.insert(id);
                }
                self.anchor = Some(id);
            }
            How::Range => {
                let anchor = rows.iter().position(|id| Some(*id) == self.anchor);
                let anchor = anchor.unwrap_or(0);
                let range = anchor.min(place)..=anchor.max(place);
                self.ids = rows[range].iter().copied().collect();
            }
        }
        self.cursor = Some(id);
    }
}

impl ArchiveView {
    pub(super) fn press(
        &mut self,
        place: usize,
        modifiers: Modifiers,
        clicks: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let how = if modifiers.shift {
            How::Range
        } else if modifiers.secondary(cx) {
            How::Toggle
        } else {
            How::Only
        };
        self.chosen.click(&self.rows, place, how);
        self.note = None;
        // One click is enough where nothing else can be done with a folder.
        let id = self.rows.get(place).copied();
        let is_folder = id.is_some_and(|id| self.tree.get(id).is_folder());
        let opens = clicks == 2 || self.around == Around::Files && is_folder;
        if opens && matches!(how, How::Only) {
            self.open(window, cx);
        }
        cx.notify();
    }

    /// The menu is about the row that was pressed, or about all that are chosen if it is
    /// one of them.
    pub(super) fn press_for_menu(&mut self, place: usize, cx: &mut Context<Self>) {
        let is_chosen = self
            .rows
            .get(place)
            .is_some_and(|id| self.chosen.contains(*id));
        if !is_chosen {
            self.chosen.click(&self.rows, place, How::Only);
            cx.notify();
        }
    }

    pub(super) fn step(&mut self, step: Step, how: How, cx: &mut Context<Self>) {
        let Some(last) = self.rows.len().checked_sub(1) else {
            return;
        };
        let cursor = self.chosen.cursor();
        let now = self.rows.iter().position(|id| Some(*id) == cursor);
        let by = |by: isize| match now {
            Some(now) => now.saturating_add_signed(by).min(last),
            // The first key only shows where the cursor is.
            None if by < 0 => last,
            None => 0,
        };
        let place = match step {
            Step::By(rows) => by(rows),
            Step::Page(pages) => by(pages * self.page(cx)),
            Step::First => 0,
            Step::Last => last,
        };
        self.chosen.click(&self.rows, place, how);
        self.note = None;
        self.scroll.scroll_to_item(place, ScrollStrategy::Nearest);
        cx.notify();
    }

    pub(super) fn choose_all(&mut self, cx: &mut Context<Self>) {
        self.chosen.ids = self.rows.iter().copied().collect();
        cx.notify();
    }

    /// Goes into the folder below the cursor, or shows the file.
    pub(super) fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cursor = self.chosen.cursor();
        let Some(id) = cursor.filter(|id| self.chosen.contains(*id)) else {
            return;
        };
        match self.tree.get(id).nature {
            Nature::Folder(_) => self.enter(id, cx),
            Nature::File { .. } => self.take(id, window, cx),
            Nature::Link => self.say(
                "Links lead somewhere only when they are extracted",
                true,
                cx,
            ),
            Nature::Special => self.say("Devices cannot be opened", true, cx),
        }
    }
}
