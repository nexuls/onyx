//! [`TalkState`]: everything that a guest knows of a talk, apart from the slides themselves.

use serde::{Deserialize, Serialize};

use crate::{Action, GuestName, MOST_GUESTS, Sent, Shown, Signal, Signals};

/// One guest of a talk. Numbers are not given again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GuestId(pub u32);

/// Whether a guest can be reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Presence {
    /// They see the talk.
    Here,
    /// Their connection is gone, and they may come back.
    Away,
}

/// A guest, as all others see them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listed {
    /// Who it is.
    pub id: GuestId,
    /// What they are called. No two have the same.
    pub name: GuestName,
    /// Whether they can be reached.
    pub presence: Presence,
    /// They have asked for control.
    pub asks: bool,
}

/// How long the talk goes on already.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Time {
    /// In milliseconds, when the state was sent.
    pub passed: u64,
    /// Whether it is counted on.
    pub is_running: bool,
}

/// What a guest has done to the talk.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deed {
    /// By name, since they may have left.
    pub who: GuestName,
    /// What they wanted.
    pub action: Action,
}

/// Where a talk stands. It is always sent whole, so whoever missed one is right again with
/// the next.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Raw")]
pub struct TalkState {
    number: u32,
    shown: Shown,
    time: Time,
    host: GuestName,
    guests: Vec<Listed>,
    control: Option<GuestId>,
    last: Option<Deed>,
    signals: Signals,
    sent: Vec<Sent>,
}

#[derive(Deserialize)]
struct Raw {
    number: u32,
    shown: Shown,
    time: Time,
    host: GuestName,
    guests: Vec<Listed>,
    control: Option<GuestId>,
    last: Option<Deed>,
    #[serde(default)]
    signals: Signals,
    #[serde(default)]
    sent: Vec<Sent>,
}

impl TalkState {
    /// `None` if there are too many guests, or if the one with control is none of them.
    #[must_use]
    pub fn new(
        number: u32,
        shown: Shown,
        time: Time,
        host: GuestName,
        guests: Vec<Listed>,
        control: Option<GuestId>,
        last: Option<Deed>,
    ) -> Option<Self> {
        let is_there = |id| guests.iter().any(|guest| guest.id == id);
        if guests.len() > MOST_GUESTS || !control.is_none_or(is_there) {
            return None;
        }
        Some(Self {
            number,
            shown,
            time,
            host,
            guests,
            control,
            last,
            signals: Signals::default(),
            sent: Vec::new(),
        })
    }

    /// The same with the buttons that guests have, and the signals that all see now. The last
    /// of them is the newest. Of too many, the oldest are left out.
    #[must_use]
    pub fn with_signals(mut self, signals: Signals, mut sent: Vec<Sent>) -> Self {
        sent.drain(..sent.len().saturating_sub(MOST_GUESTS));
        (self.signals, self.sent) = (signals, sent);
        self
    }

    /// Grows with every state. A lower one is old, however late it comes.
    #[must_use]
    pub const fn number(&self) -> u32 {
        self.number
    }

    /// What the audience sees.
    #[must_use]
    pub const fn shown(&self) -> Shown {
        self.shown
    }

    /// How long the talk goes on.
    #[must_use]
    pub const fn time(&self) -> Time {
        self.time
    }

    /// What the speaker is called. They have control whenever no guest has it.
    #[must_use]
    pub const fn host(&self) -> &GuestName {
        &self.host
    }

    /// Everybody who was admitted.
    #[must_use]
    pub fn guests(&self) -> &[Listed] {
        &self.guests
    }

    /// The one guest who has control, or none.
    #[must_use]
    pub const fn control(&self) -> Option<GuestId> {
        self.control
    }

    /// What a guest did last.
    #[must_use]
    pub const fn last(&self) -> Option<&Deed> {
        self.last.as_ref()
    }

    /// What guests can tell with one press. None from a host that knows no signals.
    #[must_use]
    pub fn signals(&self) -> &[Signal] {
        self.signals.all()
    }

    /// What guests have told a moment ago, the newest last. It belongs on the screen for as
    /// long as it is in here.
    #[must_use]
    pub fn sent(&self) -> &[Sent] {
        &self.sent
    }
}

impl TryFrom<Raw> for TalkState {
    type Error = &'static str;

    fn try_from(it: Raw) -> Result<Self, Self::Error> {
        Self::new(
            it.number, it.shown, it.time, it.host, it.guests, it.control, it.last,
        )
        .map(|state| state.with_signals(it.signals, it.sent))
        .ok_or("the list of guests makes no sense")
    }
}
