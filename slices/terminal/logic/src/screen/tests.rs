//! Tests of what a screen shows for the codes that a program writes.

use alacritty_terminal::event::VoidListener;
use alacritty_terminal::term::Config;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::vte::ansi::Processor;

use super::*;
use crate::colors::tests::colors;

/// A screen of 10 columns and 3 lines after a program wrote this.
fn screen(written: &str) -> Screen {
    let mut term = Term::new(Config::default(), &TermSize::new(10, 3), VoidListener);
    let mut parser: Processor = Processor::new();
    parser.advance(&mut term, written.as_bytes());
    Screen::of(&term, &colors())
}

#[test]
fn equal_cells_are_one_run() {
    let screen = screen("ab \x1b[31mcd\x1b[0m\r\n\r\n  e");
    let runs = &screen.rows[0].runs;
    let texts: Vec<_> = runs
        .iter()
        .map(|run| (run.column, run.text.as_str()))
        .collect();
    assert_eq!(texts, [(0, "ab"), (3, "cd")]);
    assert_eq!(runs[0].style.ink, colors().text);
    assert_eq!(runs[1].style.ink, colors().ansi[1]);
    assert_eq!(screen.rows[1], Row::default());
    assert_eq!([0, 1, 2].map(|row| screen.line(row)), ["ab cd", "", "  e"]);
}

#[test]
fn wide_and_joined_characters_keep_their_columns() {
    let screen = screen("a漢b\r\ne\u{301}x\r\n→→");
    let columns = |row: usize| {
        let runs = screen.rows[row].runs.iter();
        runs.map(|run| (run.column, run.columns, run.text.clone()))
            .collect::<Vec<_>>()
    };
    let run = |column, columns, text: &str| (column, columns, text.to_owned());
    assert_eq!(
        columns(0),
        [run(0, 1, "a"), run(1, 2, "漢"), run(3, 1, "b")]
    );
    assert_eq!(columns(1), [run(0, 1, "e\u{301}"), run(1, 1, "x")]);
    assert_eq!(columns(2), [run(0, 1, "→"), run(1, 1, "→")]);
}

#[test]
fn styles_are_understood() {
    let first = |written: &str| screen(written).rows[0].runs[0].style;
    let bold = first("\x1b[1;3;4;9mx");
    assert!(bold.bold && bold.italic && bold.underlined && bold.struck);
    let inverse = first("\x1b[7mx");
    assert_eq!(inverse.ink, colors().ground);
    assert_eq!(inverse.ground, Some(colors().text));
    let hidden = first("\x1b[8;44mx");
    assert_eq!(Some(hidden.ink), hidden.ground);
    // Also where there is nothing to read.
    assert_eq!(first("\x1b[42m  ").ground, Some(colors().ansi[2]));
}

#[test]
fn the_cursor_is_where_the_program_writes() {
    let cursor = screen("ab\r\nc").cursor.unwrap();
    assert_eq!((cursor.row, cursor.column), (1, 1));
    assert_eq!(cursor.shape, CursorShape::Block);
    assert_eq!(screen("ab\x1b[D").cursor.unwrap().text, "b");
    assert_eq!(screen("\x1b[6 q").cursor.unwrap().shape, CursorShape::Beam);
    assert_eq!(screen("\x1b[?25l").cursor, None);
}
