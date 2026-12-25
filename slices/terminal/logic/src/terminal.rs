//! [`Terminal`]: a running shell and its screen.

use std::collections::HashMap;
use std::fs::File;
use std::io;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use alacritty_terminal::Term;
use alacritty_terminal::event::WindowSize;
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{Config, TermMode};
use alacritty_terminal::tty;
use onyx_core::AbsPath;

use crate::keys::pasted;
use crate::listener::{Known, Listener};
use crate::mouse::report;
use crate::quoting::quoted;
use crate::shell::{Watched, hold_open};
use crate::{Activity, Colors, Held, MouseAct, MouseKey, Note, Press, Program, Screen};

mod selecting;
#[cfg(test)]
#[cfg(unix)]
mod tests;

pub use selecting::{Place, SelectBy};

/// How many lines can be looked back at.
const HISTORY: usize = 10_000;

/// How much fits on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenSize {
    columns: u16,
    rows: u16,
    /// The size of a cell in pixels, for programs that show pictures.
    cell: (u16, u16),
}

impl ScreenSize {
    /// As many as fit, but never less than a program can bear.
    #[must_use]
    pub fn new(columns: usize, rows: usize, cell: (u16, u16)) -> Self {
        // A screen of thousands would only be a mistake, and takes much memory.
        let fit =
            |count: usize, least: u16| u16::try_from(count).unwrap_or(1000).clamp(least, 1000);
        Self {
            columns: fit(columns, 2),
            rows: fit(rows, 1),
            cell,
        }
    }

    const fn window(self) -> WindowSize {
        WindowSize {
            num_lines: self.rows,
            num_cols: self.columns,
            cell_width: self.cell.0,
            cell_height: self.cell.1,
        }
    }
}

impl Dimensions for ScreenSize {
    fn total_lines(&self) -> usize {
        self.screen_lines()
    }

    fn screen_lines(&self) -> usize {
        self.rows.into()
    }

    fn columns(&self) -> usize {
        self.columns.into()
    }
}

