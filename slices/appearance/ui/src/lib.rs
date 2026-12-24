//! The page where the user picks a theme and icons, and the model behind it.
//!
//! [`AppearanceModel`] lives as long as the app. It draws the chosen look, saves
//! choices, and follows the system when it changes. [`AppearanceView`] is the
//! page, and exists only while it is open.

mod card;
mod model;
mod preview;
mod view;

pub use model::{AppearanceModel, Loaded};
pub use view::{AppearanceView, Closed, init};
