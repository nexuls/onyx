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
use onyx_git::{CommitId, DiffOf, RepoPath};
use onyx_git_ui::{ChangesView, Layout, PathHistory, Repositories, RepositoryPage, Subject};
use onyx_preview_ui::ViewerView;
use onyx_terminal::Program;
use onyx_terminal_ui::TerminalView;
use onyx_workbench::TabContent;

mod content;
mod label;
mod start;

pub(crate) use self::label::name as name_of;
use self::start::StartView;
use crate::own_app::View;
use crate::thumbnails;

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
    /// A file that is only looked at.
    Viewer {
        view: Entity<ViewerView>,
        /// As for a text.
        kept: bool,
    },
    /// A shell.
    Terminal(Entity<TerminalView>),
    /// Nothing yet, in Geode.
    Start(Entity<StartView>),
    /// The changes and the history of a repository.
    Repository(Entity<RepositoryPage>),
    /// The commits that changed a file or folder.
    History(Entity<PathHistory>),
    /// A commit, or what is not committed.
    Changes {
        view: Entity<ChangesView>,
        /// As for a file.
        kept: bool,
    },
}

/// What views need to know besides their content.
pub(crate) struct Surroundings {
    pub(crate) home: Option<AbsPath>,
    /// How a folder looks.
    pub(crate) settings: ViewSettings,
    /// What runs in a terminal.
    pub(crate) shell: Program,
    pub(crate) repositories: Entity<Repositories>,
    /// How the files of a diff are laid out.
    pub(crate) layout: Layout,
}

impl TabView {
    /// Makes the view for something.
    pub(crate) fn new(
        content: &TabContent,
        surroundings: Surroundings,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let Surroundings {
            home,
            settings,
            shell,
            repositories,
            layout,
        } = surroundings;
        let changes = |root: &AbsPath, of, layout, window: &mut Window, cx: &mut App| {
            let (root, all) = (root.clone(), repositories.clone());
            Self::Changes {
                view: cx.new(|cx| ChangesView::new(root, of, layout, all, window, cx)),
                kept: true,
            }
        };
        let page = |folder: &AbsPath, window: &mut Window, cx: &mut App| {
            let (folder, all) = (folder.clone(), repositories.clone());
            Self::Repository(cx.new(|cx| RepositoryPage::new(folder, all, window, cx)))
        };
        let history = |subject, window: &mut Window, cx: &mut App| {
            let all = repositories.clone();
            Self::History(cx.new(|cx| PathHistory::new(subject, all, window, cx)))
        };
        match content {
            TabContent::FileHistory(file) => history(Subject::File(file.clone()), window, cx),
            TabContent::FolderHistory(folder) => {
                history(Subject::Folder(folder.clone()), window, cx)
            }
            TabContent::Changes(root) => changes(root, DiffOf::Current, layout, window, cx),
            TabContent::Change { repository, file } => {
                // Somebody has changed the session file if it is somewhere else.
                let only = RepoPath::below(repository, file).map(Layout::Only);
                let layout = only.unwrap_or(layout);
                changes(repository, DiffOf::Current, layout, window, cx)
            }
            TabContent::Commit { repository, id } => match CommitId::parse(id) {
                Ok(id) => changes(repository, DiffOf::Commit(id), layout, window, cx),
                // The same. The commit can be found again where all of them are.
                Err(error) => {
                    log::warn!("a tab has no commit: {error}");
                    page(repository, window, cx)
                }
            },
            TabContent::Repository(folder) => page(folder, window, cx),
            TabContent::File(file) => {
                let file = file.clone();
                Self::File {
                    view: cx.new(|cx| EditorView::new(file, window, cx)),
                    kept: true,
                }
            }
            TabContent::Viewed(file) => Self::new_viewer(file.clone(), true, cx),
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
            Self::File { .. }
            | Self::Viewer { .. }
            | Self::Terminal(_)
            | Self::Start(_)
            | Self::Repository(_)
            | Self::History(_)
            | Self::Changes { .. } => None,
        }
    }

