//! [`Make`]: things that somebody else makes, such as what comes out of an archive.
//!
//! This slice does not know what is made. It gives the maker a [`Site`], which is a hidden
//! folder beside the target, and only afterwards gives everything there its name. So
//! nothing half finished is ever seen, and taken names lead to the usual questions.

use std::fmt;
use std::ops::ControlFlow;

use onyx_core::AbsPath;

use crate::engine::Engine;
use crate::{Amount, Reason};

type Maker = dyn FnOnce(&mut Site<'_, '_>) -> Result<(), String> + Send;

/// How the work is called.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verb {
    /// While it goes on, such as "extracting".
    pub doing: &'static str,
    /// When it is over, such as "Extracted".
    pub done: &'static str,
}

/// Something to be made in a folder.
pub struct Make {
    pub(crate) subject: AbsPath,
    pub(crate) into: AbsPath,
    pub(crate) by_size: bool,
    pub(crate) maker: Box<Maker>,
}

impl Make {
    /// `subject` is what the user knows the work by, and problems are told about it.
    /// Everything at the top of the site will be put into the folder `into`.
    ///
    /// `maker` runs on the thread of the job, and may block. It writes only below
    /// [`Site::folder`]. If it fails, or is stopped, nothing of it is kept, and it says why.
    /// What is wrong with a part only is a [`Site::problem`]. Folders that it makes must
    /// let their owner write, or the system refuses to move them.
    pub fn new(
        subject: AbsPath,
        into: AbsPath,
        maker: impl FnOnce(&mut Site<'_, '_>) -> Result<(), String> + Send + 'static,
    ) -> Self {
        Self {
            subject,
            into,
            by_size: false,
            maker: Box::new(maker),
        }
    }

    /// The work is to read all of the subject, so its size says how much there is to do.
    #[must_use]
    pub fn by_size(self) -> Self {
        let by_size = true;
        Self { by_size, ..self }
    }

    /// What the user knows the work by.
    #[must_use]
    pub const fn subject(&self) -> &AbsPath {
        &self.subject
    }
}

impl fmt::Debug for Make {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Make")
            .field("subject", &self.subject)
            .field("into", &self.into)
            .finish_non_exhaustive()
    }
}

/// Where something is made, and the way of its maker to the job.
pub struct Site<'s, 'w> {
    pub(crate) engine: &'s mut Engine<'w>,
    pub(crate) folder: &'s AbsPath,
    pub(crate) workshop: &'s AbsPath,
    pub(crate) subject: &'s AbsPath,
    /// Whether nothing more will be expected after this.
    pub(crate) last: bool,
}

impl Site<'_, '_> {
    /// Where the finished things go. It is empty at first, nobody else can look into it,
    /// and it is on the volume where the things will be.
    #[must_use]
    pub const fn folder(&self) -> &AbsPath {
        self.folder
    }

    /// Another one like it, for what is not finished or not wanted. It goes away.
    #[must_use]
    pub const fn workshop(&self) -> &AbsPath {
        self.workshop
    }

    /// To be called before each step: waits while the job is paused. After a `Break`, the
    /// maker returns as soon as it can, and it does not matter what.
    pub fn go_on(&self) -> ControlFlow<()> {
        self.engine.worker.go_on()
    }

    /// There is so much to do for this maker. To be said once, before any of it is done.
    pub fn expect(&mut self, more: Amount) {
        let (first, last) = (self.subject.clone(), self.last);
        self.engine.progress(&first, |progress| {
            progress.total.items += more.items;
            progress.total.bytes += more.bytes;
            progress.counted |= last;
        });
    }

    /// So much more is done. `at` is what it works on.
    pub fn done(&mut self, at: &AbsPath, more: Amount) {
        self.engine.progress(at, |progress| {
            progress.done.items += more.items;
            progress.done.bytes += more.bytes;
        });
    }

    /// Something was left out or is not whole. The words name it.
    pub fn problem(&mut self, words: String) {
        let reason = Reason::NotMade(words);
        self.engine.report.problem(self.subject, reason);
    }
}

impl fmt::Debug for Site<'_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Site")
            .field("folder", &self.folder)
            .finish_non_exhaustive()
    }
}
