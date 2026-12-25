//! [`TabView`]: whatever is in a tab.
//!
//! The `workbench` slice moves tabs around without knowing what they show, and
//! each other slice draws one kind of content without knowing about tabs. This
//! is where the kinds come together.

use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, FocusHandle, Focusable, Render, Window};
use onyx_browse_ui::BrowseView;
use onyx_core::AbsPath;
use onyx_workbench::TabContent;
use onyx_workbench_ui::TabLabel;

mod label;

/// The view in one tab.
pub(crate) enum TabView {
    /// The files in a folder.
    Folder(Entity<BrowseView>),
}

impl TabView {
    /// The files, if this shows any.
    #[allow(clippy::unnecessary_wraps, reason = "other kinds of tabs follow")]
    pub(crate) const fn files(&self) -> Option<&Entity<BrowseView>> {
        match self {
            Self::Folder(view) => Some(view),
        }
    }

    /// The folder this is about. Whatever is opened from here starts there.
    pub(crate) fn folder(&self, cx: &App) -> AbsPath {
        self.content(cx).folder()
    }

    /// What to remember, to open the same again.
    pub(crate) fn content(&self, cx: &App) -> TabContent {
        match self {
            Self::Folder(view) => TabContent::Folder(view.read(cx).folder().clone()),
        }
    }

    /// What the tab says. `home` has a name of its own.
    pub(crate) fn label(&self, home: Option<&AbsPath>, cx: &App) -> TabLabel {
        match self {
            Self::Folder(view) => label::of_folder(view.read(cx).folder(), home),
        }
    }
}

impl Focusable for TabView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self {
            Self::Folder(view) => view.focus_handle(cx),
        }
    }
}

impl Render for TabView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        match self {
            Self::Folder(view) => view.clone().into_any_element(),
        }
    }
}
