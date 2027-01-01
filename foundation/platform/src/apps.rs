//! Finds the apps that can open a file, and opens it with one of them.
//!
//! Opening a file with the usual app needs none of this, the system does that by
//! itself. This is for choosing another one. Only the desktops of Linux are
//! asked so far.

use std::path::Path;
use std::sync::Arc;

use onyx_core::{AbsPath, NonEmpty};

use crate::TerminalError;
use crate::default_app::Desktop;

mod choices;
#[cfg(all(unix, not(target_os = "macos")))]
mod freedesktop;

pub use choices::{is_usual, with_usual, without_usual};

/// An installed app that opens files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    /// What the system calls it. Two apps never share it.
    pub id: String,
    /// The name shown to people.
    pub title: String,
    /// Its icon, if there is a file for it.
    pub icon: Option<Arc<Path>>,
}

/// What sort of file something is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileKind {
    /// Its name for programs, such as `text/markdown`.
    pub name: String,
    /// What people call it, if the system knows, such as "Markdown document".
    pub title: Option<String>,
}

/// The apps to choose from. Each is in one place only.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Offer {
    /// What sort the files are, if they are all of one.
    pub kind: Option<FileKind>,
    /// What opens the files if nobody chooses.
    pub usual: Option<App>,
    /// Others that say they can open them, the most fitting first.
    pub fitting: Vec<App>,
    /// All others that open files, sorted by title.
    pub others: Vec<App>,
}

/// Why no app could be listed or started.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// Onyx cannot ask this system.
    #[error("Onyx cannot list the apps of this system yet")]
    NotOffered,
    /// It is not installed, or no longer.
    #[error("The app is no longer installed")]
    Gone,
    /// It runs in a terminal, and there is none.
    #[error(transparent)]
    Terminal(#[from] TerminalError),
    /// The system could not start it.
    #[error(transparent)]
    Refused(#[from] std::io::Error),
}

/// Access to the installed apps. All methods may block.
pub trait AppService: Send + Sync {
    /// The apps that can open all of these files.
    ///
    /// # Errors
    ///
    /// Fails when the system cannot be asked.
    fn offer(&self, files: &NonEmpty<AbsPath>) -> Result<Offer, AppError>;

    /// Opens the files with an app. What happens to it later is not noticed.
    ///
    /// # Errors
    ///
    /// Fails when the app is gone or does not start.
    fn open(&self, app: &App, files: &NonEmpty<AbsPath>) -> Result<(), AppError>;

    /// The file with the choices of this user, for [`with_usual`]. It may not exist yet.
    ///
    /// # Errors
    ///
    /// Fails when the system keeps such choices in another way.
    fn choices(&self) -> Result<AbsPath, AppError>;

    /// The desktop of this user, if it can make Onyx its file manager.
    fn desktop(&self) -> Option<Desktop> {
        None
    }
}

/// The apps of the system Onyx runs on.
#[must_use]
pub fn service() -> Arc<dyn AppService> {
    #[cfg(all(unix, not(target_os = "macos")))]
    return Arc::new(freedesktop::Apps);
    #[cfg(not(all(unix, not(target_os = "macos"))))]
    return Arc::new(NoApps);
}

/// Whether [`service`] can list apps on this system.
pub const CAN_BE_LISTED: bool = cfg!(all(unix, not(target_os = "macos")));

/// The answer on systems that Onyx cannot ask.
#[derive(Clone, Copy, Debug)]
pub struct NoApps;

impl AppService for NoApps {
    fn offer(&self, _: &NonEmpty<AbsPath>) -> Result<Offer, AppError> {
        Err(AppError::NotOffered)
    }

    fn open(&self, _: &App, _: &NonEmpty<AbsPath>) -> Result<(), AppError> {
        Err(AppError::NotOffered)
    }

    fn choices(&self) -> Result<AbsPath, AppError> {
        Err(AppError::NotOffered)
    }
}
