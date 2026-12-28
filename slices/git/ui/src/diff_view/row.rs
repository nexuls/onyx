//! One row of a file, as an element that a screen reader can find.

use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Pixels, Role, SharedString, canvas, div, relative};
use onyx_git::{Pair, Row, Sheet, Side};
use onyx_ui::ToHsla as _;

use super::chosen::Half;
use super::file::Lines;
use super::paint::{Code, Drawing, Painter, Style};

/// Draws a row of these lines at a height below the start of its file.
pub(super) fn row(
    lines: &Lines,
    place: usize,
    top: Pixels,
    height: Pixels,
    chosen: Option<Half>,
    style: &Rc<Style>,
) -> Option<AnyElement> {
    let row = *lines.rows.get(place)?;
    let piece = lines.piece(place);
    let drawing = drawing(lines, row)?;
    // Above the text, so it has to let it through.
    let chosen_ink = style.inks.palette.accent.hsla().opacity(0.16);
    let ground = chosen.map(|half| {
        let ground = div().absolute().top_0().h_full().bg(chosen_ink);
        match half {
            Half::Whole => ground.left_0().w_full(),
            Half::Old => ground.left_0().w(relative(0.5)),
            Half::New => ground.right_0().w(relative(0.5)),
        }
    });
    let style = Rc::clone(style);
    let element = div()
        .id(("row", place))
        .role(role(&drawing))
        .aria_label(words(&drawing))
        .when(chosen.is_some(), |row| row.aria_selected(true))
        .absolute()
        .top(top)
        .left_0()
        .w_full()
        .h(height);
    let paint = move |bounds, (), window: &mut _, cx: &mut _| {
        let style = &*style;
        let mut painter = Painter {
            style,
            piece,
            window,
            cx,
        };
        painter.draw(&drawing, bounds);
    };
    let canvas = canvas(|_, _, _| {}, paint).size_full();
    Some(element.child(canvas).children(ground).into_any_element())
}

fn drawing(lines: &Lines, row: Row) -> Option<Drawing> {
    let code = |line: usize| {
        Some(Code {
            line: lines.sheet.lines.get(line)?.clone(),
            colors: lines.colors.get(line).cloned(),
        })
    };
    Some(match row {
        Row::Hunk(hunk) => Drawing::Hunk(hunk_words(&lines.sheet, hunk)?),
        Row::Line(line) => Drawing::Line(code(line)?),
        Row::Pair(Pair::Old(old)) => Drawing::Pair(code(old), None),
        Row::Pair(Pair::New(new)) => Drawing::Pair(None, code(new)),
        Row::Pair(Pair::Both { old, new }) => Drawing::Pair(code(old), code(new)),
    })
}

/// Where a hunk starts, and in which function.
fn hunk_words(sheet: &Sheet, hunk: usize) -> Option<SharedString> {
    let number = first_number(sheet, hunk)?;
    let hunk = sheet.hunks.get(hunk)?;
    Some(match hunk.heading.trim() {
        "" => format!("Line {number}").into(),
        heading => format!("Line {number}  ·  {heading}").into(),
    })
}

/// The number of the first line of a hunk.
pub(super) fn first_number(sheet: &Sheet, hunk: usize) -> Option<u32> {
    let first = sheet.hunks.get(hunk)?.lines.start;
    Some(match sheet.lines.get(first)?.side {
        Side::Old(number) | Side::New(number) | Side::Both { new: number, .. } => number,
    })
}

fn role(drawing: &Drawing) -> Role {
    match drawing {
        Drawing::Hunk(_) => Role::Label,
        Drawing::Line(code) => match code.line.side {
            Side::Old(_) => Role::ContentDeletion,
            Side::New(_) => Role::ContentInsertion,
            Side::Both { .. } => Role::Code,
        },
        Drawing::Pair(..) => Role::Code,
    }
}

/// The row for people who hear it. A line that stayed is said once, also if it is
/// drawn on both sides.
fn words(drawing: &Drawing) -> SharedString {
    let line = |code: &Code| {
        let text = &code.line.text;
        match code.line.side {
            Side::Old(number) => format!("Removed {number}: {text}"),
            Side::New(number) => format!("Added {number}: {text}"),
            Side::Both { new, .. } => format!("{new}: {text}"),
        }
    };
    match drawing {
        Drawing::Hunk(words) => words.clone(),
        Drawing::Pair(Some(old), Some(new)) if old.line.side != new.line.side => {
            format!("{}. {}", line(old), line(new)).into()
        }
        Drawing::Line(code) | Drawing::Pair(Some(code), _) | Drawing::Pair(None, Some(code)) => {
            line(code).into()
        }
        Drawing::Pair(None, None) => SharedString::default(),
    }
}
