//! [`Settings`]: what is asked before files are changed, and what is said afterwards.
//!
//! Nothing here can lose a file. Deleting for good is always asked about, and replacing is
//! only ever the answer to a question about these very files.

use crate::Choice;

/// What dragging files to another folder of the same drive does. To another drive it copies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dragging {
    /// The files go there.
    #[default]
    Move,
    /// They stay, and copies go there.
    Copy,
    /// The user is asked each time.
    Ask,
}

onyx_fs::words!(Dragging {
    Dragging::Move => "move",
    Dragging::Copy => "copy",
    Dragging::Ask => "ask",
});

/// What happens when a name is taken.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TakenNames {
    /// The user is asked.
    #[default]
    Ask,
    /// The new one gets another name.
    KeepBoth,
    /// The new one stays where it is.
    Skip,
}

onyx_fs::words!(TakenNames {
    TakenNames::Ask => "ask",
    TakenNames::KeepBoth => "keep both",
    TakenNames::Skip => "skip",
});

impl TakenNames {
    /// The answer that the user has given once for all jobs.
    #[must_use]
    pub const fn answer(self) -> Option<Choice> {
        match self {
            Self::Ask => None,
            Self::KeepBoth => Some(Choice::KeepBoth),
            Self::Skip => Some(Choice::Skip),
        }
    }
}

onyx_fs::stored! {
    /// The choices of the user about work on files.
    pub struct Settings in "transfer.json", "The settings of file operations" {
        /// Whether to ask before files go to the trash.
        asks_before_trash: bool = false, "ask before trash";
        /// What dragging within a drive does.
        dragging: Dragging = Dragging::Move, "drag within a drive";
        /// What happens when a name is taken.
        taken_names: TakenNames = TakenNames::Ask, "taken names";
        /// Whether the desktop says when a long job has ended.
        tells_desktop: bool = false, "tell the desktop";
    }
}
