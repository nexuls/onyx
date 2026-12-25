//! [`TabView`]: whatever is in a tab.
//!
//! The `workbench` slice moves tabs around without knowing what they show, and
//! each other slice draws one kind of content without knowing about tabs. This
//! is where the kinds come together.

use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, FocusHandle, Focusable, Render, Window};
use onyx_browse::ViewSettings;
use onyx_browse_ui::BrowseView;
use onyx_core::AbsPath;
use onyx_editor_ui::EditorView;
use onyx_terminal::Program;
use onyx_terminal_ui::TerminalView;
use onyx_workbench::TabContent;
use onyx_workbench_ui::{TabLabel, TabState};

mod label;
mod start;

pub(crate) use self::label::name as name_of;
use self::start::StartView;

/// The view in one tab.
pub(crate) enum TabView {
    /// The files in a folder.
    Folder(Entity<BrowseView>),
    /// The text of a file.
    File {
        view: Entity<EditorView>,
        /// Otherwise the next file that is only looked at takes its place.
        kept: bool,
    },
    /// A shell.
    Terminal(Entity<TerminalView>),
    /// Nothing yet, in Geode.
    Start(Entity<StartView>),
}

impl TabView {
    /// Makes the view for something. `settings` say how a folder looks,
    /// and `shell` what runs in a terminal.
    pub(crate) fn new(
        content: &TabContent,
        home: Option<AbsPath>,
        settings: ViewSettings,
        shell: Program,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        match content {
            TabContent::File(file) => {
                let file = file.clone();
                Self::File {
                    view: cx.new(|cx| EditorView::new(file, window, cx)),
                    kept: true,
                }
            }
            TabContent::Terminal(folder) => {
                let folder = folder.clone();
                Self::Terminal(cx.new(|cx| TerminalView::new(shell, folder, cx)))
            }
            TabContent::Start(folder) => {
                let folder = folder.clone();
                Self::Start(cx.new(|cx| StartView::new(folder, cx)))
            }
            TabContent::Folder(folder) => {
                let folder = folder.clone();
                Self::Folder(cx.new(|cx| BrowseView::new(folder, home, settings, window, cx)))
            }
        }
    }

    /// The files, if this shows any.
    pub(crate) const fn files(&self) -> Option<&Entity<BrowseView>> {
        match self {
            Self::Folder(view) => Some(view),
            Self::File { .. } | Self::Terminal(_) | Self::Start(_) => None,
        }
    }

    /// The editor, if this is one.
    pub(crate) const fn editor(&self) -> Option<&Entity<EditorView>> {
        match self {
            Self::File { view, .. } => Some(view),
            Self::Folder(_) | Self::Terminal(_) | Self::Start(_) => None,
        }
    }

    /// A file to look at, until the next one takes its place.
    pub(crate) fn passing(file: AbsPath, window: &mut Window, cx: &mut App) -> Self {
        Self::File {
            view: cx.new(|cx| EditorView::new(file, window, cx)),
            kept: false,
        }
    }

    /// Whether another file may take its place. Never if something would be lost.
    pub(crate) fn is_passing(&self, cx: &App) -> bool {
        matches!(self, Self::File { view, kept: false } if !view.read(cx).is_unsaved(cx))
    }

    /// From now on it stays until it is closed.
    pub(crate) const fn keep(&mut self) {
        if let Self::File { kept, .. } = self {
            *kept = true;
        }
    }

    /// The terminal, if this is one.
    #[cfg(test)]
    pub(crate) const fn shell(&self) -> Option<&Entity<TerminalView>> {
        match self {
            Self::Terminal(view) => Some(view),
            Self::Folder(_) | Self::File { .. } | Self::Start(_) => None,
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
            Self::File { view, .. } => TabContent::File(view.read(cx).path().clone()),
            Self::Terminal(view) => TabContent::Terminal(view.read(cx).folder().clone()),
            Self::Start(view) => TabContent::Start(view.read(cx).folder().clone()),
        }
    }

    /// What the tab says. `home` has a name of its own.
    pub(crate) fn label(&self, home: Option<&AbsPath>, cx: &App) -> TabLabel {
        match self {
            Self::Folder(view) => label::of_folder(view.read(cx).folder(), home),
            Self::File { view, .. } => {
                let state = if view.read(cx).is_unsaved(cx) {
                    TabState::Unsaved
                } else if self.is_passing(cx) {
                    TabState::Passing
                } else {
                    TabState::Idle
                };
                label::of_file(view.read(cx).path(), state)
            }
            Self::Terminal(view) => {
                let view = view.read(cx);
                label::of_terminal(view.folder(), home, view.running())
            }
            Self::Start(_) => label::of_start(),
        }
    }
}

impl Focusable for TabView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self {
            Self::Folder(view) => view.focus_handle(cx),
            Self::File { view, .. } => view.focus_handle(cx),
            Self::Terminal(view) => view.focus_handle(cx),
            Self::Start(view) => view.focus_handle(cx),
        }
    }
}

impl Render for TabView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        match self {
            Self::Folder(view) => view.clone().into_any_element(),
            Self::File { view, .. } => view.clone().into_any_element(),
            Self::Terminal(view) => view.clone().into_any_element(),
            Self::Start(view) => view.clone().into_any_element(),
        }
    }
}
