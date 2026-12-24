//! The panes and tabs of a window, without knowing what a tab shows.
//!
//! A [`Workspace`] is one or more panes that share the space as its [`Layout`]
//! says. Each has [`Tabs`]: at least one, of which one is current. Closing the
//! last tab is therefore not possible by accident: the caller has to decide what
//! that means. [`Landing`] is where a dragged tab goes, [`ClosedTabs`] remembers
//! what was closed, and [`Sidebar`] is the size of the area beside it all.

mod area;
mod closed_tabs;
mod landing;
mod layout;
mod sidebar;
mod tabs;
mod workspace;

pub use area::{Area, Axis, Share, Side};
pub use closed_tabs::ClosedTabs;
pub use landing::{Landing, strip_position};
pub use layout::{Divider, Layout, PaneId, Placement, SplitId};
pub use sidebar::Sidebar;
pub use tabs::{Closing, Tabs};
pub use workspace::{Pane, Spot, Workspace};

/// The file that remembers the sidebar.
pub type Store = onyx_fs::SettingsFile<Sidebar>;
