//! Guests in a talk as the speaker sees them (TLK-02, TLK-03, TLK-05), and the talk of
//! somebody else as a guest sees it (TLK-07).
//!
//! [`Sharing`] holds the rules and the network of one talk, and never changes the talk
//! itself: it asks for that with a [`SharingEvent`], and hears when the audience sees it. The
//! app connects it with the presentation. [`RemoteControl`] switches it on, and [`GuestsPanel`]
//! has the code, whoever waits at the door, and who has control. [`SignalBanner`] shows what
//! guests tell with one press (TLK-08), on both sides.
//!
//! [`Visiting`] is the other side. [`VisitDoor`] asks for the code and tells what the guest
//! waits for, and [`VisitPanel`] and [`VisitButtons`] stand around the slides afterwards.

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
mod signals;
#[cfg(any(test, feature = "test-support"))]
pub mod testing;
#[cfg(test)]
mod tests;
mod visit;

pub use connections::{StatusParts, status_parts};
pub use front::Front;
pub use panel::GuestsPanel;
pub use remote_control::RemoteControl;
pub use sharing::{Meeting, Sharing, SharingEvent};
pub use signals::{SignalBanner, signal_icon, signal_vein};
pub use visit::{
    Described, VisitButtons, VisitDoor, VisitEvent, VisitPanel, Visiting, visit_parts,
};
