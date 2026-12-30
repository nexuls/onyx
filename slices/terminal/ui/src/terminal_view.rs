//! [`TerminalView`]: the state of a terminal on screen.

use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use gpui_kit::prelude::*;
use gpui_kit::{App, ClipboardItem, Context, EventEmitter, FocusHandle, Focusable, Pixels};
use gpui_kit::{SharedString, Subscription, Task, Window};
use onyx_core::AbsPath;
use onyx_terminal::{Activity, Note, Program, Screen, ScreenSize, Settings, Terminal};
use onyx_ui::{ActiveSettings as _, ActiveStrata as _, follow_settings};

use self::grid::Grid;
use crate::looks;

mod activity;
mod blinking;
mod grid;
mod mouse;
mod paint;
mod render;
#[cfg(test)]
#[cfg(unix)]
mod tests;
mod typing;

/// What the app has to know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalEvent {
    /// The folder is another one, or a program began or ended.
    ActivityChanged,
    /// The user has left the shell, so its tab can go.
    Left,
}

/// A shell and its screen.
pub struct TerminalView {
    program: Program,
    /// Where the shell starts.
    start: AbsPath,
    state: State,
    /// Drawn until there is a newer one.
    screen: Rc<Screen>,
    stale: bool,
    /// Where the cells are. `None` before the first frame.
    grid: Option<Grid>,
    /// Ends a time in which the size changes all the time.
    fitting: Option<Task<()>>,
    activity: Activity,
    looking: Looking,
    /// What a method of input has not settled yet, such as an accent.
    composed: Option<SharedString>,
    /// Whether the mouse chooses text at the moment.
    selecting: bool,
    /// What is left of a turn of the wheel after whole lines.
    scrolled: Pixels,
    /// Lets the cursor blink while somebody types here.
    blinking: Option<Task<()>>,
    /// Whether it is out of sight at the moment.
    cursor_is_off: bool,
    focus: FocusHandle,
    _settings: Subscription,
}

enum State {
    /// Waits for the size of the first frame, or for the system.
    Starting(Option<Task<()>>),
    Failed(SharedString),
    Running {
        terminal: Terminal,
        /// A shell that ends without this was not left by the user.
        typed: bool,
        _notes: Task<()>,
    },
    /// Its last words stay on screen.
    Ended,
}

/// What has happened since the shell was looked at last.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Since {
    Nothing,
    Something,
    /// Nothing, and the next look is only to be sure. It gives way to a sooner one.
    ToBeSure,
}

/// Whether the system is being asked what the shell does.
enum Looking {
    No,
    Yes { since: Since, _task: Task<()> },
}

impl EventEmitter<TerminalEvent> for TerminalView {}

impl Focusable for TerminalView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TerminalView {
    /// A terminal in a folder. The shell starts with the first frame, when the
    /// size is known.
    #[must_use]
    pub fn new(program: Program, folder: AbsPath, cx: &mut Context<Self>) -> Self {
        Self {
            program,
            start: folder,
            state: State::Starting(None),
            screen: Rc::default(),
            stale: false,
            grid: None,
            fitting: None,
            activity: Activity::default(),
            looking: Looking::No,
            composed: None,
            selecting: false,
            scrolled: Pixels::ZERO,
            blinking: None,
            cursor_is_off: false,
            focus: cx.focus_handle(),
            _settings: follow_settings::<Settings, _>(cx, |view, cx| {
                if let Some(terminal) = view.terminal() {
                    terminal.follow(&cx.settings());
                    view.stale = true;
                    cx.notify();
                }
            }),
        }
    }

    /// The folder the shell is in, as far as the system tells.
    #[must_use]
    pub fn folder(&self) -> &AbsPath {
        self.activity.folder.as_ref().unwrap_or(&self.start)
    }

    /// The program that runs in the shell, unless it waits for a command.
    #[must_use]
    pub fn running(&self) -> Option<&str> {
        self.activity.running.as_deref()
    }

    /// The text of a line on screen.
    #[must_use]
    pub fn line(&self, row: usize) -> String {
        self.screen.line(row)
    }

