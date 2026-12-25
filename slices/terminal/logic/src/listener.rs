//! [`Listener`]: hears what the screen has to say while it reads.
//!
//! Many programs ask the terminal something and wait for the answer. Those are
//! given here, at once. The rest are a [`Note`] for the interface.

use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoopSender, Msg};
use alacritty_terminal::term::ClipboardType;

use crate::Colors;
use crate::colors::to_rgb;

/// Something for the interface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Note {
    /// The screen is another one. Comes often.
    Changed,
    /// The program puts a text on the clipboard.
    Copied(String),
    /// The shell has ended.
    Ended,
}

/// What an answer may need. Has a lock of its own, since the one of the screen
/// is taken while a program asks.
#[derive(Debug)]
pub(crate) struct Known {
    pub(crate) colors: Colors,
    pub(crate) size: WindowSize,
}

#[derive(Clone)]
pub(crate) struct Listener {
    pub(crate) tell: Arc<dyn Fn(Note) + Send + Sync>,
    pub(crate) known: Arc<Mutex<Known>>,
    /// Exists only after the screen, which needs this listener.
    pub(crate) shell: Arc<OnceLock<EventLoopSender>>,
}

impl Listener {
    fn answer(&self, text: String) {
        if let Some(shell) = self.shell.get() {
            // Fails when the shell has ended, and then nobody waits.
            let _ = shell.send(Msg::Input(text.into_bytes().into()));
        }
    }
}

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        let known = || self.known.lock().unwrap_or_else(PoisonError::into_inner);
        let note = match event {
            Event::PtyWrite(text) => return self.answer(text),
            Event::ColorRequest(index, format) => {
                let color = known().colors.of_index(index);
                return self.answer(format(to_rgb(color)));
            }
            Event::TextAreaSizeRequest(format) => {
                let size = known().size;
                return self.answer(format(size));
            }
            Event::Wakeup => Note::Changed,
            Event::ClipboardStore(ClipboardType::Clipboard, text) => Note::Copied(text),
            Event::Exit => Note::Ended,
            // A program must not read the clipboard, which may hold a password.
            // It comes before the last words were read, and `Exit` after them.
            Event::ChildExit(_)
            | Event::ClipboardLoad(..)
            | Event::ClipboardStore(ClipboardType::Selection, _)
            // Tabs are named after the folder, and nothing here blinks or rings.
            | Event::Title(_)
            | Event::ResetTitle
            | Event::Bell
            | Event::MouseCursorDirty
            | Event::CursorBlinkingChange => return,
        };
        (self.tell)(note);
    }
}
