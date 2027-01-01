//! Which app shall open a file, if not the usual one, and which is the usual one.
//!
//! An [`AppService`] knows the installed apps, and an [`AppList`] holds them while
//! the user searches for one. Opening a file with its usual app is not done here:
//! that needs no choice, and the system does it by itself. [`Elsewhere`] holds the types that
//! Onyx leaves to others, although it could open them.

mod elsewhere;
mod list;
mod role;
mod text;
mod usual;

pub use elsewhere::Elsewhere;
pub use list::{AppList, Fit};
/// Where the apps come from, and what they are.
pub use onyx_platform::apps::{
    App, AppError, AppService, CAN_BE_LISTED, FileKind, NoApps, Offer, service,
};
pub use onyx_platform::default_app::{Desktop, Role};
pub use role::{RoleError, has_role, leave_role, take_role};
pub use text::TextError;
pub use usual::{UsualError, make_usual};
