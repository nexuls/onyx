//! Shared components: pieces that several slices draw the same way.
//!
//! A component belongs here on its third use, or when it carries the look of
//! Onyx. For everything else use the GPUI Kit component directly. Add each new
//! one to the gallery in the same change.

mod capacity_bar;
mod entry_row;
mod file_icon;
mod vein_band;

pub use capacity_bar::CapacityBar;
pub use entry_row::EntryRow;
pub use file_icon::FileIcon;
pub use vein_band::VeinBand;
