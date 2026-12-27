//! What keys and clicks do in a folder view.

use std::sync::Arc;
use std::time::Instant;

use gpui_kit::{Context, KeyDownEvent, Modifiers, ScrollStrategy, Window};
use onyx_browse::{Click, Row, SortBy, Step, Visit};
use onyx_core::{AbsPath, EntryName, NonEmpty, Permissions};
use onyx_ui::let_go_of_files;

use super::BrowseView;
use super::band::how;
use crate::typing::Find;
use crate::{BrowseEvent, Means};

impl BrowseView {
    /// Moves the cursor and keeps it in sight.
    pub(super) fn step(&mut self, step: Step, click: Click, cx: &mut Context<Self>) {
        // Keys that the field for a name has no use for.
        if self.naming.is_some() {
            return;
        }
        self.with_rows(Means::Keys, cx, |view, rows| {
            if let Some(position) = view.selection.step(rows, step, click) {
                view.reveal(position, ScrollStrategy::Top);
            }
        });
    }

    /// How far a page goes: the lines on screen, less one that stays in sight.
    pub(super) fn page(&self, cx: &Context<Self>) -> isize {
        let height = self.scroll.0.borrow().base_handle.bounds().size.height;
        #[allow(clippy::cast_possible_truncation, reason = "no screen is that high")]
        let lines = (height / self.arrangement.line_height(cx)) as isize;
        (lines - 1).max(1) * self.line()
    }

    /// How far the next line is away.
    pub(super) fn line(&self) -> isize {
        self.columns().try_into().unwrap_or(1)
    }

    pub(super) fn select_all(&mut self, cx: &mut Context<Self>) {
        self.with_rows(Means::Keys, cx, |view, rows| view.selection.all(rows));
    }

    pub(crate) fn clear_selection(&mut self, means: Means, cx: &mut Context<Self>) {
        self.with_rows(means, cx, |view, _| view.selection.clear());
    }

    /// Escape: first leaves dragged files or a new name as they were, then gives
    /// up the selection, then the filter.
    pub(super) fn step_out(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let_go_of_files(window, cx) || self.cancel_naming(window, cx) {
            return;
        }
        if self.selection.count() == 0 {
            self.close_filter(cx);
        }
        self.clear_selection(Means::Keys, cx);
    }

    /// Chooses entries of this folder, also those that are still to appear.
    pub fn choose(&mut self, names: impl IntoIterator<Item = EntryName>, cx: &mut Context<Self>) {
        self.selection.expect(names);
        self.with_rows(Means::Keys, cx, |view, rows| {
            if let Some(position) = view.selection.follow(rows) {
                view.reveal(position, ScrollStrategy::Center);
            }
        });
        self.rename_awaited(cx);
    }

    /// What is known of the chosen files and folders, in the order on screen.
    #[must_use]
    pub fn chosen_rows(&self) -> Option<NonEmpty<Arc<Row>>> {
        self.selection.rows(self.rows()?)
    }

    /// The chosen files and folders, in the order on screen.
    #[must_use]
    pub fn chosen(&self) -> Option<NonEmpty<AbsPath>> {
        let rows = self.chosen_rows()?;
        let paths = rows.iter().map(|row| self.folder().join(&row.name));
        NonEmpty::from_items(paths)
    }

    /// Who may do what with the chosen file or folder, if it is the only choice.
    #[must_use]
    pub fn permissions(&self) -> Option<Permissions> {
        let one = (self.selection.count() == 1).then_some(self.rows()?)?;
        self.selection.rows(one)?.first().permissions
    }

    /// The folder that is chosen, if it is the only choice.
    #[must_use]
    pub fn chosen_folder(&self) -> Option<AbsPath> {
        self.only_choice(true)
    }

    /// The file that is chosen, if it is the only choice.
    #[must_use]
    pub fn chosen_file(&self) -> Option<AbsPath> {
        self.only_choice(false)
    }

    fn only_choice(&self, folder: bool) -> Option<AbsPath> {
        let rows = self.selection.rows(self.rows()?)?;
        let fits = rows.count() == 1 && rows.first().kind.opens_as_folder() == folder;
        fits.then(|| self.folder().join(&rows.first().name))
    }

    pub(crate) fn click_row(
        &mut self,
        position: usize,
        held: Modifiers,
        count: usize,
        cx: &mut Context<Self>,
    ) {
        let click = how(held, cx);
        // The files may have moved between two clicks. Then the second one is on another
        // file, which nobody wants to open.
        let same = self.is_cursor_at(position);
        self.with_rows(Means::Mouse, cx, |view, rows| {
            view.selection.click(rows, position, click);
        });
        if count == 2 && click == Click::Only && same {
            self.open_cursor(cx);
        }
    }

