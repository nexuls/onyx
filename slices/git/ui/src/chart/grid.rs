//! [`Grid`]: cells in columns and rows, each the stronger the more there was.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    Bounds, Context, Hsla, MouseMoveEvent, Pixels, Role, SharedString, TextAlign, Window, canvas,
    div, fill, point, px, size,
};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _, shaped_line};

use super::{above, drawn};

const CELL: Pixels = px(12.0);
const GAP: Pixels = px(3.0);
/// A square with its gap is at least this wide.
const LEAST: Pixels = px(10.0);
/// For the names of the rows.
const BESIDE: Pixels = px(34.0);
/// For the names of the columns.
const HEAD: Pixels = px(18.0);
/// How much of the color each level has. The first is for nothing.
const LEVELS: [f32; 5] = [0.0, 0.3, 0.52, 0.76, 1.0];

/// How wide the cells are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Room {
    /// As high as they are, and smaller if there is little room. If even that is not enough,
    /// the first ones are left out.
    Square,
    /// As wide as there is room, up to this.
    UpTo(Pixels),
}

/// A place in the grid.
#[derive(Clone, Debug)]
pub(crate) struct Cell {
    pub(crate) count: u32,
    /// All about it.
    pub(crate) words: SharedString,
}

/// A chart of cells.
pub(crate) struct Grid {
    title: SharedString,
    room: Room,
    rows: usize,
    /// One column after the other. `None` is no cell, such as a day that is yet to come.
    cells: Vec<Option<Cell>>,
    summary: SharedString,
    /// Beside a row.
    row_names: Vec<(usize, SharedString)>,
    /// Above the column where something begins.
    column_names: Vec<(usize, SharedString)>,
    over: Option<usize>,
    bounds: Bounds<Pixels>,
}

impl Grid {
    pub(crate) fn new(title: impl Into<SharedString>, room: Room, rows: usize) -> Self {
        Self {
            title: title.into(),
            room,
            rows,
            cells: Vec::new(),
            summary: SharedString::default(),
            row_names: Vec::new(),
            column_names: Vec::new(),
            over: None,
            bounds: Bounds::default(),
        }
    }

    /// Names some of the rows.
    #[must_use]
    pub(crate) fn with_rows(mut self, names: Vec<(usize, SharedString)>) -> Self {
        self.row_names = names;
        self
    }

    /// Shows other numbers.
    pub(crate) fn show(
        &mut self,
        cells: Vec<Option<Cell>>,
        summary: SharedString,
        column_names: Vec<(usize, SharedString)>,
        cx: &mut Context<Self>,
    ) {
        self.over = None;
        (self.cells, self.summary, self.column_names) = (cells, summary, column_names);
        cx.notify();
    }

    fn columns(&self) -> usize {
        self.cells.len().div_ceil(self.rows)
    }

    /// Where the cells are, in an area.
    fn placed(&self, bounds: Bounds<Pixels>) -> Placed {
        let room = (bounds.size.width - BESIDE).max(CELL);
        let columns = self.columns().max(1);
        let share = room / drawn(columns as u64);
        let (step, down) = match self.room {
            Room::Square => [share.clamp(LEAST, CELL + GAP); 2].into(),
            Room::UpTo(widest) => (share.min(widest + GAP), CELL + GAP),
        };
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "positive, and a few hundred at most"
        )]
        let fits = ((room + GAP / 2.0) / step + 0.01) as usize;
        Placed {
            start: point(bounds.left() + BESIDE, bounds.top() + HEAD),
            step,
            down,
            first: columns.saturating_sub(fits.max(1)),
        }
    }

    fn cell_at(&self, event: &MouseMoveEvent) -> Option<usize> {
        let placed = self.placed(self.bounds);
        let at = event.position - placed.start;
        if at.x < Pixels::ZERO || at.y < Pixels::ZERO {
            return None;
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "positive, and as small as the window"
        )]
        let (column, row) = (
            (at.x / placed.step) as usize + placed.first,
            (at.y / placed.down) as usize,
        );
        let place = column * self.rows + row;
        let is_cell = row < self.rows && self.cells.get(place)?.is_some();
        is_cell.then_some(place)
    }

    fn point_at(&mut self, over: Option<usize>, cx: &mut Context<Self>) {
        if self.over != over {
            self.over = over;
            cx.notify();
        }
    }
}

struct Placed {
    start: gpui_kit::Point<Pixels>,
    /// From one column to the next.
    step: Pixels,
    /// From one row to the next.
    down: Pixels,
    /// The first column there is room for.
    first: usize,
}

