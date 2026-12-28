//! Tests with real programs, in temporary folders.

use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use onyx_testkit::Tree;

use super::*;
use crate::colors::tests::colors;

struct Desk {
    terminal: Terminal,
    notes: Receiver<Note>,
    tree: Tree,
}

/// Runs a script in a terminal of 20 columns and 4 lines.
fn run(script: &str) -> Desk {
    let tree = Tree::new(&["inside/"]);
    let (sender, notes) = channel();
    let program = Program::Other("/bin/sh".into(), vec!["-c".into(), script.into()]);
    let size = ScreenSize::new(20, 4, (8, 16));
    let terminal = Terminal::start(
        &program,
        &tree.path(),
        size,
        colors(),
        &Settings::default(),
        move |note| {
            let _ = sender.send(note);
        },
    );
    Desk {
        terminal: terminal.unwrap(),
        notes,
        tree,
    }
}

impl Desk {
    #[track_caller]
    fn wait(&self, what: &str, done: impl Fn(&Terminal) -> bool) {
        let start = Instant::now();
        while !done(&self.terminal) {
            let lines = [0, 1, 2, 3].map(|row| self.terminal.screen().line(row));
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "{what}: {lines:?}"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[track_caller]
    fn wait_for_line(&self, row: usize, wanted: &str) {
        self.wait(wanted, |terminal| terminal.screen().line(row) == wanted);
    }
}

#[test]
fn a_program_reads_keys_and_writes_to_the_screen() {
    let desk = run("pwd > where; stty size; read line; echo \"got $line\"");
    desk.wait_for_line(0, "4 20");
    desk.terminal.type_text("hey");
    assert!(desk.terminal.press(Press {
        key: "enter",
        held: Held::default()
    }));
    desk.wait_for_line(2, "got hey");
    let start = Instant::now();
    while desk.notes.recv_timeout(Duration::from_secs(10)) != Ok(Note::Ended) {
        assert!(start.elapsed() < Duration::from_secs(10));
    }
    let place = std::fs::canonicalize(desk.tree.path().as_path()).unwrap();
    let written = std::fs::read_to_string(desk.tree.at("where")).unwrap();
    assert_eq!(written.trim(), place.to_str().unwrap());
    // What is typed after the end hurts nobody.
    desk.terminal.type_text("x");
    desk.terminal.resize(ScreenSize::new(0, 0, (0, 0)));
}

#[test]
fn questions_of_programs_are_answered() {
    // Asks where the cursor is, which `vim` does as well, and shows the answer
    // without its first character.
    let desk = run(
        "stty raw -echo; printf 'ab\\033[6n'; a=$(head -c 6 | tail -c 5); \
                    stty sane; echo; echo \"$a\"; sleep 30",
    );
    desk.wait_for_line(1, "[1;3R");
}

#[test]
fn a_smaller_screen_breaks_lines_anew() {
    let desk = run("printf 'aaaaabbbbbccccc'; sleep 30");
    desk.wait_for_line(0, "aaaaabbbbbccccc");
    desk.terminal.resize(ScreenSize::new(5, 4, (8, 16)));
    // The beginning goes up, out of sight, but not away.
    desk.wait_for_line(0, "ccccc");
    desk.terminal.scroll(2);
    assert_eq!(desk.terminal.screen().line(0), "aaaaa");
    desk.terminal.resize(ScreenSize::new(20, 4, (8, 16)));
    desk.wait_for_line(0, "aaaaabbbbbccccc");
}

#[test]
fn old_lines_can_be_seen_and_copied() {
    let desk = run("for i in 1 2 3 4 5 6 7 8; do echo \"line $i\"; done; printf end; sleep 30");
    desk.wait_for_line(3, "end");
    desk.terminal.scroll(2);
    let screen = desk.terminal.screen();
    assert_eq!(screen.line(0), "line 4");
    assert_eq!((screen.above, screen.below), (3, 2));
    assert_eq!(screen.cursor, None);
    let place = |row, column, right_half| Place {
        row,
        column,
        right_half,
    };
    desk.terminal
        .select(SelectBy::Character, place(0, 5, false));
    assert_eq!(desk.terminal.selected(), None);
    desk.terminal.select_to(place(1, 3, true));
    assert_eq!(desk.terminal.selected().unwrap(), "4\nline");
    desk.terminal.select(SelectBy::Word, place(0, 1, false));
    assert_eq!(desk.terminal.selected().unwrap(), "line");
    desk.terminal.select_everything();
    let everything = desk.terminal.selected().unwrap();
    assert!(everything.starts_with("line 1\n") && everything.contains("end"));
    // Typing shows the end again.
    desk.terminal.type_text("x");
    assert_eq!(desk.terminal.screen().below, 0);
    assert_eq!(desk.terminal.selected(), None);
}

/// Needs a shell that waits, with the groups that only an interactive one makes.
#[cfg(target_os = "linux")]
#[test]
fn a_running_program_has_a_name() {
    let tree = Tree::new(&["inside/"]);
    let program = Program::Other("/bin/sh".into(), vec!["-i".into()]);
    let size = ScreenSize::new(40, 10, (8, 16));
    let terminal = Terminal::start(
        &program,
        &tree.path(),
        size,
        colors(),
        &Settings::default(),
        |_| {},
    )
    .unwrap();
    let desk = Desk {
        terminal,
        notes: channel().1,
        tree,
    };
    let running = |terminal: &Terminal| terminal.activity()().running;
    desk.terminal.type_text("cd inside; sleep 30\r");
    desk.wait("sleep", |terminal| {
        running(terminal).as_deref() == Some("sleep")
    });
    let folder = desk.terminal.activity()().folder.unwrap();
    assert_eq!(folder.name().unwrap().display().to_string(), "inside");
    let _ = desk.terminal.press(Press {
        key: "c",
        held: Held {
            control: true,
            ..Held::default()
        },
    });
    desk.wait("the prompt", |terminal| running(terminal).is_none());
}

/// The library forgets what it has read when the shell is gone while somebody looks
/// at the screen, unless the terminal is held open.
#[test]
fn the_last_words_are_kept_while_the_screen_is_drawn() {
    let desk = run("sleep 0.1; echo oops");
    let drawing = desk.terminal.screen.lock();
    std::thread::sleep(Duration::from_millis(300));
    drop(drawing);
    while desk.notes.recv_timeout(Duration::from_secs(10)).unwrap() != Note::Ended {}
    assert_eq!(desk.terminal.screen().line(0), "oops");
}
