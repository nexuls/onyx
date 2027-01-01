//! [`TabView`]: whatever is in a tab.
//!
//! The `workbench` slice moves tabs around without knowing what they show, and
//! each other slice draws one kind of content without knowing about tabs. This
//! is where the kinds come together.

use gpui_kit::prelude::*;
use gpui_kit::{App, Entity, Window};
use onyx_archive_ui::{ArchiveView, Around};
use onyx_browse::ViewSettings;
use onyx_browse_ui::BrowseView;
use onyx_core::AbsPath;
use onyx_editor_ui::EditorView;
use onyx_git::{CommitId, DiffOf, RepoPath};
use onyx_git_ui::{
    ChangesView, InsightPage, Layout, PathHistory, Repositories, RepositoryPage, Subject,
};
use onyx_player_ui::{PlayerView, Start};
use onyx_preview_ui::ViewerView;
use onyx_terminal::Program;
use onyx_terminal_ui::TerminalView;
use onyx_usage_ui::UsageView;
use onyx_web::Address;
use onyx_web_ui::{Goal, WebView};
use onyx_workbench::TabContent;

mod away;
mod content;
mod drawing;
mod kinds;
mod label;
mod start;
mod subject;

pub(crate) use self::away::player;
pub(crate) use self::label::name as name_of;
use self::start::StartView;
use crate::own_app::View;
use crate::reader::open_text;
use crate::thumbnails;
use crate::visiting::VisitView;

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
    /// A film or a song.
    Player {
        view: Entity<PlayerView>,
        /// As for a text.
        kept: bool,
    },
    /// What is in an archive.
    Archive {
        view: Entity<ArchiveView>,
        /// As for a text.
        kept: bool,
    },
    /// A page of the web, or of this computer.
    Web {
        view: Entity<WebView>,
        /// The folder that the user came from.
        folder: AbsPath,
        /// As for a text.
        kept: bool,
    },
    /// A shell.
    Terminal(Entity<TerminalView>),
    /// Nothing yet, in Geode.
    Start(Entity<StartView>),
    /// The talk of somebody else.
    Visit(Entity<VisitView>),
    /// The changes and the history of a repository.
    Repository(Entity<RepositoryPage>),
    /// Who wrote a repository, in what and when.
    Insight(Entity<InsightPage>),
    /// The drives, and what takes the room on them.
    Usage {
        view: Entity<UsageView>,
        /// The folder that the user came from.
        folder: AbsPath,
    },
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
    /// The folder in which the user works, if it is one.
    pub(crate) around: Option<AbsPath>,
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
            around,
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
            TabContent::Insight(folder) => {
                let (folder, all) = (folder.clone(), repositories.clone());
                Self::Insight(cx.new(|cx| InsightPage::new(folder, all, window, cx)))
            }
            TabContent::Usage(folder) => Self::Usage {
                view: cx.new(|cx| UsageView::new(home, cx)),
                folder: folder.clone(),
            },
            TabContent::File(file) => {
                let file = file.clone();
                Self::File {
                    view: open_text(file, window, cx),
                    kept: true,
                }
            }
            TabContent::Viewed(file) => Self::new_viewer(file.clone(), true, cx),
            // Nobody wants noise from a tab of yesterday.
            TabContent::Played(file) => Self::new_player(file.clone(), true, cx),
            TabContent::Archive(file) => Self::new_archive(file.clone(), true, window, cx),
            TabContent::Page(file) => {
                let goal = Goal::File(file.clone(), around);
                Self::new_web(goal, content.folder(), true, window, cx)
            }
            TabContent::Website { address, folder } => {
                let address = Address::parse_exact(address);
                let goal = address.map_or(Goal::Nothing, Goal::Address);
                Self::new_web(goal, folder.clone(), true, window, cx)
            }
            TabContent::Terminal(folder) => {
                let folder = folder.clone();
                Self::Terminal(cx.new(|cx| TerminalView::new(shell, folder, cx)))
            }
            TabContent::Start(folder) => {
                let folder = folder.clone();
                Self::Start(cx.new(|cx| StartView::new(folder, cx)))
            }
            TabContent::Visit(folder) => {
                let folder = folder.clone();
                Self::Visit(cx.new(|cx| VisitView::new(folder, window, cx)))
            }
            TabContent::Folder(folder) => {
                let folder = folder.clone();
                Self::Folder(cx.new(|cx| BrowseView::new(folder, home, settings, window, cx)))
            }
        }
    }

    /// A file to look at, until the next one takes its place.
    pub(crate) fn passing(
        view: View,
        file: AbsPath,
        around: Option<AbsPath>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        match view {
            View::Picture => Self::new_viewer(file, false, cx),
            View::Film => Self::new_player(file, false, cx),
            View::Archive => Self::new_archive(file, false, window, cx),
            View::Page => {
                let folder = file.parent().unwrap_or_else(|| file.clone());
                Self::new_web(Goal::File(file, around), folder, false, window, cx)
            }
            View::Text => Self::File {
                view: open_text(file, window, cx),
                kept: false,
            },
        }
    }

    pub(crate) fn new_web(
        goal: Goal,
        folder: AbsPath,
        kept: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let view = cx.new(|cx| WebView::new(goal, window, cx));
        Self::Web { view, folder, kept }
    }

    fn new_viewer(file: AbsPath, kept: bool, cx: &mut App) -> Self {
        let pictures = thumbnails::model(cx);
        let view = cx.new(|cx| ViewerView::tab(file, pictures, cx));
        Self::Viewer { view, kept }
    }

    fn new_player(file: AbsPath, kept: bool, cx: &mut App) -> Self {
        let view = cx.new(|cx| PlayerView::new(file, Start::WhenAsked, cx));
        Self::Player { view, kept }
    }

    fn new_archive(file: AbsPath, kept: bool, window: &mut Window, cx: &mut App) -> Self {
        let view = cx.new(|cx| ArchiveView::new(file, Around::Tab, window, cx));
        Self::Archive { view, kept }
    }

    /// Whether something else may take its place. Never if something would be lost.
    pub(crate) fn is_passing(&self, cx: &App) -> bool {
        match self {
            Self::File { view, kept } => !kept && !view.read(cx).is_unsaved(cx),
            Self::Viewer { kept, .. }
            | Self::Player { kept, .. }
            | Self::Archive { kept, .. }
            | Self::Web { kept, .. }
            | Self::Changes { kept, .. } => !kept,
            Self::Folder(_)
            | Self::Terminal(_)
            | Self::Start(_)
            | Self::Visit(_)
            | Self::Repository(_)
            | Self::Insight(_)
            | Self::Usage { .. }
            | Self::History(_) => false,
        }
    }

    /// Whether this is the speaker view of a talk now.
    pub(crate) fn is_presenting(&self, cx: &App) -> bool {
        self.viewer()
            .is_some_and(|viewer| viewer.read(cx).is_presenting(cx))
    }

    /// The folder this is about. Whatever is opened from here starts there.
    pub(crate) fn folder(&self, cx: &App) -> AbsPath {
        self.content(cx).folder()
    }
}
