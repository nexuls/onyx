//! Which theme and icons to use, and remembering the choice.
//!
//! The user picks from the built-in themes, the themes installed for GTK, KDE
//! and Qt, or "whatever the system uses". This crate turns that choice into a
//! [`onyx_theme::Look`] and keeps it in a settings file. A choice that cannot be
//! met now, such as a theme on another computer, is reported and replaced on
//! screen, but stays in the settings.
//!
//! Most functions read files, so call them off the UI thread.

mod catalogue;
mod choice;
mod families;
mod resolve;
mod settings;

pub use catalogue::{Catalogue, IconOption, Sides, ThemeGroup, ThemeOption};
pub use choice::{Brightness, ChoiceError, IconChoice, ThemeChoice};
/// What the app must supply: access to the themes of the system.
pub use onyx_platform::themes::{IconPack, InstalledTheme, NoThemes, ThemeError, ThemeService};
pub use resolve::{Resolved, resolve};
pub use settings::Settings;

/// The settings file of this slice.
pub type Store = onyx_fs::SettingsFile<Settings>;
