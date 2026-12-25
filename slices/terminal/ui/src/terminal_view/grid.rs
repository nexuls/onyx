//! [`Grid`]: where the cells of the screen are, in pixels.

use std::time::Duration;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{App, Bounds, Font, FontWeight, Pixels, Point, Window, font, point, px, size};
use onyx_terminal::{Place, ScreenSize};

/// How long the size must stay the same before the shell hears of it.
pub(super) const REST: Duration = Duration::from_millis(80);
/// The height of a line for text of a height of one.
const LINE: f32 = 1.35;

/// Every cell has the same size, whatever is in it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Grid {
    pub(super) area: Bounds<Pixels>,
    pub(super) cell: gpui_kit::Size<Pixels>,
    pub(super) font: Font,
    pub(super) font_size: Pixels,
}

impl Grid {
    pub(super) fn new(area: Bounds<Pixels>, window: &Window, cx: &App) -> Self {
        let font = font(cx.theme().mono_font_family.clone());
        let font_size = cx.theme().mono_font_size;
        let text = window.text_system();
        let width = text.ch_advance(text.resolve_font(&font), font_size);
        // Whole lines meet, so that drawings made of characters have no gaps.
        let scale = window.scale_factor();
        let height = px((f32::from(font_size) * LINE * scale).round() / scale);
        let width = width.unwrap_or(font_size * 0.6);
        Self {
            area,
            cell: size(width, height),
            font,
            font_size,
        }
    }

    pub(super) fn bold(&self) -> Font {
        Font {
            weight: FontWeight::BOLD,
            ..self.font.clone()
        }
    }

    pub(super) fn size(&self) -> ScreenSize {
        let whole = |length: Pixels, cell: Pixels| whole(length / cell);
        let pixels = |length: Pixels| u16::try_from(whole(length, px(1.0))).unwrap_or(1);
        ScreenSize::new(
            whole(self.area.size.width, self.cell.width),
            whole(self.area.size.height, self.cell.height),
            (pixels(self.cell.width), pixels(self.cell.height)),
        )
    }

    /// The corner of a cell.
    #[allow(clippy::cast_precision_loss, reason = "a screen has few cells")]
    pub(super) fn corner(&self, row: usize, column: usize) -> Point<Pixels> {
        let (row, column) = (row as f32, column as f32);
        self.area.origin + point(self.cell.width * column, self.cell.height * row)
    }

    pub(super) fn cells(&self, row: usize, column: usize, columns: usize) -> Bounds<Pixels> {
        Bounds::from_corners(
            self.corner(row, column),
            self.corner(row + 1, column + columns),
        )
    }

    /// The cell at a place in the window, or the closest one.
    pub(super) fn place(&self, at: Point<Pixels>) -> Place {
        let from = at - self.area.origin;
        let column = (from.x / self.cell.width).max(0.0);
        Place {
            row: whole(from.y / self.cell.height),
            column: whole(column),
            right_half: column.fract() >= 0.5,
        }
    }
}

/// How often something fits, which is never less than not at all.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the conversion ends at the bounds, and that is what is wanted"
)]
fn whole(times: f32) -> usize {
    times.max(0.0) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_are_cells() {
        let grid = Grid {
            area: Bounds::new(point(px(100.0), px(50.0)), size(px(85.0), px(65.0))),
            cell: size(px(8.0), px(20.0)),
            font: font("any"),
            font_size: px(14.0),
        };
        assert_eq!(grid.size(), ScreenSize::new(10, 3, (8, 20)));
        let place = |x: f32, y: f32| {
            let place = grid.place(point(px(x), px(y)));
            (place.row, place.column, place.right_half)
        };
        assert_eq!(place(100.0, 50.0), (0, 0, false));
        assert_eq!(place(113.0, 91.0), (2, 1, true));
        assert_eq!(place(0.0, 0.0), (0, 0, false));
        assert_eq!(grid.corner(2, 1), point(px(108.0), px(90.0)));
    }
}
