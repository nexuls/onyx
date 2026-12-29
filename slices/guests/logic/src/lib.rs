//! The rules of a talk with guests (TLK-02 to TLK-09): who is in, who has control, and what
//! becomes of what they do.
//!
//! [`Host`] is the side of the speaker, and decides everything. [`Guest`] is the other side,
//! which asks and shows what it is told. Both are plain state: messages, answers of the
//! speaker and the time go in, and what is to be said comes out. The talk itself is outside, and
//! so is the network, in [`Wire`] and [`Call`], so that tests can lose messages and turn the clock.
//!
//! Coming and going is the same for all that can be done together, and has files of its own:
//! `room` for the host, and `visit` for the guest.
//!
//! Three things hold whatever the network does, and the tests in `network` try to break them:
//!
//! - Never more than one guest has control.
//! - An act is done at most once, and only if its guest had seen what is on now.
//! - A guest never shows a slide that the audience has not got to see.

#[cfg(test)]
mod anything;
mod board;
mod guest;
mod host;
mod host_name;
mod invitation;
#[cfg(test)]
mod network;
mod own_signals;
mod qr;
mod quality;
mod room;
mod secret;
mod settings;
mod visit;
mod wire;

pub use board::{Board, Dots};
pub use guest::{Guest, Seat, Stage, Waiting};
pub use host::{Drawn, Host, Order, Person, Role};
pub use host_name::HostName;
pub use invitation::Invitation;
/// What both sides speak.
pub use onyx_talk as talk;
pub use own_signals::OwnSignals;
pub use qr::QrCode;
pub use quality::{Grade, Loss, Quality, Way};
pub use room::{Door, Line};
pub use secret::{new_code, new_pass};
pub use settings::Settings;
pub use wire::{Address, Call, Direct, Gone, Heard, NoAddress, NotMet, Told, Wire};
