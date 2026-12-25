//! [`Screen`]: what a terminal shows at one moment.
//!
//! The lock on the real screen is held only while this is made, so drawing never
//! keeps a program waiting.

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::index::{Column, Point};
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::{RenderableContent, Term, TermMode};
use alacritty_terminal::vte::ansi::{Color as Asked, CursorShape as Shape, NamedColor};
use onyx_theme::Color;

use crate::Colors;

/// Everything there is to draw.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Screen {
    /// The lines, from the top.
    pub rows: Vec<Row>,
    /// Where the program writes next, if that is on screen and it shows it.
    pub cursor: Option<Cursor>,
    /// How many lines are above the screen.
    pub above: usize,
    /// How many are below, which is none unless the user looks back.
    pub below: usize,
    /// Whether the program wants to know about the mouse.
    pub takes_mouse: bool,
}

/// A line of the screen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    /// Its parts, without the empty ones.
    pub runs: Vec<Run>,
}

/// A piece of a line that looks the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// Where it begins.
    pub column: usize,
    /// How many columns it takes. Not always the number of characters.
    pub columns: usize,
    /// What it says.
    pub text: String,
    /// How it looks.
    pub style: Style,
}

/// How a piece of text looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools, reason = "any of them can go together")]
pub struct Style {
    /// The colour of the text.
    pub ink: Color,
    /// The colour behind it, if it is not the usual one.
    pub ground: Option<Color>,
    /// Heavier than usual.
    pub bold: bool,
    /// Slanted.
    pub italic: bool,
    /// With a line below, of any kind.
    pub underlined: bool,
    /// With a line through it.
    pub struck: bool,
    /// Chosen by the user.
    pub selected: bool,
}

/// Where the program writes next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cursor {
    /// The line, from the top.
    pub row: usize,
    /// The column.
    pub column: usize,
    /// Two for a wide character.
    pub columns: usize,
    /// What it looks like.
    pub shape: CursorShape,
    /// What is under it, to be drawn in another colour.
    pub text: String,
}

/// The shapes a program can choose from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorShape {
    /// The whole cell.
    Block,
    /// A line below.
    Underline,
    /// A line on the left.
    Beam,
}

impl Screen {
    pub(crate) fn of<T: EventListener>(term: &Term<T>, colors: &Colors) -> Self {
        let content = term.renderable_content();
        let above = term.history_size() - content.display_offset;
        let below = content.display_offset;
        let takes_mouse = content.mode.intersects(TermMode::MOUSE_MODE);
        let cursor = cursor(term, &content);
        let mut rows = vec![Row::default(); term.screen_lines()];
        let RenderableContent {
            display_iter,
            selection,
            colors: changed,
            ..
        } = content;
        for cell in display_iter {
            let place = viewport_row(cell.point, below).and_then(|row| rows.get_mut(row));
            let spacer = Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER;
            let Some(row) = place.filter(|_| !cell.flags.intersects(spacer)) else {
                continue;
            };
            let selected = selection.is_some_and(|range| range.contains(cell.point));
            let style = style(
                &cell,
                selected,
                |asked| colors.resolve(asked, changed),
                colors,
            );
            row.add(cell.point.column, &cell, style);
        }
        Self {
            rows,
            cursor,
            above,
            below,
            takes_mouse,
        }
    }

    /// The text of a line, for tests and for those who cannot see it.
    #[must_use]
    pub fn line(&self, row: usize) -> String {
        let mut line = String::new();
        let mut end = 0;
        for run in self.rows.get(row).into_iter().flat_map(|row| &row.runs) {
            line.extend(std::iter::repeat_n(' ', run.column - end));
            line.push_str(&run.text);
            end = run.column + run.columns;
        }
        line.truncate(line.trim_end().len());
        line
    }
}

impl Row {
    fn add(&mut self, column: Column, cell: &Cell, style: Style) {
        let blank = matches!(cell.c, ' ' | '\t' | '\0');
        let bare = style.ground.is_none() && !style.selected;
        if blank && bare && !style.underlined && !style.struck {
            return;
        }
        let wide = cell.flags.contains(Flags::WIDE_CHAR);
        let zerowidth = cell.zerowidth().unwrap_or_default();
        // Fonts disagree about the width of everything else, so each of those
        // is put in its place on its own.
        let simple = cell.c.is_ascii() && !wide && zerowidth.is_empty();
        let character = if blank { ' ' } else { cell.c };
        if let Some(run) = self.runs.last_mut()
            && simple
            && run.style == style
            && run.column + run.columns == column.0
            && run.text.len() == run.columns
        {
            run.text.push(character);
            run.columns += 1;
            return;
        }
        let text = std::iter::once(character).chain(zerowidth.iter().copied());
        self.runs.push(Run {
            column: column.0,
            columns: if wide { 2 } else { 1 },
            text: text.collect(),
            style,
        });
    }
}

fn style(cell: &Cell, selected: bool, resolve: impl Fn(Asked) -> Color, colors: &Colors) -> Style {
    let flags = cell.flags;
    let usual = cell.bg == Asked::Named(NamedColor::Background);
    let (mut ink, mut ground) = (resolve(cell.fg), (!usual).then(|| resolve(cell.bg)));
    if flags.contains(Flags::DIM) {
        ink = colors.dim(ink);
    }
    if flags.contains(Flags::INVERSE) {
        let behind = ground.unwrap_or_else(|| resolve(cell.bg));
        (ink, ground) = (behind, Some(ink));
    }
    if flags.contains(Flags::HIDDEN) {
        ink = ground.unwrap_or(colors.ground);
    }
    Style {
        ink,
        ground,
        bold: flags.contains(Flags::BOLD),
        italic: flags.contains(Flags::ITALIC),
        underlined: flags.intersects(Flags::ALL_UNDERLINES),
        struck: flags.contains(Flags::STRIKEOUT),
        selected,
    }
}

fn cursor<T>(term: &Term<T>, content: &RenderableContent<'_>) -> Option<Cursor> {
    let shape = match content.cursor.shape {
        Shape::Hidden => return None,
        Shape::Block | Shape::HollowBlock => CursorShape::Block,
        Shape::Underline => CursorShape::Underline,
        Shape::Beam => CursorShape::Beam,
    };
    let point = content.cursor.point;
    let row = viewport_row(point, content.display_offset)?;
    let cell = &term.grid()[point];
    let wide = cell.flags.contains(Flags::WIDE_CHAR);
    let hidden = cell.flags.contains(Flags::HIDDEN);
    (row < term.screen_lines()).then(|| Cursor {
        row,
        column: point.column.0,
        columns: if wide { 2 } else { 1 },
        shape,
        text: if hidden { ' ' } else { cell.c }.to_string(),
    })
}

/// Lines above the screen have negative numbers.
fn viewport_row(point: Point, below: usize) -> Option<usize> {
    let below = i32::try_from(below).ok()?;
    usize::try_from(point.line.0 + below).ok()
}

#[cfg(test)]
mod tests;
