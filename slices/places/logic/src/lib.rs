//! Where a user may want to go: standard folders, the trash, folders they pinned,
//! and volumes, mounted or not.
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
mod shown;

pub use board::{Board, Spot};
pub use follow::follow;
/// Who mounts and ejects drives, and what can go wrong.
pub use onyx_platform::drives::{
    DriveError, DriveService, NoDrives, Passphrase, service as drives,
};
pub use pins::Pins;
pub use places::Places;
pub use shown::Shown;
