//! Colours, palettes, and the theme formats of other desktops.
//!
//! Onyx draws its own widgets, so a GTK or Qt theme cannot be applied as it is.
//! What can be taken from it are its colours: each parser here turns one format
//! into [`SystemColors`], and [`Palette::derive`] builds a complete, readable
//! palette from those few. Built-in themes are palettes too, so the rest of the
//! app cannot tell where a theme came from.
//!
//! The crate is pure. Finding and reading the files is the job of
//! `onyx-platform`.

mod built_in;
mod change;
mod color;
mod density;
mod derive;
mod fonts;
pub mod gtk;
pub mod icon_theme;
mod icons;
mod ini;
mod ink;
pub mod kde;
mod look;
mod palette;
mod panes;
pub mod qt;
mod theme_id;

pub use built_in::BuiltIn;
pub use change::Edited;
pub use color::Color;
pub use density::{Density, DensityError};
pub use derive::SystemColors;
pub use fonts::Fonts;
pub use icons::{PackIcons, icon_names};
pub use look::Look;
pub use palette::{Appearance, Palette, Vein};
pub use panes::{Panes, PanesError};
pub use theme_id::{PackName, ThemeId, ThemeIdError, ThemeKind};
