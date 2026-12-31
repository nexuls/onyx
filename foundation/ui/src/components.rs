//! Shared components: pieces that several slices draw the same way.
//!
//! A component belongs here on its third use, or when it carries the look of
//! Onyx. For everything else use the GPUI Kit component directly. Add each new
//! one to the gallery in the same change.

mod button;
mod capacity_bar;
mod entry_row;
mod entry_tile;
mod file_icon;
mod fitted_row;
mod key_caps;
mod loader;
mod mark_letter;
mod page_tabs;
pub mod question;
mod resize_handle;
mod seen_bar;
mod segments;
mod settings_group;
mod stepper;
mod vein_band;
mod window_bar;
mod window_controls;

pub use button::{Available, Room, icon_button, word_button};
pub use capacity_bar::CapacityBar;
pub use entry_row::EntryRow;
pub use entry_tile::EntryTile;
pub use file_icon::FileIcon;
pub use fitted_row::FittedRow;
pub use key_caps::KeyCaps;
pub use loader::Loader;
pub use mark_letter::MarkLetter;
pub use page_tabs::{PageTab, PageTabs};
pub use resize_handle::ResizeHandle;
pub use segments::Segments;
pub use settings_group::{SettingsGroup, SettingsRow};
pub use stepper::Stepper;
pub use vein_band::VeinBand;
pub use window_bar::{GRIP, WindowBar, grip};
pub use window_controls::{WindowControls, WindowEdge};
