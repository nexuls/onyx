//! The dialog that chooses an app for a file.
//!
//! [`AppsView`] lists the apps, finds one while its name is typed, and says which
//! was chosen, to open files with it once or always. It starts nothing: the app hears an [`AppsEvent`] and does it,
//! because it also shows what went wrong.

mod actions;
mod apps_view;

pub use actions::{OpenWith, init, shortcuts};
pub use apps_view::{AppsEvent, AppsView, Purpose};
