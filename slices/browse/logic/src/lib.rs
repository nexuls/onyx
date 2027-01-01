//! One folder on screen: its rows, their order, selection and history.
//!
//! A [`Feed`] does the heavy work on a thread of its own. It lists the folder,
//! watches it, sorts, and publishes finished [`Snapshot`]s. The interface only
//! draws the latest one, so it stays responsive in folders of any size.
//!
//! [`Selection`] and [`History`] live with the interface. They refer to entries
//! by name and never by position, because positions change under them. A
//! [`Lattice`] tells which entries a box on the page touches.

mod columns;
mod completion;
mod contents;
mod feed;
mod folder_views;
mod habits;
mod history;
mod lattice;
mod order;
mod path_input;
mod row;
mod rows;
mod selection;
mod view_settings;

pub use columns::{Column, ColumnWidths, Columns};
pub use completion::{Unfinished, folders_in};
pub use contents::{Filter, Kinds, Options};
pub use feed::{Feed, Listing, Snapshot};
pub use folder_views::FolderViews;
pub use habits::{Habits, Opening};
pub use history::{History, Visit};
pub use lattice::{Lattice, PagePoint, Track};
pub use onyx_fs::FolderError;
pub use order::{Direction, Order, SortBy};
pub use path_input::parse_path_input;
pub use row::Row;
pub use rows::Rows;
pub use selection::{Click, Selection, Step};
pub use view_settings::{Layout, TileSize, ViewSettings};

/// The settings file of this slice.
pub type Store = onyx_fs::SettingsFile<ViewSettings>;
