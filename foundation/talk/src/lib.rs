//! What the host of a talk and its guests say to each other (TLK-02 to TLK-09).
//!
//! Everything here comes from another computer, whose program may have been changed. So each
//! message is read once, with limits, into types that cannot hold nonsense. This crate knows
//! neither the network nor the rules of who may do what, which are in the slice `guests`. It
//! depends on nothing else of Onyx. The page for the browser, in `web/page`, speaks the same in
//! a language of its own.
//!
//! A guest cannot say where the talk stands, only ask for a [`Action`]. Where it stands is
//! told by the host alone, whole each time, in a [`TalkState`].

mod code;
mod drawing;
mod frame;
mod guest_name;
mod message;
mod note;
mod pass;
mod piece;
mod signal;
mod state;
mod touch;
mod view;

pub use code::{Code, NoCode};
pub use drawing::{Change, Figure, Mark, Place, Thickness, Tint};
pub use frame::{Frame, LONGEST_FRAME};
pub use guest_name::{GuestName, NameError};
pub use message::{Act, Action, FromGuest, FromHost, Outcome, Sorry, Unreadable};
pub use note::Note;
pub use pass::Pass;
pub use piece::{Detail, Piece, Pieces, Whole, cut};
pub use signal::{Hue, Sent, Signal, SignalWords, Signals, Symbol};
pub use state::{Deed, GuestId, Listed, Presence, TalkState, Time};
pub use touch::{Brush, Path, Touch, Written};
pub use view::{Scene, Shown, View};

/// Both sides have to speak the same one.
pub const VERSION: u16 = 1;
/// So many are in a talk. Each gets all slides from the host, whose line is the limit.
pub const MOST_GUESTS: usize = 20;
