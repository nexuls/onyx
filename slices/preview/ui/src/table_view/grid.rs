//! [`Grid`]: hands the cells of a sheet to the table of the Kit, in the order that the user
//! wants.

use std::sync::Arc;

use gpui_kit::component::table::{Column, TableDelegate, TableState};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Div, Edges, Entity, FontWeight, Pixels, SharedString, Stateful, Task, WeakEntity,
    Window, div, px,
};
use onyx_preview::{Cell, Direction, Sheet, letters, number, order};
use onyx_ui::tokens::{radius, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::TableView;
use super::heading;
use super::measure::{LETTERS, NARROWEST, first_line, length, width, widths};

/// Numbers at the right of one column must not touch the words of the next.
const PADDING: Edges<Pixels> = Edges {
    top: px(2.0),
    right: space::SMALL,
    bottom: px(2.0),
    left: space::SMALL,
};

/// The first column has the numbers of the rows. All others stand one further to the right
/// than in the sheet.
pub(super) struct Grid {
    sheet: Arc<Sheet>,
    /// How many rows at the top say what is below them. They stay there.
    titles: usize,
    widths: Vec<Pixels>,
    sorted: Option<Sorted>,
    /// What was searched, as rows and columns on screen, from the first on.
    hits: Arc<Vec<Cell>>,
    view: WeakEntity<TableView>,
    sorting: Task<()>,
}

struct Sorted {
    column: usize,
    direction: Direction,
    /// The rows below the titles. Empty until they are sorted.
    rows: Arc<Vec<u32>>,
}

impl Grid {
    pub(super) fn new(sheet: Arc<Sheet>, view: WeakEntity<TableView>) -> Self {
        Self {
            titles: usize::from(sheet.has_titles()),
            widths: widths(&sheet),
            sheet,
            sorted: None,
            hits: Arc::default(),
            view,
            sorting: Task::ready(()),
        }
    }

    /// The same sheet in a new state. The user may have changed the width of columns.
    pub(super) fn renew(&mut self, sheet: Arc<Sheet>) {
        self.titles = usize::from(sheet.has_titles());
        let new = widths(&sheet);
        self.widths.truncate(new.len());
        self.widths.extend_from_slice(&new[self.widths.len()..]);
        self.sheet = sheet;
        if let Some(sorted) = &mut self.sorted {
            sorted.rows = Arc::default();
        }
        self.mark(Arc::default());
    }

    pub(super) const fn sheet(&self) -> &Arc<Sheet> {
        &self.sheet
    }

    pub(super) const fn titles(&self) -> usize {
        self.titles
    }

    /// The row in the sheet that stands there on screen.
    pub(super) fn row(&self, shown: usize) -> usize {
        let sorted = self.sorted.as_ref().map(|sorted| &sorted.rows);
        let below = shown.checked_sub(self.titles);
        let row = below.and_then(|row| sorted?.get(row).copied());
        row.map_or(shown, |row| row as usize)
    }

    /// The rows below the titles in their order on screen, if that is another than in the
    /// file.
    pub(super) fn rows(&self) -> Option<Arc<Vec<u32>>> {
        let rows = &self.sorted.as_ref()?.rows;
        (!rows.is_empty()).then(|| Arc::clone(rows))
    }

    pub(super) fn direction(&self, column: usize) -> Option<Direction> {
        let sorted = self.sorted.as_ref();
        let sorted = sorted.filter(|sorted| sorted.column == column);
        sorted.map(|sorted| sorted.direction)
    }

    /// Shows where something was found.
    pub(super) fn mark(&mut self, hits: Arc<Vec<Cell>>) {
        self.hits = hits;
    }

    /// The first time from small to large, then the other way round, then as in the file.
    pub(super) fn sort_by(&mut self, column: usize) {
        let direction = match self.direction(column) {
            None => Some(Direction::Up),
            Some(Direction::Up) => Some(Direction::Down),
            Some(Direction::Down) => None,
        };
        self.sorted = direction.map(|direction| Sorted {
            column,
            direction,
            rows: Arc::default(),
        });
    }

    /// Brings the rows into the order that is wanted now, and tells the view.
    pub(super) fn sort_again(
        this: &Entity<TableState<Self>>,
        view: WeakEntity<TableView>,
        cx: &mut App,
    ) {
        this.update(cx, |state, cx| {
            let grid = state.delegate();
            let (sheet, titles) = (Arc::clone(&grid.sheet), grid.titles);
            let wanted = grid.sorted.as_ref();
            let wanted = wanted.map(|sorted| (sorted.column, sorted.direction));
            let rows = cx.background_spawn(async move {
                let rows =
                    wanted.map(|(column, direction)| order(&sheet, titles, column, direction));
                Arc::new(rows.unwrap_or_default())
            });
            // Dropping the last one gives it up.
            state.delegate_mut().sorting = cx.spawn(async move |state, cx| {
                let rows = rows.await;
                let _ = state.update(cx, |state, cx| {
                    if let Some(sorted) = &mut state.delegate_mut().sorted {
                        sorted.rows = rows;
                    }
                    state.set_frozen_rows(titles, cx);
                    state.refresh(cx);
                });
                let _ = view.update(cx, TableView::search);
            });
        });
    }

    pub(super) fn view(&self) -> WeakEntity<TableView> {
        self.view.clone()
    }

    fn cell(&self, shown: usize, column: usize) -> &str {
        self.sheet.cell(self.row(shown), column)
    }
}

impl TableDelegate for Grid {
    fn columns_count(&self, _: &App) -> usize {
        self.widths.len() + 1
    }

    fn rows_count(&self, _: &App) -> usize {
        self.sheet.rows()
    }

    fn column(&self, at: usize, _: &App) -> Column {
        let Some(column) = at.checked_sub(1) else {
            let digits = self.sheet.rows().to_string().len();
            return Column::new("row", "Row")
                .width(width(digits.max(2)))
                .paddings(PADDING)
                .fixed_left()
                .resizable(false)
                .selectable(false)
                .text_right();
        };
        let name = letters(column);
        let width = self.widths.get(column).copied().unwrap_or(NARROWEST);
        Column::new(name.clone(), name)
            .width(width)
            .paddings(PADDING)
    }

    fn fit_column(
        &mut self,
        at: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> Option<Pixels> {
        let column = at.checked_sub(1)?;
        // Far more than anybody has looked at.
        let rows = 0..self.sheet.rows().min(20_000);
        let longest = rows.map(|row| length(self.sheet.cell(row, column))).max();
        Some(width(longest?.min(LETTERS)).max(NARROWEST))
    }

    fn render_th(
        &mut self,
        at: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        match at.checked_sub(1) {
            Some(column) => heading::heading(self, column, cx),
            None => div().into_any_element(),
        }
    }

    fn render_tr(
        &mut self,
        row: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> Stateful<Div> {
        let line = cx.strata().palette().hairline.hsla().opacity(0.5);
        // Titles differ from what is below them.
        let is_title = row < self.titles;
        div()
            .id(("row", row))
            // Lists of the theme have no lines. Between so many numbers, they lead the eye.
            .border_b_1()
            .border_color(line)
            .when(is_title, |row| row.font_weight(FontWeight::SEMIBOLD))
    }

    fn render_td(
        &mut self,
        row: usize,
        at: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let palette = cx.strata().palette();
        let Some(column) = at.checked_sub(1) else {
            let number = (self.row(row) + 1).to_string();
            let number = div().w_full().text_right().child(number);
            return number.text_color(palette.muted.hsla()).into_any_element();
        };
        let value = self.cell(row, column);
        let place = Cell { row, column };
        let is_hit = self.hits.binary_search(&place).is_ok();
        // A title stands above its numbers.
        let is_title = row < self.titles;
        let below = if is_title {
            self.cell(self.titles, column)
        } else {
            value
        };
        let is_number = !below.is_empty() && number(below).is_some();
        let cell = div().size_full().when(is_number, Styled::text_right).child(
            // The one that is shown now is also the chosen cell, with a frame.
            div()
                .when(is_hit, |mark| {
                    mark.rounded(radius::CONTROL).bg(palette.selection.hsla())
                })
                .truncate()
                .child(first_line(value)),
        );
        cell.into_any_element()
    }

    fn cell_label(&self, row: usize, at: usize, _: &App) -> Option<SharedString> {
        Some(match at.checked_sub(1) {
            Some(column) => first_line(self.cell(row, column)),
            None => (self.row(row) + 1).to_string().into(),
        })
    }

    fn render_empty(
        &mut self,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let muted = cx.strata().palette().muted.hsla();
        let words = div().p(space::LARGE).text_color(muted);
        words.child("This sheet is empty.")
    }

    fn cell_text(&self, row: usize, at: usize, _: &App) -> String {
        let column = at.checked_sub(1);
        column.map_or_else(String::new, |column| self.cell(row, column).to_owned())
    }
}
