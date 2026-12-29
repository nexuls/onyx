//! Guests in a talk as the speaker sees them (TLK-02, TLK-03, TLK-05).
//!
//! [`Sharing`] holds the rules and the network of one talk, and never changes the talk
//! itself: it asks for that with a [`SharingEvent`], and hears when the audience sees it. The
//! app connects it with the presentation. [`RemoteControl`] switches it on, and [`GuestsPanel`]
//! has the code, whoever waits at the door, and who has control.

mod card;
mod code;
mod connections;
mod front;
mod knocks;
mod list;
mod naming;
mod numbers;
mod panel;
mod remote_control;
mod sharing;
#[cfg(any(test, feature = "test-support"))]
pub mod testing;
#[cfg(test)]
mod tests;

pub use connections::{StatusParts, status_parts};
pub use front::Front;
pub use panel::GuestsPanel;
pub use remote_control::RemoteControl;
pub use sharing::{Meeting, Sharing, SharingEvent};
