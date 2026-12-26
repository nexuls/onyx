//! Which app shall open a file, if not the usual one, and which is the usual one.
//!
//! An [`AppService`] knows the installed apps, and an [`AppList`] holds them while
//! the user searches for one. Opening a file with its usual app is not done here:
//! that needs no choice, and the system does it by itself.

mod list;
mod usual;

pub use list::{AppList, Fit};
/// Where the apps come from, and what they are.
pub use onyx_platform::apps::{
    App, AppError, AppService, CAN_BE_LISTED, FileKind, NoApps, Offer, service,
};
pub use usual::{UsualError, make_usual};
