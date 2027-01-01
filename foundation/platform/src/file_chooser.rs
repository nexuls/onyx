//! The dialogs of other programs that open and save files, on Linux.
//!
//! Programs ask the portal of the desktop, `xdg-desktop-portal`, and that asks a backend.
//! Onyx is one: the bus starts it with [`ARGUMENT`], and it is told about each dialog as an
//! [`Asked`]. What was chosen goes back with [`Asked::answer`].
//!
//! Onyx never touches the files here. It only says which ones were chosen.

use async_channel::{Receiver, Sender};
use onyx_core::{AbsPath, EntryName, NonEmpty};

mod known_types;
#[cfg(target_os = "linux")]
mod linux;

pub use known_types::KnownTypes;

/// The argument with which the bus starts Onyx for this.
pub const ARGUMENT: &str = "--file-chooser";

/// The name of the backend. The portal wants this beginning.
#[cfg_attr(
    not(target_os = "linux"),
    allow(dead_code, reason = "there is no portal")
)]
pub(crate) const NAME: &str = "org.freedesktop.impl.portal.desktop.onyx";

/// What a program wants to have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wanted {
    /// Files that are there.
    Files(Count),
    /// Folders that are there.
    Folders(Count),
    /// A place and a name for a new file. This one is suggested.
    NewFile(String),
    /// A folder in which the program will make files with these names.
    PlaceFor(NonEmpty<EntryName>),
}

/// How many may be chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Count {
    /// Exactly one.
    One,
    /// One or more.
    Many,
}

/// A kind of files that the program can open, such as "Images".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileFilter {
    /// What people call it.
    pub title: String,
    /// A file fits if one of these does.
    pub rules: Vec<FilterRule>,
}

/// Which files fit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FilterRule {
    /// By a pattern for the name, such as `*.png`.
    Name(String),
    /// By the type, such as `image/png` or `image/*`.
    Type(String),
}

/// Something else that the program wants to know, such as an encoding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    /// What the program calls it.
    pub id: String,
    /// What people call it.
    pub title: String,
    /// What can be chosen: its name for the program and for people. With none it is a
    /// switch, and the answer is `true` or `false`.
    pub options: Vec<(String, String)>,
    /// What is chosen at first.
    pub now: String,
}

/// What a dialog is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    /// What the program wants.
    pub wanted: Wanted,
    /// The title of the dialog, if the program gave one.
    pub title: Option<String>,
    /// What the button says that ends it, if the program cares.
    pub accept: Option<String>,
    /// Where to begin.
    pub folder: Option<AbsPath>,
    /// The kinds to choose from.
    pub filters: Vec<FileFilter>,
    /// Which of them comes first.
    pub filter: usize,
    /// Everything else to ask.
    pub choices: Vec<Choice>,
}

/// What the user has decided.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chosen {
    /// The files or folders. For [`Wanted::PlaceFor`] one for each name, in the same order.
    pub paths: NonEmpty<AbsPath>,
    /// Which filter was in use, if there are any.
    pub filter: Option<usize>,
    /// What was chosen for each of [`Question::choices`], in the same order.
    pub choices: Vec<String>,
}

/// A dialog that a program waits for. Dropping it is the same as cancelling.
#[derive(Debug)]
pub struct Asked {
    /// What it is for.
    pub question: Question,
    answer: Sender<Chosen>,
    closed: Receiver<()>,
}

impl Asked {
    /// A question and the place where its answer arrives. For tests, and for the portal.
    #[must_use]
    pub fn new(question: Question, closed: Receiver<()>) -> (Self, Receiver<Chosen>) {
        let (answer, answered) = async_channel::bounded(1);
        let asked = Self {
            question,
            answer,
            closed,
        };
        (asked, answered)
    }

    /// Ends when the program does not want an answer any more.
    #[must_use]
    pub fn closed(&self) -> Receiver<()> {
        self.closed.clone()
    }

    /// Tells the program what was chosen.
    pub fn answer(self, chosen: Chosen) {
        // The program may have ended.
        let _ = self.answer.try_send(chosen);
    }
}

/// Why there are no dialogs of Onyx.
#[derive(Debug, thiserror::Error)]
pub enum ChooserError {
    /// The bus does not let us be the backend.
    #[cfg(target_os = "linux")]
    #[error(transparent)]
    Bus(#[from] zbus::Error),
    /// The system has no thread for it.
    #[error(transparent)]
    System(#[from] std::io::Error),
    /// Other systems have no such thing.
    #[cfg(not(target_os = "linux"))]
    #[error("this system keeps its own file dialogs")]
    NotOffered,
}

/// Hears about dialogs, until it is dropped.
#[derive(Debug)]
pub struct Chooser {
    questions: Receiver<Asked>,
    #[cfg(target_os = "linux")]
    _served: crate::served::Served,
}

impl Chooser {
    /// Becomes the backend. Blocks until the bus has agreed.
    ///
    /// # Errors
    ///
    /// Fails when there is another one already, or no bus.
    pub fn start() -> Result<Self, ChooserError> {
        #[cfg(target_os = "linux")]
        return linux::start(zbus::connection::Builder::session);
        #[cfg(not(target_os = "linux"))]
        Err(ChooserError::NotOffered)
    }

    /// The dialogs that are asked for, one after the other.
    #[must_use]
    pub fn questions(&self) -> Receiver<Asked> {
        self.questions.clone()
    }
}

impl Drop for Chooser {
    fn drop(&mut self) {
        // Whoever still waits hears that nothing was chosen.
        self.questions.close();
        while self.questions.try_recv().is_ok() {}
    }
}
