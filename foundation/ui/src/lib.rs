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
mod in_use;
mod keys;
mod kit_theme;
mod line;
mod logo;
mod menu;
pub mod page;
mod shortcuts;
#[cfg(feature = "test-support")]
pub mod testing;
mod theme;
pub mod tokens;
mod wheel;
mod wording;

pub use carry::{
    CarriedFile, CarriedFiles, CarryFiles, FileDrop, FileTarget, Held, Wish, let_go_of_files,
};
pub use dates::{date_in_full, date_in_words, moment_in_full, time_ago, time_of_day};
pub use fade::{edge_fade, scroll_fade};
pub use glide::Glide;
pub use hover::{Hover, hover_on_base};
pub use in_use::{
    ActiveSettings, change_settings, follow_settings, follow_settings_everywhere,
    follow_settings_in,
};
pub use line::{figures, fitted_line, shaped_line};
pub use logo::{Assets, Logo, Symbol, logo};
pub use menu::{MenuCommands, menu_row};
pub use shortcuts::{Shortcut, ShortcutGroup, with_key};
pub use theme::{
    ActiveStrata, Strata, ToHsla, appearance_of, init, set_density, set_fonts, set_look, set_panes,
    shows,
};
pub use wheel::{SmoothScrolling, smooth_wheel};
pub use wording::sentence;
