//! [`TableView`]: the cells of a spreadsheet, or of a text with values between commas (PRV-11,
//! PRV-12).
//!
//! Only the cells in sight are drawn, so a million of them are no trouble. A row and the
//! letters of a column say where a cell is, as in every spreadsheet. Nothing can be changed
//! here: sorting changes only what is seen.

use std::sync::Arc;

use gpui_kit::component::table::{TableEvent, TableState};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, ClipboardItem, Context, Entity, FocusHandle, Focusable, Subscription, WeakEntity, Window,
};
use onyx_core::AbsPath;
use onyx_preview::{Cell, Sheet, Table, TableSource, letters};

use self::find::Find;
use self::grid::Grid;
use crate::GlanceView;

mod bar;
mod find;
mod grid;
mod heading;
mod measure;
mod render;
#[cfg(test)]
mod tests;

pub(crate) struct TableView {
    path: AbsPath,
    source: TableSource,
    table: Arc<Table>,
    /// The number of the sheet that is shown.
    sheet: usize,
    grid: Option<Shown>,
    find: Option<Find>,
    glance: WeakEntity<GlanceView>,
    focus: FocusHandle,
}

/// The sheet on screen. It needs a window, and so is made when it is drawn first.
struct Shown {
    state: Entity<TableState<Grid>>,
    _events: Subscription,
}

impl Focusable for TableView {
    /// The cells, as soon as they are there.
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.grid {
            Some(grid) => grid.state.focus_handle(cx),
            None => self.focus.clone(),
        }
    }
}

impl TableView {
    pub(crate) fn new(
        path: AbsPath,
        source: TableSource,
        table: Table,
        glance: WeakEntity<GlanceView>,
        cx: &Context<Self>,
    ) -> Self {
        Self {
            path,
            source,
            table: Arc::new(table),
            sheet: 0,
            grid: None,
            find: None,
            glance,
            focus: cx.focus_handle(),
        }
    }

    pub(crate) const fn path(&self) -> &AbsPath {
        &self.path
    }

    /// Whether the cells can have the keys.
    pub(crate) const fn is_drawn(&self) -> bool {
        self.grid.is_some()
    }

    /// The file has changed. The user stays where they are, as far as that still exists.
    pub(crate) fn renew(&mut self, source: TableSource, table: Table, cx: &mut Context<Self>) {
        let is_same = table == *self.table;
        self.source = source;
        if is_same {
            return cx.notify();
        }
        let name = self.shown().name().to_owned();
        let at = table.sheets().position(|sheet| sheet.name() == name);
        self.table = Arc::new(table);
        self.sheet = at.unwrap_or(0);
        let sheet = Arc::clone(self.shown());
        if let Some(grid) = &self.grid {
            grid.state.update(cx, |state, cx| {
                state.delegate_mut().renew(sheet);
                state.refresh(cx);
            });
            Grid::sort_again(&grid.state, cx.weak_entity(), cx);
        }
        self.search(cx);
        cx.notify();
    }

    fn shown(&self) -> &Arc<Sheet> {
        self.table.sheet(self.sheet)
    }

    fn show_sheet(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        if at == self.sheet || at >= self.table.sheets().count() {
            return;
        }
        let had_keys = self.focus_handle(cx).is_focused(window);
        self.sheet = at;
        self.grid = None;
        self.prepare(window, cx);
        if had_keys {
            window.focus(&self.focus_handle(cx), cx);
        }
        self.search(cx);
        cx.notify();
    }

    fn next_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_sheet(self.sheet + 1, window, cx);
    }

    fn previous_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(before) = self.sheet.checked_sub(1) {
            self.show_sheet(before, window, cx);
        }
    }

    /// Makes the cells, if they are not there yet.
    fn prepare(&mut self, window: &mut Window, cx: &mut Context<Self>) -> &Shown {
        let (sheet, this) = (Arc::clone(self.shown()), cx.weak_entity());
        self.grid.get_or_insert_with(|| {
            let state = cx.new(|cx| {
                let mut state = TableState::new(Grid::new(sheet, this), window, cx)
                    .cell_selectable(true)
                    .row_selectable(false)
                    .col_selectable(false)
                    .col_movable(false)
                    // The numbers of the rows stand there instead, and wider.
                    .row_header(false);
                let titles = state.delegate().titles();
                state.set_frozen_rows(titles, cx);
                state
            });
            let events = cx.subscribe(&state, |_, _, event, cx| {
                if matches!(
                    event,
                    TableEvent::SelectCell(..) | TableEvent::ClearSelection
                ) {
                    cx.notify();
                }
            });
            // Whoever keeps the keys until now can hand them on.
            cx.on_next_frame(window, |_, _, cx| cx.notify());
            Shown {
                state,
                _events: events,
            }
        })
    }

    /// The cell that was chosen: where it is in the file, and what is written in it.
    fn chosen(&self, cx: &App) -> Option<(Cell, String)> {
        let state = self.grid.as_ref()?.state.read(cx);
        let (row, column) = state.selected_cell()?;
        let grid = state.delegate();
        let cell = Cell {
            row: grid.row(row),
            column: column.checked_sub(1)?,
        };
        let value = grid.sheet().cell(cell.row, cell.column).to_owned();
        Some((cell, value))
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        if let Some((_, value)) = self.chosen(cx) {
            cx.write_to_clipboard(ClipboardItem::new_string(value));
        }
    }
}

/// As people say it: the column, and the row from 1.
fn address(cell: Cell) -> String {
    format!("{}{}", letters(cell.column), cell.row + 1)
}
