//! Turns files into pictures that can be shown (PRV-01, PRV-09).
//!
//! Files may come from anywhere, and a folder shows them without being asked to. So the
//! work is done by helpers, which are processes of their own: [`Previews`] is the app's
//! side with the queue, [`serve`] is theirs. This crate does not decide what is shown
//! where, and does not keep pictures.

mod decode;
mod helper;
mod picture;
mod queue;
mod wire;

pub use helper::{is_helper, serve};
pub use picture::{Decoded, Picture, Side, Size, Unreadable};
pub use queue::{Answer, PreviewError, Previews, Urgency};
