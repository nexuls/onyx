//! Where a user may want to go: standard folders and volumes.
//!
//! [`follow`] keeps an eye on them from its own thread and publishes a new
//! [`Places`] whenever something changed, for example a drive that was plugged
//! in. [`Places::around`] says which place a folder belongs to.

mod follow;
mod places;

pub use follow::follow;
pub use places::Places;
