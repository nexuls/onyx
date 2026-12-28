//! A terminal without its looks: a shell, and the screen it writes to.
//!
//! [`Terminal`] starts the shell and lets a thread of its own read what comes
//! from it. The interface asks for a [`Screen`] whenever it draws, and is told
//! by a [`Note`] when there is a new one. What the escape codes mean is the
//! business of `alacritty_terminal`, and nothing of that crate shows outside of
//! this one.

mod colors;
mod keys;
mod listener;
mod mouse;
mod quoting;
mod screen;
mod settings;
mod shell;
mod terminal;

pub use colors::Colors;
pub use keys::{Held, Press};
pub use listener::Note;
pub use mouse::{MouseAct, MouseKey};
pub use screen::{Cursor, CursorShape, Row, Run, Screen, Style};
pub use settings::{OpenHere, Settings};
pub use shell::{Activity, Program};
pub use terminal::{Place, ScreenSize, SelectBy, StartError, Terminal};
