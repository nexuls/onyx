//! Changes files: creates, renames, copies, moves and deletes them, and takes
//! all of that back.
//!
//! A [`Request`] says what the user wants, and [`start`] turns it into a job. The
//! job asks about [`Conflict`]s, and its [`Report`] names whatever did not work.
//! The report also holds a [`Journal`] of what was changed, and undoing is one
//! more request, made from that. The steps themselves are in `onyx-fs`, which
//! never replaces anything.

mod conflict;
mod discard;
mod dropped;
mod engine;
mod history;
mod journal;
mod make;
mod names;
mod pace;
mod progress;
mod report;
mod request;
mod settings;

pub use conflict::{Answer, Choice, Conflict, Side};
pub use discard::{Discard, Originals, Unwanted};
pub use dropped::intent_for;
pub use engine::{TransferJob, start};
pub use history::{History, Past};
pub use journal::Journal;
pub use make::{Make, Site, Verb};
/// What the interface needs to make requests.
pub use onyx_fs::{ConfirmedDelete, ConfirmedErase, Trash, TrashedItem};
pub use onyx_jobs::{Control, Event, Question, State};
pub use onyx_platform::clipboard::{
    ClipboardService, FileClip, FileClipboard, Intent, PrivateClipboard,
};
pub use pace::Pace;
pub use progress::{Amount, Progress};
pub use report::{Problem, Reason, Report};
pub use request::Request;
pub use settings::{Dragging, Settings, TakenNames};