    fn is_cursor_at(&self, position: usize) -> bool {
        let row = self.rows().and_then(|rows| rows.get(position));
        let cursor = self.selection.cursor();
        row.zip(cursor)
            .is_some_and(|(row, cursor)| row.name == cursor.name)
    }

    /// Opens the file or folder under the cursor. Never the whole selection: Enter after
    /// "select all" must not start a thousand programs.
    pub fn open_cursor(&mut self, cx: &mut Context<Self>) {
        let Some(row) = self.selection.cursor() else {
            return;
        };
        let path = self.folder().join(&row.name);
        if row.kind.opens_as_folder() {
            self.go_to(path, cx);
        } else {
            cx.emit(BrowseEvent::FileOpened(path));
        }
    }

    pub(super) fn open_cursor_in_new_tab(&self, cx: &mut Context<Self>) {
        if let Some(row) = self.selection.cursor() {
            let path = self.folder().join(&row.name);
            cx.emit(if row.kind.opens_as_folder() {
                BrowseEvent::NewTabWanted(path)
            } else {
                BrowseEvent::FileOpenedBehind(path)
            });
        }
    }

    pub(crate) fn go_up(&mut self, cx: &mut Context<Self>) {
        let folder = self.folder();
        if let Some(parent) = folder.parent() {
            // The folder we come from is a good place to continue.
            let cursor = folder.name();
            self.visit(
                Visit {
                    cursor,
                    ..Visit::new(parent)
                },
                cx,
            );
        }
    }

    pub(crate) fn go_back(&mut self, cx: &mut Context<Self>) {
        self.remember_place(cx);
        if self.history.back() {
            self.show_visit(cx);
        }
    }

    pub(crate) fn go_forward(&mut self, cx: &mut Context<Self>) {
        self.remember_place(cx);
        if self.history.forward() {
            self.show_visit(cx);
        }
    }

    /// Sorts by a column, or turns the order around.
    pub(crate) fn sort(&mut self, by: SortBy, cx: &mut Context<Self>) {
        self.options.order = self.options.order.after_click(by);
        self.feed.set_options(self.options.clone());
        cx.emit(BrowseEvent::SettingsChanged);
    }

    pub(crate) fn toggle_hidden(&mut self, cx: &mut Context<Self>) {
        self.options.show_hidden = !self.options.show_hidden;
        self.feed.set_options(self.options.clone());
        cx.emit(BrowseEvent::SettingsChanged);
        cx.notify();
    }

    pub(crate) fn show_hidden(&mut self, cx: &mut Context<Self>) {
        if !self.options.show_hidden {
            self.toggle_hidden(cx);
        }
    }

    pub(crate) fn toggle_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.filter.is_some() {
            self.close_filter(cx);
            window.focus(&self.focus, cx);
        } else {
            self.open_filter(window, cx);
        }
    }

    /// A letter jumps to the next name that starts with it.
    pub(super) fn type_to_find(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The header lies in the list, but its keys are its own.
        if !self.focus.is_focused(window) {
            return;
        }
        let Self {
            typing,
            screen,
            selection,
            ..
        } = self;
        let super::Screen::Showing(snapshot) = screen else {
            return;
        };
        let Some(rows) = snapshot.listing.rows() else {
            return;
        };
        let Some(find) = typing.press(&event.keystroke, Instant::now()) else {
            return;
        };
        let cursor = selection.cursor().and_then(|row| rows.locate(row).ok());
        let found = match find {
            Find::Here(text) => rows.find(text, cursor.unwrap_or(0)),
            Find::Next(text) => rows.find(text, cursor.map_or(0, |cursor| cursor + 1)),
        };
        if let Some(position) = found {
            selection.click(rows, position, Click::Only);
            self.reveal(position, ScrollStrategy::Center);
            self.update_status();
            cx.emit(BrowseEvent::Chosen(Means::Keys));
            cx.notify();
        }
        cx.stop_propagation();
    }

    /// Changes the selection, which needs the rows of the same view.
    pub(super) fn with_rows(
        &mut self,
        means: Means,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Self, &onyx_browse::Rows),
    ) {
        let super::Screen::Showing(snapshot) = &self.screen else {
            return;
        };
        // A copy, because `change` may use every part of the view.
        let Some(rows) = snapshot.listing.rows().cloned() else {
            return;
        };
        change(self, &rows);
        self.update_status();
        cx.emit(BrowseEvent::Chosen(means));
        cx.notify();
    }
}
