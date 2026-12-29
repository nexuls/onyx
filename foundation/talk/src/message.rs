//! [`FromGuest`] and [`FromHost`]: the messages, as JSON, so that a browser reads them as well.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{Change, GuestId, GuestName, Note, Pass, SignalWords, TalkState, Touch};

#[cfg(test)]
mod tests;

/// In bytes. Guests have little to say.
const LONGEST_FROM_GUEST: usize = 4 * 1024;
/// What the meeting point passes on at once.
const LONGEST_FROM_HOST: usize = 64 * 1024;

/// What a guest can say. Everything else is refused, and nothing here names a file or a
/// program.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum FromGuest {
    /// Asks to be let in.
    Join {
        /// Theirs.
        version: u16,
        /// What the host reads.
        name: GuestName,
    },
    /// Was let in before, and has lost the connection.
    Return {
        /// Theirs.
        version: u16,
        /// From [`FromHost::Welcome`].
        pass: Pass,
    },
    /// Would like to have control.
    AskForControl,
    /// Does something, which needs control.
    Act(Act),
    /// Has the hand on the slide, which needs control. Nobody answers: what comes of it is
    /// seen on the slide.
    Touch {
        /// Grows with each one on a connection. One that is not higher comes too late.
        number: u32,
        /// The same as in [`Act::seen`].
        seen: u32,
        /// What the hand does.
        touch: Touch,
    },
    /// Has missed a [`FromHost::Drawn`], and needs everything that is drawn.
    AskForDrawings,
    /// Presses the button that says this, which needs no control. One that the host does not
    /// have, or not any more, does nothing.
    Signal {
        /// From [`TalkState::signals`].
        words: SignalWords,
    },
    /// Goes for good.
    Leave,
}

/// Something that a guest wants to be done once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Act {
    /// Grows with each one of this guest. The same number again is the same act.
    pub number: u32,
    /// The number of what they saw when they pressed the button, from [`crate::Shown`].
    pub seen: u32,
    /// What is wanted.
    pub action: Action,
}

/// What can be done to a talk from elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// To the next slide.
    Next,
    /// To the one before.
    Back,
    /// To the first one.
    First,
    /// To the last one.
    Last,
    /// To this one, counted from 0.
    GoTo(u32),
    /// Makes the screen black.
    Black,
    /// Makes it white.
    White,
    /// Shows the slide again.
    Slide,
}

/// What the host says.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum FromHost {
    /// The speaker has been asked.
    Wait,
    /// The guest is in.
    Welcome {
        /// Which one of the list they are.
        you: GuestId,
        /// For coming back.
        pass: Pass,
        /// The highest number of their acts that has arrived.
        acts: u32,
    },
    /// The guest is not in, or not any more.
    Sorry {
        /// Why not.
        why: Sorry,
    },
    /// Where the talk stands.
    State(TalkState),
    /// What is drawn is something else now.
    Drawn {
        /// One more than the last one for this guest.
        number: u32,
        /// What has changed. The first one for each connection is [`Change::Blank`], so a host
        /// that says nothing of this kind is an older one, and takes no [`FromGuest::Touch`].
        change: Change,
    },
    /// What became of an act.
    Answer {
        /// Of the act.
        number: u32,
        /// What became of it.
        outcome: Outcome,
    },
    /// What belongs to a slide. Its picture comes in pieces.
    Slide {
        /// The state of the file.
        deck: u32,
        /// Counted from 0.
        slide: u32,
        /// Width and height of the page in points.
        size: (f32, f32),
        /// `None` if the host keeps the notes, or there are none.
        note: Option<Note>,
    },
}

/// Why somebody is not in the talk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sorry {
    /// The host does not want them.
    Refused,
    /// The host has sent them away.
    Removed,
    /// There are as many as there can be.
    Full,
    /// The host lets nobody else in.
    Closed,
    /// The talk is over.
    Over,
    /// Nobody was let in with this pass. They can ask again.
    Unknown,
    /// The host speaks this version.
    OtherVersion(u16),
}

/// What became of an act.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// The audience sees it.
    Done,
    /// It was done, but the slide cannot be drawn.
    NotDrawn,
    /// Something else was on already, so it was not done.
    Late,
    /// They have no control.
    NotYours,
    /// There is no such slide.
    NoSuchSlide,
}

/// A message that is none.
#[derive(Debug, Error)]
pub enum Unreadable {
    /// It is longer than any can be.
    #[error("a message of {0} bytes is too long")]
    TooLong(usize),
    /// It says nothing that we know.
    #[error("not a message of a talk")]
    Nonsense(#[from] serde_json::Error),
}

impl FromGuest {
    /// Reads what a guest has sent.
    ///
    /// # Errors
    ///
    /// Tells if it is too long, or not a message.
    pub fn read(text: &str) -> Result<Self, Unreadable> {
        read(text, LONGEST_FROM_GUEST)
    }

    /// As it is sent.
    #[must_use]
    pub fn write(&self) -> String {
        write(self)
    }
}

impl FromHost {
    /// Reads what the host has sent.
    ///
    /// # Errors
    ///
    /// Tells if it is too long, or not a message.
    pub fn read(text: &str) -> Result<Self, Unreadable> {
        read(text, LONGEST_FROM_HOST)
    }

    /// As it is sent.
    #[must_use]
    pub fn write(&self) -> String {
        write(self)
    }
}

fn read<T: DeserializeOwned>(text: &str, longest: usize) -> Result<T, Unreadable> {
    if text.len() > longest {
        return Err(Unreadable::TooLong(text.len()));
    }
    Ok(serde_json::from_str(text)?)
}

fn write(message: &impl Serialize) -> String {
    serde_json::to_string(message).expect("messages have only text keys")
}