    /// Types the paths of files.
    pub fn type_paths<'a>(&mut self, paths: impl IntoIterator<Item = &'a AbsPath>) {
        if let Some(terminal) = self.typing() {
            terminal.type_paths(paths);
        }
    }

    const fn terminal(&self) -> Option<&Terminal> {
        match &self.state {
            State::Running { terminal, .. } => Some(terminal),
            State::Starting(_) | State::Failed(_) | State::Ended => None,
        }
    }

    /// The terminal, for something that the user types.
    const fn typing(&mut self) -> Option<&Terminal> {
        match &mut self.state {
            State::Running {
                terminal, typed, ..
            } => {
                *typed = true;
                Some(terminal)
            }
            State::Starting(_) | State::Failed(_) | State::Ended => None,
        }
    }

    fn begin(&mut self, size: ScreenSize, window: &Window, cx: &mut Context<Self>) {
        let colors = looks::colors(&cx.strata().palette());
        let (program, folder) = (self.program.clone(), self.folder().clone());
        let (sender, notes) = async_channel::unbounded();
        // A program can write much faster than anyone can look. One note is
        // enough until it was heard.
        let told = Arc::new(AtomicBool::new(false));
        let heard = Arc::clone(&told);
        let tell = move |note| {
            if note != Note::Changed || !told.swap(true, Ordering::AcqRel) {
                let _ = sender.try_send(note);
            }
        };
        let settings: Settings = cx.settings();
        let start = cx.background_spawn(async move {
            Terminal::start(&program, &folder, size, colors, &settings, tell)
        });
        let starting = cx.spawn_in(window, async move |view, cx| {
            let started = start.await;
            // Fails when the tab has been closed, and that ends the shell.
            let _ = view.update_in(cx, |view, window, cx| {
                view.state = match started {
                    Ok(terminal) => State::Running {
                        terminal,
                        typed: false,
                        _notes: cx.spawn_in(window, async move |view, cx| {
                            while let Ok(note) = notes.recv().await {
                                heard.store(false, Ordering::Release);
                                let listens = view.update_in(cx, |view, _, cx| view.hear(note, cx));
                                if listens.is_err() {
                                    return;
                                }
                            }
                        }),
                    },
                    Err(error) => State::Failed(error.to_string().into()),
                };
                view.fit(cx);
                view.look(cx);
                cx.notify();
            });
        });
        self.state = State::Starting(Some(starting));
    }

    fn hear(&mut self, note: Note, cx: &mut Context<Self>) {
        match note {
            Note::Changed => {
                self.stale = true;
                self.look(cx);
            }
            Note::Copied(text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
            Note::Ended => self.end(cx),
        }
        cx.notify();
    }

    fn end(&mut self, cx: &mut Context<Self>) {
        let State::Running {
            terminal, typed, ..
        } = &self.state
        else {
            return;
        };
        self.screen = Rc::new(terminal.screen());
        self.stale = false;
        let left = *typed;
        self.state = State::Ended;
        self.activity.running = None;
        cx.emit(TerminalEvent::ActivityChanged);
        // What went wrong in a shell that never worked has to be readable.
        if left {
            cx.emit(TerminalEvent::Left);
        }
    }

    /// Starts a shell once more, after the last one ended.
    fn restart(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(grid) = &self.grid {
            let size = grid.size();
            self.begin(size, window, cx);
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }

    /// Takes another area. Only the first change and the last count while it
    /// slides, since each makes programs draw everything anew.
    fn place(&mut self, grid: Grid, window: &Window, cx: &mut Context<Self>) {
        let size = grid.size();
        let before = self.grid.replace(grid).map(|grid| grid.size());
        if before == Some(size) {
            return;
        }
        match (&self.state, before) {
            (State::Starting(None), _) => self.begin(size, window, cx),
            (State::Running { .. }, Some(_)) if self.fitting.is_none() => {
                self.fit(cx);
                self.fitting = Some(cx.spawn(async move |view, cx| {
                    cx.background_executor().timer(grid::REST).await;
                    let _ = view.update(cx, |view, cx| {
                        view.fitting = None;
                        view.fit(cx);
                    });
                }));
            }
            _ => {}
        }
    }

    fn fit(&mut self, cx: &mut Context<Self>) {
        if let (Some(terminal), Some(grid)) = (self.terminal(), &self.grid) {
            terminal.resize(grid.size());
            self.stale = true;
            cx.notify();
        }
    }
}
