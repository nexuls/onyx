//! Where a user may want to go: standard folders, the trash, folders they pinned,
//! and volumes.
//!
//! [`follow`] keeps an eye on the folders and volumes of the system from its own
//! thread and publishes a new [`Places`] whenever something changed, for example
//! a drive that was plugged in. [`Pins`] are the folders of the user's own
//! choice. A [`Board`] holds all of it in the order to show, and says which
//! [`Spot`] a folder belongs to.

mod board;
mod follow;
mod pins;
mod places;

pub use board::{Board, Spot};
pub use follow::follow;
pub use pins::Pins;
pub use places::Places;

/// The file that remembers the pinned folders.
pub type Store = onyx_fs::SettingsFile<Pins>;