/// How strong a cell is. Steps can be told apart, where a smooth change could not. It goes
/// by the root, since a few days have much more than all others.
fn level(count: u32, most: u32) -> usize {
    if count == 0 || most == 0 {
        return 0;
    }
    let share = (f64::from(count) / f64::from(most)).sqrt();
    match share {
        ..0.3 => 1,
        ..0.55 => 2,
        ..0.8 => 3,
        _ => 4,
    }
}

impl Render for Grid {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let said = self.over.and_then(|over| self.cells.get(over)?.as_ref());
        let said = said.map_or_else(|| self.summary.clone(), |cell| cell.words.clone());
        let this = cx.entity();
        let chart = canvas(
            {
                let this = this.clone();
                move |bounds, _, cx| this.update(cx, |chart, _| chart.bounds = bounds)
            },
            move |bounds, (), window, cx| {
                this.update(cx, |chart, cx| chart.paint(bounds, window, cx));
            },
        );
        let label = SharedString::from(format!("{}: {}", self.title, self.summary));
        div()
            .id(self.title.clone())
            .role(Role::Image)
            .aria_label(label)
            .test_support()
            .w_full()
            .flex()
            .flex_col()
            .gap(space::TIGHT)
            .child(above(self.title.clone(), said, cx))
            .child(
                div()
                    .id("cells")
                    .w_full()
                    .h(HEAD + (CELL + GAP) * drawn(self.rows as u64))
                    .on_mouse_move(cx.listener(|chart, event: &MouseMoveEvent, _, cx| {
                        let over = chart.cell_at(event);
                        chart.point_at(over, cx);
                    }))
                    .on_hover(cx.listener(|chart, is_over: &bool, _, cx| {
                        if !is_over {
                            chart.point_at(None, cx);
                        }
                    }))
                    .child(chart.size_full()),
            )
    }
}

impl Grid {
    fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let palette = cx.strata().palette();
        let placed = self.placed(bounds);
        let counts = self.cells.iter().flatten().map(|cell| cell.count);
        let most = counts.max().unwrap_or_default();
        let (nothing, accent) = (palette.hairline.hsla().opacity(0.6), palette.accent.hsla());
        let color = |count| -> Hsla {
            match level(count, most) {
                0 => nothing,
                level => accent.opacity(LEVELS[level]),
            }
        };
        let at = |column: usize, row: usize| {
            placed.start
                + point(
                    placed.step * drawn(column as u64),
                    placed.down * drawn(row as u64),
                )
        };
        let gap = placed.down * (GAP / (CELL + GAP));
        let of_cell = size(placed.step - gap, placed.down - gap);
        for (place, cell) in self.cells.iter().enumerate() {
            let Some(cell) = cell else { continue };
            let Some(column) = (place / self.rows).checked_sub(placed.first) else {
                continue;
            };
            let area = Bounds::new(at(column, place % self.rows), of_cell);
            let mut quad = fill(area, color(cell.count)).corner_radii(px(3.0));
            if self.over == Some(place) {
                quad = quad
                    .border_widths(px(1.0))
                    .border_color(palette.text.hsla());
            }
            window.paint_quad(quad);
        }
        let mut style = window.text_style();
        style.font_size = text::SMALL.into();
        style.color = palette.muted.hsla();
        let line_height = CELL + GAP;
        let mut words = |text: &SharedString, at, window: &mut Window| {
            let line = shaped_line(text.clone(), &style, window);
            let end = line.width();
            if let Err(error) = line.paint(at, line_height, TextAlign::Left, None, window, cx) {
                log::debug!("could not draw a text: {error:#}");
            }
            end
        };
        for (row, name) in &self.row_names {
            let place = point(
                bounds.left(),
                at(0, *row).y + (of_cell.height - line_height) / 2.0,
            );
            words(name, place, window);
        }
        // A name that would lie on the one before is left out.
        let mut free = bounds.left();
        for (column, name) in &self.column_names {
            let Some(column) = column.checked_sub(placed.first) else {
                continue;
            };
            let place = point(at(column, 0).x, bounds.top());
            if place.x >= free && place.x + px(24.0) < bounds.right() {
                free = place.x + words(name, place, window) + space::SMALL;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whatever_there_is_can_be_told_from_nothing() {
        assert_eq!([level(0, 9), level(0, 0)], [0, 0]);
        assert_eq!([level(1, 1000), level(1000, 1000)], [1, 4]);
        assert_eq!([level(1, 4), level(2, 4), level(4, 4)], [2, 3, 4]);
    }
}
