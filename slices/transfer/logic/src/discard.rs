//! [`Discard`]: throws the changes of files away, and puts their originals back.
//!
//! This slice does not know where originals come from, such as from git. It gets a
//! function that writes them, and only takes care that nothing is lost: what goes is in the
//! trash first, and comes back if there turns out to be no original.

use std::fmt;
use std::sync::Arc;

use onyx_core::{AbsPath, NonEmpty};

/// A file with a change that nobody wants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unwanted {
    /// The file itself is the change, so it has no original.
    New(AbsPath),
    /// It is there, but its original was another one.
    Changed(AbsPath),
    /// It is gone, and its original should be there.
    Missing(AbsPath),
}

impl Unwanted {
    /// Where the file is, or was.
    #[must_use]
    pub const fn path(&self) -> &AbsPath {
        match self {
            Self::New(path) | Self::Changed(path) | Self::Missing(path) => path,
        }
    }
}

type PutBack = dyn Fn(&[AbsPath]) -> Result<(), String> + Send + Sync;

/// Writes the originals of files.
#[derive(Clone)]
pub struct Originals(Arc<PutBack>);

impl Originals {
    /// `put_back` writes the originals of files that are not there, and must never write
    /// over one that is. It may block. If some could not be written, it says why, and
    /// leaves the others in place.
    pub fn new(
        put_back: impl Fn(&[AbsPath]) -> Result<(), String> + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(put_back))
    }

    pub(crate) fn put_back(&self, paths: &[AbsPath]) -> Result<(), String> {
        (self.0)(paths)
    }
}

impl fmt::Debug for Originals {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Originals").finish_non_exhaustive()
    }
}

/// They are equal if they are the same function.
impl PartialEq for Originals {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Originals {}

/// Files whose changes are thrown away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Discard {
    pub(crate) files: NonEmpty<Unwanted>,
    pub(crate) originals: Originals,
    pub(crate) fate: Fate,
}

/// What becomes of the changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fate {
    /// They go to the trash.
    Trash,
    /// They are gone for good, and the user knows.
    Lost,
}

impl Discard {
    /// The changes go to the trash.
    #[must_use]
    pub const fn new(files: NonEmpty<Unwanted>, originals: Originals) -> Self {
        Self {
            files,
            originals,
            fate: Fate::Trash,
        }
    }

    /// The files it is about.
    pub fn paths(&self) -> impl Iterator<Item = &AbsPath> {
        self.files.iter().map(Unwanted::path)
    }

    /// The same, but only for these files. `None` if it is about none of them.
    #[must_use]
    pub fn only(&self, paths: &NonEmpty<AbsPath>) -> Option<Self> {
        let files = self.files.iter();
        let files = files.filter(|file| paths.iter().any(|path| path == file.path()));
        Some(Self {
            files: NonEmpty::from_items(files.cloned())?,
            originals: self.originals.clone(),
            fate: self.fate,
        })
    }

    /// Loses the changes instead, where there is no trash. Call this only where the user has
    /// just said yes to a question that names or counts these files.
    #[must_use]
    pub fn for_good(self) -> Self {
        Self {
            fate: Fate::Lost,
            ..self
        }
    }
}
