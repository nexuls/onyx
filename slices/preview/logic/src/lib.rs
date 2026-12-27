//! Turns files into pictures that can be shown (PRV-01, PRV-09), large ones and small ones.
//!
//! Files may come from anywhere, and a folder shows them without being asked to. So the
//! work is done by helpers, which are processes of their own: [`Previews`] is the app's
//! side with the queue, [`serve`] is theirs. What needs no decoding is told by [`glance`].
//! This crate does not decide what is
//! shown where. Small pictures are kept on the disk as the desktop wants it. [`Sight`] says
//! which part of a picture is seen, and how large.

mod beginning;
mod cache;
mod decode;
mod glance;
mod helper;
mod panel;
mod picture;
mod queue;
mod settings;
mod sight;
mod summary;
mod wire;

pub use beginning::Beginning;
pub use glance::{Glance, GlanceJob, glance};
pub use helper::{is_helper, serve};
/// The ends of a [`GlanceJob`].
pub use onyx_jobs::{Control, Event};
pub use panel::Panel;
pub use picture::{Decoded, Picture, Side, Size, Unreadable};
pub use queue::{Answer, PreviewError, Previews, Urgency};
pub use settings::{Reach, Settings};
pub use sight::{Frame, Sight};
pub use summary::Summary;
