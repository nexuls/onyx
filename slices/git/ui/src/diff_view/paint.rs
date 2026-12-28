//! Draws the rows of a file.
//!
//! A frame shows up to a few hundred lines, each with many colours, so a row places
//! its text by hand instead of nesting boxes.

use std::ops::Range;
use std::rc::Rc;

use gpui_kit::{
    App, Bounds, ContentMask, FontStyle, Hsla, Pixels, SharedString, TextAlign, TextRun, Window,
    fill, point, px, size,
};
use onyx_git::{Colors, SheetLine, Side, Token};
use onyx_ui::ToHsla as _;
use onyx_ui::tokens::space;

use super::inks::{Inks, Inkwell};
use super::metrics::Widths;

/// What all rows have in common.
#[derive(Debug)]
pub(super) struct Style {
    pub(super) inks: Inks,
    pub(super) widths: Widths,
    /// How far the code is scrolled to the side.
    pub(super) across: Pixels,
    /// How wide a piece of code is, if long lines are broken.
    pub(super) wrap: Option<Pixels>,
}

/// A line with its colours, which may not be known yet.
#[derive(Clone, Debug)]
pub(super) struct Code {
    pub(super) line: SheetLine,
    pub(super) colors: Option<Rc<Colors>>,
}

/// What a row shows.
#[derive(Clone, Debug)]
pub(super) enum Drawing {
    /// The start of a hunk, in words.
    Hunk(SharedString),
    /// A line over the full width, with both numbers.
    Line(Code),
    /// An old and a new line beside each other.
    Pair(Option<Code>, Option<Code>),
}

/// The numbers of a line that have a place.
#[derive(Clone, Copy)]
enum Numbers {
    Both,
    Old,
    New,
}

pub(super) struct Painter<'a> {
    pub(super) style: &'a Style,
    /// Which piece of a broken line it is.
    pub(super) piece: usize,
    pub(super) window: &'a mut Window,
    pub(super) cx: &'a mut App,
}

impl Painter<'_> {
    pub(super) fn draw(&mut self, drawing: &Drawing, row: Bounds<Pixels>) {
        let palette = std::sync::Arc::clone(&self.style.inks.palette);
        match drawing {
            Drawing::Hunk(words) => {
                self.window.paint_quad(fill(row, palette.hover.hsla()));
                let left = self.style.widths.before_code(1.0);
                let run = self.run(words.len(), palette.muted.hsla());
                self.text(words.clone(), &[run], row.left() + left, row);
            }
            Drawing::Line(code) => self.line(code, Numbers::Both, row),
            Drawing::Pair(old, new) => {
                let half = (row.size.width / 2.0).floor();
                let middle = row.left() + half;
                let left = Bounds::from_corners(row.origin, point(middle, row.bottom()));
                let right = Bounds::from_corners(point(middle, row.top()), row.bottom_right());
                for (code, numbers, part) in [(old, Numbers::Old, left), (new, Numbers::New, right)]
                {
                    match code {
                        Some(code) => self.line(code, numbers, part),
                        None => self.window.paint_quad(fill(part, palette.hover.hsla())),
                    }
                }
                let edge = Bounds::new(right.origin, size(px(1.0), row.size.height));
                self.window.paint_quad(fill(edge, palette.hairline.hsla()));
            }
        }
    }

    fn line(&mut self, code: &Code, numbers: Numbers, area: Bounds<Pixels>) {
        let style = self.style;
        let inks = style.inks.on(code.line.side);
        if let Some(ground) = inks.line {
            self.window.paint_quad(fill(area, ground));
        }
        let (old, new) = match code.line.side {
            Side::Old(old) => (Some(old), None),
            Side::New(new) => (None, Some(new)),
            Side::Both { old, new } => (Some(old), Some(new)),
        };
        let columns: &[_] = match numbers {
            Numbers::Both => &[old, new],
            Numbers::Old => &[old],
            Numbers::New => &[new],
        };
        let mut left = area.left();
        for number in columns {
            left += style.widths.number;
            if let Some(number) = number.filter(|_| self.piece == 0) {
                let number = SharedString::from(number.to_string());
                let run = self.run(number.len(), inks.quiet);
                let width = style.widths.letter * number.len();
                self.text(number, &[run], left - space::SMALL - width, area);
            }
        }
        let sign = match code.line.side {
            Side::Old(_) => "−",
            Side::New(_) => "+",
            Side::Both { .. } => "",
        };
        if !sign.is_empty() && self.piece == 0 {
            let run = self.run(sign.len(), inks.sign);
            self.text(sign.into(), &[run], left, area);
        }
        let start = point(left + style.widths.sign(), area.top());
        let mut bounds = Bounds::from_corners(start, area.bottom_right());
        if let Some(room) = style.wrap {
            // What does not fit is on the next row.
            bounds.size.width = bounds.size.width.min(room);
        }
        let piece = self.piece;
        self.window
            .with_content_mask(Some(ContentMask { bounds }), |window| {
                let cx = &mut *self.cx;
                let mut painter = Painter {
                    style,
                    piece,
                    window,
                    cx,
                };
                painter.code(code, inks, bounds);
            });
    }

    fn code(&mut self, code: &Code, inks: &Inkwell, area: Bounds<Pixels>) {
        let before = self.style.wrap.unwrap_or_default() * self.piece;
        let left = area.left() - self.style.across - before;
        let text = SharedString::from(std::sync::Arc::clone(&code.line.text));
        let mut runs = Vec::new();
        let mut from = 0;
        for (part, token) in code.colors.iter().flat_map(|colors| colors.iter()) {
            let Range { start, end } = *part;
            if start > from {
                runs.push(self.run(start - from, inks.plain));
            }
            let mut run = self.run(end - start, inks.token(*token));
            if *token == Token::Comment {
                run.font.style = FontStyle::Italic;
            }
            runs.push(run);
            from = end;
        }
        if text.len() > from {
            runs.push(self.run(text.len() - from, inks.plain));
        }
        let size = self.style.widths.font_size;
        let shaped = self
            .window
            .text_system()
            .shape_line(text, size, &runs, None);
        for part in &code.line.differences {
            let from = left + shaped.x_for_index(part.start);
            let to = left + shaped.x_for_index(part.end);
            let place = Bounds::from_corners(point(from, area.top()), point(to, area.bottom()));
            let mark = fill(place, inks.word).corner_radii(px(3.0));
            self.window.paint_quad(mark);
        }
        let end = left + shaped.width();
        // Fails only without a font, and then nothing can be drawn at all.
        let origin = point(left, area.top());
        let height = area.size.height;
        let _ = shaped.paint(origin, height, TextAlign::Left, None, self.window, self.cx);
        if !code.line.ended && !matches!(code.line.side, Side::Both { .. }) {
            let words = SharedString::from("no line break at the end");
            let mut run = self.run(words.len(), inks.quiet);
            run.font.style = FontStyle::Italic;
            self.text(words, &[run], end + space::MEDIUM, area);
        }
    }

    fn text(&mut self, text: SharedString, runs: &[TextRun], left: Pixels, row: Bounds<Pixels>) {
        let size = self.style.widths.font_size;
        let line = self.window.text_system().shape_line(text, size, runs, None);
        let origin = point(left, row.top());
        let height = row.size.height;
        // Fails only without a font, and then nothing can be drawn at all.
        let _ = line.paint(origin, height, TextAlign::Left, None, self.window, self.cx);
    }

    fn run(&self, len: usize, color: Hsla) -> TextRun {
        TextRun {
            len,
            font: self.style.widths.font.clone(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        }
    }
}
