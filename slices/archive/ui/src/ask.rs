//! Carries questions from the thread of a job to the window, and answers back.

use std::ops::ControlFlow;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use onyx_archive::Password;
use onyx_core::{AbsPath, ByteSize};

/// How often a waiting job looks whether it was stopped.
const GLANCE: Duration = Duration::from_millis(50);

/// What a job wants to know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum About {
    /// The password.
    Password {
        /// The last one was wrong.
        again: bool,
    },
    /// Whether to go on, although it has become this large.
    Size(ByteSize),
}

/// An answer. There is none if the user leaves.
pub(crate) enum Answer {
    Password(Password),
    GoOn,
}

/// A question of a job that waits. Dropping it means no.
pub struct Ask {
    pub(crate) archive: AbsPath,
    pub(crate) about: About,
    answer: mpsc::Sender<Answer>,
}

impl Ask {
    pub(crate) fn answer(self, answer: Answer) {
        // Fails when the job was stopped in the meantime.
        let _ = self.answer.send(answer);
    }
}

/// Where questions arrive.
pub type Asks = async_channel::Receiver<Ask>;

/// Goes along with a job.
#[derive(Clone, Debug)]
pub struct Asker(async_channel::Sender<Ask>);

/// A way for questions. Any number of jobs can use it.
#[must_use]
pub fn asker() -> (Asker, Asks) {
    let (sender, asks) = async_channel::unbounded();
    (Asker(sender), asks)
}

impl Asker {
    /// Asks for a password, and waits. `go_on` says whether the job shall go on.
    pub fn password(
        &self,
        archive: &AbsPath,
        again: bool,
        go_on: &dyn Fn() -> ControlFlow<()>,
    ) -> Option<Password> {
        match self.ask(archive, About::Password { again }, go_on)? {
            Answer::Password(password) => Some(password),
            Answer::GoOn => None,
        }
    }

    /// Asks whether an archive may become so large, and waits.
    pub fn accepts(
        &self,
        archive: &AbsPath,
        size: ByteSize,
        go_on: &dyn Fn() -> ControlFlow<()>,
    ) -> bool {
        self.ask(archive, About::Size(size), go_on).is_some()
    }

    fn ask(
        &self,
        archive: &AbsPath,
        about: About,
        go_on: &dyn Fn() -> ControlFlow<()>,
    ) -> Option<Answer> {
        let (answer, answered) = mpsc::channel();
        let archive = archive.clone();
        let ask = Ask {
            archive,
            about,
            answer,
        };
        self.0.send_blocking(ask).ok()?;
        loop {
            match answered.recv_timeout(GLANCE) {
                Ok(answer) => return Some(answer),
                Err(RecvTimeoutError::Timeout) if go_on().is_continue() => {}
                Err(_) => return None,
            }
        }
    }
}