/// The shell could not be started.
#[derive(Debug, thiserror::Error)]
#[error("the shell could not be started: {0}")]
pub struct StartError(#[from] io::Error);

/// A shell that runs until this is dropped, or until it ends on its own.
pub struct Terminal {
    screen: Arc<FairMutex<Term<Listener>>>,
    shell: EventLoopSender,
    known: Arc<Mutex<Known>>,
    watched: Arc<Watched>,
    _held_open: Option<File>,
}

impl Terminal {
    /// Starts a program in a folder. Takes a moment, so not for the thread of the
    /// interface. `tell` is called by another thread, and must not wait for
    /// anything.
    ///
    /// # Errors
    ///
    /// Fails when the program cannot be started.
    pub fn start(
        program: &Program,
        folder: &AbsPath,
        size: ScreenSize,
        colors: Colors,
        tell: impl Fn(Note) + Send + Sync + 'static,
    ) -> Result<Self, StartError> {
        let window = size.window();
        let known = Arc::new(Mutex::new(Known {
            colors,
            size: window,
        }));
        let listener = Listener {
            tell: Arc::new(tell),
            known: Arc::clone(&known),
            shell: Arc::new(OnceLock::new()),
        };
        let options = tty::Options {
            shell: program.shell(),
            working_directory: Some(folder.as_path().to_path_buf()),
            // Otherwise the last words of a program may be missing.
            drain_on_exit: true,
            env: HashMap::from(
                [
                    ("TERM", "xterm-256color"),
                    ("COLORTERM", "truecolor"),
                    ("TERM_PROGRAM", "onyx"),
                ]
                .map(|(name, value)| (name.to_owned(), value.to_owned())),
            ),
            #[cfg(windows)]
            escape_args: true,
        };
        let config = Config {
            scrolling_history: HISTORY,
            ..Config::default()
        };
        let pty = tty::new(&options, window, 0)?;
        let watched = Arc::new(Watched::new(&pty));
        let held_open = hold_open(&pty);
        let screen = Arc::new(FairMutex::new(Term::new(config, &size, listener.clone())));
        let events = EventLoop::new(Arc::clone(&screen), listener.clone(), pty, true, false)?;
        let shell = events.channel();
        // Nobody else has it, so this cannot fail.
        let _ = listener.shell.set(shell.clone());
        // Ends with the shell, or when this is dropped. Nobody waits for it.
        drop(events.spawn());
        Ok(Self {
            screen,
            shell,
            known,
            watched,
            _held_open: held_open,
        })
    }

    fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn mode(&self) -> TermMode {
        *self.screen.lock().mode()
    }

    /// What there is to draw now.
    #[must_use]
    pub fn screen(&self) -> Screen {
        let colors = self.known().colors;
        Screen::of(&self.screen.lock(), &colors)
    }

    /// Uses other colours from now on, also for what is there already. Tells
    /// whether they are others at all.
    #[must_use]
    pub fn set_colors(&self, colors: Colors) -> bool {
        std::mem::replace(&mut self.known().colors, colors) != colors
    }

    /// Fits the screen into another space. Long lines are broken anew.
    pub fn resize(&self, size: ScreenSize) {
        self.known().size = size.window();
        self.screen.lock().resize(size);
        self.send(Msg::Resize(size.window()));
    }

    /// Gives a key to the program. Tells whether it is one: the others type a
    /// character, which comes through [`Terminal::type_text`].
    #[must_use]
    pub fn press(&self, press: Press<'_>) -> bool {
        let application = self.mode().contains(TermMode::APP_CURSOR);
        let bytes = press.bytes(application);
        let known = bytes.is_some();
        if let Some(bytes) = bytes {
            self.type_bytes(bytes);
        }
        known
    }

    /// Gives typed characters to the program.
    pub fn type_text(&self, text: &str) {
        self.type_bytes(text.as_bytes().to_vec());
    }

    /// Gives a longer text to the program, which may come from anywhere.
    pub fn paste(&self, text: &str) {
        let marked = self.mode().contains(TermMode::BRACKETED_PASTE);
        self.type_bytes(pasted(text, marked));
    }

    /// Types the paths of files, for the user to do something with.
    pub fn type_paths<'a>(&self, paths: impl IntoIterator<Item = &'a AbsPath>) {
        self.type_bytes(paths.into_iter().flat_map(quoted).collect());
    }

    /// Whoever types wants to see it, so this also ends looking back.
    fn type_bytes(&self, bytes: Vec<u8>) {
        {
            let mut screen = self.screen.lock();
            screen.selection = None;
            screen.scroll_display(Scroll::Bottom);
        }
        self.send(Msg::Input(bytes.into()));
    }

    /// Tells the program about the mouse. Returns whether it wants to know.
    #[must_use]
    pub fn mouse(&self, key: MouseKey, act: MouseAct, place: Place, held: Held) -> bool {
        let code = report(key, act, place, held, self.mode());
        let wanted = code.is_some();
        if let Some(code) = code {
            self.send(Msg::Input(code.into()));
        }
        wanted
    }

    /// Looks back by some lines, or forward if there are less than none.
    pub fn scroll(&self, lines: i32) {
        let mode = self.mode();
        if !mode.contains(TermMode::ALT_SCREEN) {
            self.screen.lock().scroll_display(Scroll::Delta(lines));
            return;
        }
        // Programs like `less` fill the screen, and there is nothing to look back
        // at. They understand arrows.
        if mode.contains(TermMode::ALTERNATE_SCROLL) {
            let key = if lines > 0 { "up" } else { "down" };
            let held = Held::default();
            let press = Press { key, held }.bytes(mode.contains(TermMode::APP_CURSOR));
            let times = usize::try_from(lines.unsigned_abs()).unwrap_or(1);
            self.send(Msg::Input(press.unwrap_or_default().repeat(times).into()));
        }
    }

    /// Looks back by a whole screen, or forward.
    pub fn scroll_page(&self, back: bool) {
        let scroll = if back {
            Scroll::PageUp
        } else {
            Scroll::PageDown
        };
        self.screen.lock().scroll_display(scroll);
    }

    /// Looks at what is written now.
    pub fn scroll_to_end(&self) {
        self.screen.lock().scroll_display(Scroll::Bottom);
    }

    /// Asks what the shell is doing. The question itself blocks for a moment, so
    /// it can be put to any thread.
    pub fn activity(&self) -> impl FnOnce() -> Activity + Send + use<> {
        let watched = Arc::clone(&self.watched);
        move || watched.activity()
    }

    fn send(&self, message: Msg) {
        // Fails when the shell has ended, which `Note::Ended` tells.
        let _ = self.shell.send(message);
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        // The thread ends the shell, and waits for it.
        self.send(Msg::Shutdown);
    }
}
