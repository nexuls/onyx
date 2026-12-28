//! The settings of Onyx as a whole. What belongs to one feature is in its own slice.
//!
//! [`General`] is about the start, new tabs, words and the frame of the window. The user can
//! give commands other keys, which [`KeyChoices`] keeps, and take all settings along in one
//! file, a [`Bundle`].

mod bundle;
mod general;
mod key_choices;

pub use bundle::{Bundle, BundleError};
pub use general::{General, Motion, NewTab, Start};
pub use key_choices::KeyChoices;
