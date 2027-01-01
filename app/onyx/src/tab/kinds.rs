//! Asks a tab for the view in it, for whoever can only do something with one kind.

use gpui_kit::Entity;
use onyx_archive_ui::ArchiveView;
use onyx_browse_ui::BrowseView;
use onyx_editor_ui::EditorView;
use onyx_player_ui::PlayerView;
use onyx_preview_ui::ViewerView;
#[cfg(all(test, unix))]
use onyx_terminal_ui::TerminalView;
use onyx_usage_ui::UsageView;
use onyx_web_ui::WebView;

use super::TabView;
use crate::visiting::VisitView;

impl TabView {
    /// The files, if this shows any.
    pub(crate) const fn files(&self) -> Option<&Entity<BrowseView>> {
        match self {
            Self::Folder(view) => Some(view),
            Self::File { .. }
            | Self::Viewer { .. }
            | Self::Player { .. }
            | Self::Terminal(_)
            | Self::Start(_)
            | Self::Visit(_)
            | Self::Repository(_)
            | Self::Insight(_)
            | Self::Usage { .. }
            | Self::History(_)
            | Self::Archive { .. }
            | Self::Web { .. }
            | Self::Changes { .. } => None,
        }
    }

    /// The editor, if this is one.
    pub(crate) const fn editor(&self) -> Option<&Entity<EditorView>> {
        match self {
            Self::File { view, .. } => Some(view),
            Self::Folder(_)
            | Self::Viewer { .. }
            | Self::Player { .. }
            | Self::Terminal(_)
            | Self::Start(_)
            | Self::Visit(_)
            | Self::Repository(_)
            | Self::Insight(_)
            | Self::Usage { .. }
            | Self::History(_)
            | Self::Archive { .. }
            | Self::Web { .. }
            | Self::Changes { .. } => None,
        }
    }

    /// The viewer, if this is one.
    pub(crate) const fn viewer(&self) -> Option<&Entity<ViewerView>> {
        match self {
            Self::Viewer { view, .. } => Some(view),
            Self::Folder(_)
            | Self::File { .. }
            | Self::Player { .. }
            | Self::Terminal(_)
            | Self::Start(_)
            | Self::Visit(_)
            | Self::Repository(_)
            | Self::Insight(_)
            | Self::Usage { .. }
            | Self::History(_)
            | Self::Archive { .. }
            | Self::Web { .. }
            | Self::Changes { .. } => None,
        }
    }

    /// The player, if this is one.
    pub(crate) const fn player(&self) -> Option<&Entity<PlayerView>> {
        match self {
            Self::Player { view, .. } => Some(view),
            Self::Folder(_)
            | Self::File { .. }
            | Self::Viewer { .. }
            | Self::Terminal(_)
            | Self::Start(_)
            | Self::Visit(_)
            | Self::Repository(_)
            | Self::Insight(_)
            | Self::Usage { .. }
            | Self::History(_)
            | Self::Archive { .. }
            | Self::Web { .. }
            | Self::Changes { .. } => None,
        }
    }

    /// What is in an archive, if this is one.
    pub(crate) const fn archive(&self) -> Option<&Entity<ArchiveView>> {
        match self {
            Self::Archive { view, .. } => Some(view),
            Self::Folder(_)
            | Self::File { .. }
            | Self::Viewer { .. }
            | Self::Player { .. }
            | Self::Terminal(_)
            | Self::Start(_)
            | Self::Visit(_)
            | Self::Repository(_)
            | Self::Insight(_)
            | Self::Usage { .. }
            | Self::History(_)
            | Self::Web { .. }
            | Self::Changes { .. } => None,
        }
    }

    /// The page, if this is one of the web or of this computer.
    pub(crate) const fn web(&self) -> Option<&Entity<WebView>> {
        match self {
            Self::Web { view, .. } => Some(view),
            Self::Folder(_)
            | Self::File { .. }
            | Self::Viewer { .. }
            | Self::Player { .. }
            | Self::Terminal(_)
            | Self::Start(_)
            | Self::Visit(_)
            | Self::Repository(_)
            | Self::Insight(_)
            | Self::Usage { .. }
            | Self::History(_)
            | Self::Archive { .. }
            | Self::Changes { .. } => None,
        }
    }

    /// The talk of somebody else, if this is one.
    pub(crate) const fn visit(&self) -> Option<&Entity<VisitView>> {
        match self {
            Self::Visit(view) => Some(view),
            Self::Folder(_)
            | Self::File { .. }
            | Self::Viewer { .. }
            | Self::Player { .. }
            | Self::Terminal(_)
            | Self::Start(_)
            | Self::Repository(_)
            | Self::Insight(_)
            | Self::Usage { .. }
            | Self::History(_)
            | Self::Archive { .. }
            | Self::Web { .. }
            | Self::Changes { .. } => None,
        }
    }

    /// The disk usage, if this shows it.
    pub(crate) const fn usage(&self) -> Option<&Entity<UsageView>> {
        match self {
            Self::Usage { view, .. } => Some(view),
            Self::Folder(_)
            | Self::File { .. }
            | Self::Viewer { .. }
            | Self::Player { .. }
            | Self::Terminal(_)
            | Self::Start(_)
            | Self::Visit(_)
            | Self::Repository(_)
            | Self::Insight(_)
            | Self::History(_)
            | Self::Archive { .. }
            | Self::Web { .. }
            | Self::Changes { .. } => None,
        }
    }

    /// The terminal, if this is one.
    #[cfg(all(test, unix))]
    pub(crate) const fn shell(&self) -> Option<&Entity<TerminalView>> {
        match self {
            Self::Terminal(view) => Some(view),
            Self::Folder(_)
            | Self::File { .. }
            | Self::Viewer { .. }
            | Self::Player { .. }
            | Self::Start(_)
            | Self::Visit(_)
            | Self::Repository(_)
            | Self::Insight(_)
            | Self::Usage { .. }
            | Self::History(_)
            | Self::Archive { .. }
            | Self::Web { .. }
            | Self::Changes { .. } => None,
        }
    }
}

impl TabView {
    /// The same, but only until the next one takes its place.
    pub(crate) const fn for_now(mut self) -> Self {
        if let Self::File { kept, .. }
        | Self::Viewer { kept, .. }
        | Self::Player { kept, .. }
        | Self::Archive { kept, .. }
        | Self::Web { kept, .. }
        | Self::Changes { kept, .. } = &mut self
        {
            *kept = false;
        }
        self
    }

    /// From now on it stays until it is closed.
    pub(crate) const fn keep(&mut self) {
        if let Self::File { kept, .. }
        | Self::Viewer { kept, .. }
        | Self::Player { kept, .. }
        | Self::Archive { kept, .. }
        | Self::Web { kept, .. }
        | Self::Changes { kept, .. } = self
        {
            *kept = true;
        }
    }
}
