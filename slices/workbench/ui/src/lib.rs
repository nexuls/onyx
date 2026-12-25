//! Panes with tabs, and the commands for them.
//!
//! [`WorkspaceView`] draws an `onyx_workbench::Workspace` as cards next to each
//! other. Each card has a strip of tabs, which can be dragged within a strip,
//! into another one, or to the edge of a card to split it. What a tab contains
//! is up to the app: any view that can take the focus.

mod actions;
mod dragged;
mod glide;
mod shortcuts;
mod tab;
mod workspace_view;

pub use actions::{
    CloseTab, FocusSidebar, MoveTabBack, MoveTabForward, NewTab, NextPane, NextTab, PreviousPane,
    PreviousTab, ReopenTab, SelectTab, SplitDown, SplitRight, ToggleSidebar, init,
};
pub use shortcuts::shortcuts;
pub use tab::{TabLabel, TabState};
pub use workspace_view::{Chrome, WorkspaceEvent, WorkspaceView};