    /// The editor, if this is one.
    pub(crate) const fn editor(&self) -> Option<&Entity<EditorView>> {
        match self {
            Self::File { view, .. } => Some(view),
            Self::Folder(_)
            | Self::Viewer { .. }
            | Self::Terminal(_)
            | Self::Start(_)
            | Self::Repository(_)
            | Self::History(_)
            | Self::Changes { .. } => None,
        }
    }

    /// The viewer, if this is one.
    pub(crate) const fn viewer(&self) -> Option<&Entity<ViewerView>> {
        match self {
            Self::Viewer { view, .. } => Some(view),
            Self::Folder(_)
            | Self::File { .. }
            | Self::Terminal(_)
            | Self::Start(_)
            | Self::Repository(_)
            | Self::History(_)
            | Self::Changes { .. } => None,
        }
    }

    /// A file to look at, until the next one takes its place.
    pub(crate) fn passing(view: View, file: AbsPath, window: &mut Window, cx: &mut App) -> Self {
        match view {
            View::Picture => Self::new_viewer(file, false, cx),
            View::Text => Self::File {
                view: cx.new(|cx| EditorView::new(file, window, cx)),
                kept: false,
            },
        }
    }

    fn new_viewer(file: AbsPath, kept: bool, cx: &mut App) -> Self {
        let pictures = thumbnails::model(cx);
        let view = cx.new(|cx| ViewerView::tab(file, pictures, cx));
        Self::Viewer { view, kept }
    }

    /// Whether something else may take its place. Never if something would be lost.
    pub(crate) fn is_passing(&self, cx: &App) -> bool {
        match self {
            Self::File { view, kept } => !kept && !view.read(cx).is_unsaved(cx),
            Self::Viewer { kept, .. } | Self::Changes { kept, .. } => !kept,
            Self::Folder(_)
            | Self::Terminal(_)
            | Self::Start(_)
            | Self::Repository(_)
            | Self::History(_) => false,
        }
    }

    /// The same, but only until the next one takes its place.
    pub(crate) const fn for_now(mut self) -> Self {
        if let Self::File { kept, .. } | Self::Viewer { kept, .. } | Self::Changes { kept, .. } =
            &mut self
        {
            *kept = false;
        }
        self
    }

    /// From now on it stays until it is closed.
    pub(crate) const fn keep(&mut self) {
        if let Self::File { kept, .. } | Self::Viewer { kept, .. } | Self::Changes { kept, .. } =
            self
        {
            *kept = true;
        }
    }

    /// The terminal, if this is one.
    #[cfg(test)]
    pub(crate) const fn shell(&self) -> Option<&Entity<TerminalView>> {
        match self {
            Self::Terminal(view) => Some(view),
            Self::Folder(_)
            | Self::File { .. }
            | Self::Viewer { .. }
            | Self::Start(_)
            | Self::Repository(_)
            | Self::History(_)
            | Self::Changes { .. } => None,
        }
    }

    /// The folder this is about. Whatever is opened from here starts there.
    pub(crate) fn folder(&self, cx: &App) -> AbsPath {
        self.content(cx).folder()
    }
}

impl Focusable for TabView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self {
            Self::Folder(view) => view.focus_handle(cx),
            Self::File { view, .. } => view.focus_handle(cx),
            Self::Viewer { view, .. } => view.focus_handle(cx),
            Self::Terminal(view) => view.focus_handle(cx),
            Self::Start(view) => view.focus_handle(cx),
            Self::Repository(view) => view.focus_handle(cx),
            Self::History(view) => view.focus_handle(cx),
            Self::Changes { view, .. } => view.focus_handle(cx),
        }
    }
}

impl Render for TabView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        match self {
            Self::Folder(view) => view.clone().into_any_element(),
            Self::File { view, .. } => view.clone().into_any_element(),
            Self::Viewer { view, .. } => view.clone().into_any_element(),
            Self::Terminal(view) => view.clone().into_any_element(),
            Self::Start(view) => view.clone().into_any_element(),
            Self::Repository(view) => view.clone().into_any_element(),
            Self::History(view) => view.clone().into_any_element(),
            Self::Changes { view, .. } => view.clone().into_any_element(),
        }
    }
}
