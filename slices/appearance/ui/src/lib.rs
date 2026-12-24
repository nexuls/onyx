//! The pages where the user picks a theme and icons, and the model behind them.
//!
//! [`AppearanceModel`] lives as long as the app. It draws the chosen look, saves
//! choices, and follows the system when it changes. [`theme_page`] and
//! [`icon_page`] are pages for a settings dialog.

mod card;
mod model;
mod pages;
mod preview;

pub use model::{AppearanceModel, Loaded};
pub use pages::{icon_page, theme_page};
