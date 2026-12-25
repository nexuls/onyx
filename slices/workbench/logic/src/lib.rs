//! The panes and tabs of a window, without knowing what a tab shows.
//!
//! A [`Workspace`] is one or more panes that share the space as its [`Layout`]
//! says. Each has [`Tabs`]: at least one, of which one is current. Closing the
//! last tab is therefore not possible by accident: the caller has to decide what
//! that means. [`Landing`] is where a dragged tab goes, [`ClosedTabs`] remembers
//! what was closed, and [`Sidebar`] is the size of the area beside it all.
//! [`Session`] is what the next start brings back, also of the folders that were
//! opened in Geode, which have tabs of their own.

mod area;
mod closed_tabs;
mod content;
mod geodes;
mod landing;
mod layout;
mod session;
mod sidebar;
mod tabs;
mod workspace;

pub use area::{Area, Axis, Share, Side};
pub use closed_tabs::ClosedTabs;
pub use content::TabContent;
pub use geodes::{Geode, Geodes, SidePart};
pub use landing::{Landing, strip_position};
pub use layout::{Divider, Layout, PaneId, Placement, SplitId};
pub use session::{Session, WindowSize};
pub use sidebar::Sidebar;
pub use tabs::{Closing, Tabs};
pub use workspace::{Pane, Spot, Workspace};
