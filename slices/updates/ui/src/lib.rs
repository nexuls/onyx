//! New versions of Onyx on screen.
//!
//! [`UpdateModel`] looks for them, and knows how far an update is. [`UpdateCard`] tells about
//! it in a corner of the window, and asks twice: before the download, and before Onyx is
//! replaced and started again. The app hears an [`UpdateEvent`] before anything closes.

mod card;
mod model;
mod state;

pub use card::UpdateCard;
pub use model::{UpdateEvent, UpdateModel};
