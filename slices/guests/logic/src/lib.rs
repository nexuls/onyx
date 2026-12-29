//! The rules of a talk with guests (TLK-02 to TLK-05): who is in, who has control, and what
//! becomes of what they do.
//!
//! [`Host`] is the side of the speaker, and decides everything. [`Guest`] is the other side,
//! which asks and shows what it is told. Both are plain state: messages, answers of the
//! speaker and the time go in, and what is to be said comes out. The network is outside, and
//! so is the talk itself, so that tests can lose messages and turn the clock.
//!
//! Three things hold whatever the network does, and the tests in `network` try to break them:
//!
//! - Never more than one guest has control.
//! - An act is done at most once, and only if its guest had seen what is on now.
//! - A guest never shows a slide that the audience has not got to see.

mod guest;
mod host;
#[cfg(test)]
mod network;

pub use guest::{Guest, Seat, Stage, Waiting};
pub use host::{Door, Drawn, Host, Line, Order, Person};
/// What both sides speak.
pub use onyx_talk as talk;
