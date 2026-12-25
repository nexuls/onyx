//! Strata, the Onyx design system: theme tokens and shared components.
//!
//! Views take every colour, size and duration from here, so the look of the app
//! can change in one crate. The ideas behind it are in
//! `.agents/architecture/design-system.md`.
//!
//! Call [`init`] once after `gpui_kit::init`, then read the theme anywhere with
//! `cx.strata()`. [`set_look`] changes the colours and icons of the whole app.

mod carry;
pub mod components;
mod dates;
mod fade;
mod glide;
mod hover;
mod keys;
mod kit_theme;
mod menu;
mod shortcuts;
#[cfg(feature = "test-support")]
pub mod testing;
mod theme;
pub mod tokens;

pub use carry::{
    CarriedFile, CarriedFiles, CarryFiles, FileDrop, FileTarget, Held, Wish, let_go_of_files,
};
pub use dates::date_in_words;
pub use fade::{edge_fade, scroll_fade};
pub use glide::Glide;
/// Icons for the app: pass it to `with_assets`.
///
/// The Kit's smaller default set holds only the icons its own components use,
/// and a missing icon is drawn as blank space without an error.
pub use gpui_kit::assets::AllAssets as Assets;
pub use hover::{Hover, hover_on_base};
pub use menu::{MenuCommands, menu_row};
pub use shortcuts::{Shortcut, ShortcutGroup};
pub use theme::{ActiveStrata, Strata, ToHsla, appearance_of, init, set_density, set_look, shows};
