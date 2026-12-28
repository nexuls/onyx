//! Draws the screen.
//!
//! A screen has thousands of cells and can change with every frame, so it is no
//! tree of elements but one canvas.

use gpui_kit::{
    App, BorderStyle, Bounds, FontStyle, Hsla, Pixels, SharedString, StrikethroughStyle, TextAlign,
    TextRun, UnderlineStyle, Window, fill, outline, point, px, size,
};
use onyx_terminal::{Cursor, CursorShape, Run, Screen};
use onyx_theme::Palette;
use onyx_ui::ToHsla as _;

use super::grid::Grid;

/// What is needed for every stroke.
pub(super) struct Paint<'a> {
    pub(super) grid: &'a Grid,
    pub(super) palette: &'a Palette,
    pub(super) window: &'a mut Window,
    pub(super) cx: &'a mut App,
}

impl Paint<'_> {
    pub(super) fn screen(
        &mut self,
        screen: &Screen,
        focused: bool,
        cursor_is_off: bool,
        composed: Option<&SharedString>,
    ) {
        // All grounds first, so that no letter is cut off by the next cell.
        for (row, line) in screen.rows.iter().enumerate() {
            for run in &line.runs {
                let ground = if run.style.selected {
                    Some(self.palette.selection)
                } else {
                    run.style.ground
                };
                if let Some(ground) = ground {
                    let cells = self.grid.cells(row, run.column, run.columns);
                    self.window.paint_quad(fill(cells, ground.hsla()));
                }
            }
        }
        for (row, line) in screen.rows.iter().enumerate() {
            for run in &line.runs {
                self.run(row, run);
            }
        }
        if let Some(cursor) = &screen.cursor {
            match composed {
                Some(text) => self.composed(cursor, text.clone()),
                None if cursor_is_off => {}
                None => self.cursor(cursor, focused),
            }
        }
    }

    fn run(&mut self, row: usize, run: &Run) {
        let ink = if run.style.selected {
            self.palette.text
        } else {
            run.style.ink
        };
        let ink = ink.hsla();
        let line = run.style.underlined.then_some(UnderlineStyle {
            thickness: px(1.0),
            color: Some(ink),
            wavy: false,
        });
        let through = run.style.struck.then_some(StrikethroughStyle {
            thickness: px(1.0),
            color: Some(ink),
        });
        let mut font = if run.style.bold {
            self.grid.bold()
        } else {
            self.grid.font.clone()
        };
        if run.style.italic {
            font.style = FontStyle::Italic;
        }
        let style = TextRun {
            len: run.text.len(),
            font,
            color: ink,
            background_color: None,
            underline: line,
            strikethrough: through,
        };
        self.text(row, run.column, run.columns, run.text.clone().into(), style);
    }

    fn text(
        &mut self,
        row: usize,
        column: usize,
        columns: usize,
        text: SharedString,
        run: TextRun,
    ) {
        let origin = self.grid.corner(row, column);
        // Characters of one column stay in theirs, whatever the font thinks.
        let single = text.len() == columns;
        let width = single.then_some(self.grid.cell.width);
        let line = self
            .window
            .text_system()
            .shape_line(text, self.grid.font_size, &[run], width);
        let height = self.grid.cell.height;
        // Fails only without a font, and then nothing can be drawn at all.
        let _ = line.paint(origin, height, TextAlign::Left, None, self.window, self.cx);
    }

    fn plain(&self, len: usize, color: Hsla) -> TextRun {
        TextRun {
            len,
            font: self.grid.font.clone(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        }
    }

    fn cursor(&mut self, cursor: &Cursor, focused: bool) {
        let color = self.palette.accent.hsla();
        let cells = self.grid.cells(cursor.row, cursor.column, cursor.columns);
        if !focused {
            let frame = outline(cells, color, BorderStyle::Solid);
            self.window.paint_quad(frame);
            return;
        }
        let thin = px(2.0);
        let part: Bounds<Pixels> = match cursor.shape {
            CursorShape::Block => cells,
            CursorShape::Beam => Bounds::new(cells.origin, size(thin, cells.size.height)),
            CursorShape::Underline => Bounds::new(
                cells.origin + point(px(0.0), cells.size.height - thin),
                size(cells.size.width, thin),
            ),
        };
        self.window.paint_quad(fill(part, color));
        if cursor.shape == CursorShape::Block && !cursor.text.trim().is_empty() {
            let run = self.plain(cursor.text.len(), self.palette.on_accent.hsla());
            let text = cursor.text.clone().into();
            self.text(cursor.row, cursor.column, cursor.columns, text, run);
        }
    }

    /// Text that is not settled yet covers what comes after the cursor.
    fn composed(&mut self, cursor: &Cursor, text: SharedString) {
        let color = self.palette.text.hsla();
        let run = TextRun {
            underline: Some(UnderlineStyle {
                thickness: px(1.0),
                color: Some(color),
                wavy: false,
            }),
            ..self.plain(text.len(), color)
        };
        let font_size = self.grid.font_size;
        let line = self
            .window
            .text_system()
            .shape_line(text, font_size, &[run], None);
        let origin = self.grid.corner(cursor.row, cursor.column);
        let height = self.grid.cell.height;
        let ground = Bounds::new(origin, size(line.width(), height));
        self.window
            .paint_quad(fill(ground, self.palette.raised.hsla()));
        let _ = line.paint(origin, height, TextAlign::Left, None, self.window, self.cx);
    }
}
