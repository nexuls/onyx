//! Tests of the terminal with simulated keys and a real shell.

use std::time::{Duration, Instant};

use gpui_kit::{AnyWindowHandle, Entity, Modifiers, TestAppContext, VisualTestContext};
use gpui_kit::{WindowOptions, point, px};
use onyx_testkit::Tree;

use super::*;

struct Desk {
    /// Holds the folder until the end of the test.
    #[cfg_attr(
        not(target_os = "linux"),
        expect(dead_code, reason = "only a test for Linux reads it")
    )]
    tree: Tree,
    window: AnyWindowHandle,
    view: Entity<TerminalView>,
    events: async_channel::Receiver<TerminalEvent>,
}

impl Desk {
    /// Runs `sh` with these arguments.
    async fn new(arguments: &[&str], cx: &mut TestAppContext) -> Self {
        let tree = Tree::new(&["inside/"]);
        let folder = tree.path();
        let arguments = arguments.iter().map(ToString::to_string).collect();
        let program = Program::Other("/bin/sh".into(), arguments);
        // The shell is another process.
        cx.executor().allow_parking();
        let opening = cx.update(|cx| {
            gpui_kit::init(cx);
            onyx_ui::init(cx);
            crate::init(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
                let view = cx.new(|cx| TerminalView::new(program, folder, cx));
                window.focus(&view.focus_handle(cx), cx);
                view
            })
        });
        let (window, view) = opening.await.unwrap();
        let (sender, events) = async_channel::unbounded();
        cx.update(|cx| {
            cx.subscribe(&view, move |_, event: &TerminalEvent, _| {
                sender.try_send(*event).unwrap();
            })
            .detach();
        });
        Self {
            tree,
            window,
            view,
            events,
        }
    }

    #[track_caller]
    fn wait(&self, what: &str, cx: &mut TestAppContext, done: impl Fn(&TerminalView) -> bool) {
        let start = Instant::now();
        while !cx.update(|cx| done(self.view.read(cx))) {
            cx.executor().advance_clock(Duration::from_millis(100));
            cx.update_window(self.window, |_, window, cx| window.draw(cx).clear(cx))
                .unwrap();
            cx.run_until_parked();
            let first = cx.update(|cx| self.view.read(cx).screen.line(0));
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "{what}: {first:?}"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[track_caller]
    fn wait_for_line(&self, row: usize, wanted: &str, cx: &mut TestAppContext) {
        self.wait(wanted, cx, |view| view.screen.line(row) == wanted);
    }
}

#[gpui_kit::test]
async fn keys_go_to_the_shell(cx: &mut TestAppContext) {
    let script = "printf 'ready\\n'; read a; printf \"$a\" | od -An -c; exec cat";
    let desk = Desk::new(&["-c", script], cx).await;
    desk.wait_for_line(0, "ready", cx);
    // Tab does not move the focus.
    cx.simulate_keystrokes(desk.window, "a space tab B enter");
    desk.wait_for_line(2, "   a      \\t   B", cx);
    cx.simulate_keystrokes(desk.window, "ctrl-d");
    desk.wait("the end", cx, |view| matches!(view.state, State::Ended));
    let events = std::iter::from_fn(|| desk.events.try_recv().ok());
    assert_eq!(events.last(), Some(TerminalEvent::Left));
}

#[gpui_kit::test]
async fn text_is_chosen_copied_and_pasted(cx: &mut TestAppContext) {
    let desk = Desk::new(&["-c", "echo 'one two'; exec cat"], cx).await;
    desk.wait_for_line(0, "one two", cx);
    let cell = |column: f32, cx: &mut TestAppContext| {
        cx.update(|cx| {
            let grid = desk.view.read(cx).grid.clone().unwrap();
            grid.corner(0, 0) + point(grid.cell.width * column, px(4.0))
        })
    };
    let (from, to) = (cell(4.1, cx), cell(6.9, cx));
    let mut mouse = VisualTestContext::from_window(desk.window, cx);
    mouse.simulate_mouse_down(from, gpui_kit::MouseButton::Left, Modifiers::default());
    mouse.simulate_mouse_move(to, gpui_kit::MouseButton::Left, Modifiers::default());
    mouse.simulate_mouse_up(to, gpui_kit::MouseButton::Left, Modifiers::default());
    let keys = if cfg!(target_os = "macos") {
        "cmd-c cmd-v"
    } else {
        "ctrl-shift-c ctrl-shift-v"
    };
    cx.simulate_keystrokes(desk.window, keys);
    desk.wait_for_line(1, "two", cx);
}

#[gpui_kit::test]
async fn a_shell_that_nobody_left_can_start_again(cx: &mut TestAppContext) {
    let desk = Desk::new(&["-c", "echo oops; exit 1"], cx).await;
    desk.wait("the end", cx, |view| matches!(view.state, State::Ended));
    cx.update(|cx| assert_eq!(desk.view.read(cx).screen.line(0), "oops"));
    let mut events = std::iter::from_fn(|| desk.events.try_recv().ok());
    assert!(!events.any(|event| event == TerminalEvent::Left));
    cx.update_window(desk.window, |_, window, cx| {
        desk.view.update(cx, |view, cx| {
            view.program = Program::Other("/bin/cat".into(), Vec::new());
            view.restart(window, cx);
        });
    })
    .unwrap();
    desk.wait("a new shell", cx, |view| view.terminal().is_some());
}

/// Only Linux tells the folder.
#[cfg(target_os = "linux")]
#[gpui_kit::test]
async fn what_the_shell_does_is_known(cx: &mut TestAppContext) {
    let desk = Desk::new(&["-i"], cx).await;
    desk.wait("the shell", cx, |view| view.terminal().is_some());
    let inside = AbsPath::parse(desk.tree.at("inside")).unwrap();
    let paths = std::slice::from_ref(&inside);
    cx.simulate_input(desk.window, "cd ");
    cx.update(|cx| desk.view.update(cx, |view, _| view.type_paths(paths)));
    cx.simulate_input(desk.window, "; sleep 30");
    cx.simulate_keystrokes(desk.window, "enter");
    desk.wait("sleep", cx, |view| view.running() == Some("sleep"));
    cx.update(|cx| assert_eq!(desk.view.read(cx).folder().name(), inside.name()));
    cx.simulate_keystrokes(desk.window, "ctrl-c");
    desk.wait("the prompt", cx, |view| view.running().is_none());
}

/// A busy computer or a slow shell starts it after the look at the last sign of life.
#[cfg(target_os = "linux")]
#[gpui_kit::test]
async fn a_command_that_begins_late_and_says_nothing_is_noticed(cx: &mut TestAppContext) {
    // The monitor mode gives each command a group, as in a shell for people. Nothing that
    // is typed is shown, so there is no sign that the command begins.
    let script = "set -m; stty -echo; echo ready; read a; sleep 30; exit";
    let desk = Desk::new(&["-c", script], cx).await;
    desk.wait_for_line(0, "ready", cx);
    for _ in 0..5 {
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
    }
    cx.update(|cx| assert_eq!(desk.view.read(cx).running(), None));
    cx.simulate_keystrokes(desk.window, "enter");
    desk.wait("sleep", cx, |view| view.running() == Some("sleep"));
}
