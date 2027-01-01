//! What a tab is about: to remember it, and to say it in the strip.

use gpui_kit::{App, Entity};
use onyx_core::AbsPath;
use onyx_git::DiffOf;
use onyx_git_ui::{InsightPage, RepositoryPage, Subject};
use onyx_web::Address;
use onyx_workbench::TabContent;
use onyx_workbench_ui::{TabLabel, TabState};

use super::{TabView, label};

impl TabView {
    /// What to remember, to open the same again.
    pub(crate) fn content(&self, cx: &App) -> TabContent {
        match self {
            Self::Folder(view) => TabContent::Folder(view.read(cx).folder().clone()),
            Self::File { view, .. } => TabContent::File(view.read(cx).path().clone()),
            Self::Viewer { view, .. } => TabContent::Viewed(view.read(cx).path().clone()),
            Self::Player { view, .. } => TabContent::Played(view.read(cx).path().clone()),
            Self::Archive { view, .. } => TabContent::Archive(view.read(cx).path().clone()),
            Self::Web { view, folder, .. } => {
                let view = view.read(cx);
                match (view.file(), view.address()) {
                    (Some(file), _) => TabContent::Page(file),
                    (None, Some(Address::Web(address))) => TabContent::Website {
                        address,
                        folder: folder.clone(),
                    },
                    (None, Some(Address::File(_)) | None) => TabContent::Website {
                        address: String::new(),
                        folder: folder.clone(),
                    },
                }
            }
            Self::Terminal(view) => TabContent::Terminal(view.read(cx).folder().clone()),
            Self::Start(view) => TabContent::Start(view.read(cx).folder().clone()),
            Self::Visit(view) => TabContent::Visit(view.read(cx).folder().clone()),
            Self::Repository(view) => TabContent::Repository(repository_of(view, cx).clone()),
            Self::Insight(view) => TabContent::Insight(insight_of(view, cx).clone()),
            Self::Usage { folder, .. } => TabContent::Usage(folder.clone()),
            Self::History(view) => match view.read(cx).subject().clone() {
                Subject::File(file) => TabContent::FileHistory(file),
                Subject::Folder(folder) => TabContent::FolderHistory(folder),
            },
            Self::Changes { view, .. } => {
                let view = view.read(cx);
                let repository = view.root().clone();
                match view.of() {
                    DiffOf::Current => match view.only() {
                        Some(path) => TabContent::Change {
                            file: path.in_folder(&repository),
                            repository,
                        },
                        None => TabContent::Changes(repository),
                    },
                    DiffOf::Commit(id) => TabContent::Commit {
                        repository,
                        id: id.as_str().to_owned(),
                    },
                }
            }
        }
    }

    /// The same for the next start and for opening a tab again. A copy of a file in an
    /// archive is gone by then.
    pub(crate) fn lasting_content(&self, cx: &App) -> TabContent {
        let content = self.content(cx);
        if let TabContent::File(file)
        | TabContent::Viewed(file)
        | TabContent::Played(file)
        | TabContent::Page(file)
        | TabContent::Archive(file) = &content
            && onyx_archive::is_copy(file)
        {
            return TabContent::Visit(file.clone());
        }
        content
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
            Self::Viewer { view, .. } if view.read(cx).is_presenting(cx) => {
                label::of_talk(view.read(cx).path())
            }
            Self::Viewer { view, kept } => {
                let view = view.read(cx);
                label::of_viewed(view.path(), view.category(), passing(*kept))
            }
            Self::Player { view, kept } => {
                let view = view.read(cx);
                label::of_film(view.path(), view.is_song(), passing(*kept))
            }
            Self::Archive { view, kept } => label::of_archive(view.read(cx).path(), passing(*kept)),
            Self::Web { view, kept, .. } => label::of_page(view.read(cx).title(), passing(*kept)),
            Self::Terminal(view) => {
                let view = view.read(cx);
                label::of_terminal(view.folder(), home, view.running())
            }
            Self::Start(_) => label::of_start(),
            Self::Visit(view) => label::of_visit(view.read(cx).title()),
            Self::Repository(view) => label::of_repository(repository_of(view, cx)),
            Self::Insight(view) => label::of_insight(insight_of(view, cx)),
            Self::Usage { view, .. } => label::of_usage(view.read(cx).title()),
            Self::History(view) => label::of_history(view.read(cx).subject().path()),
            Self::Changes { view, kept } => {
                let view = view.read(cx);
                label::of_changes(view.title(), view.of(), passing(*kept))
            }
        }
    }
}

const fn passing(kept: bool) -> TabState {
    if kept {
        TabState::Idle
    } else {
        TabState::Passing
    }
}

/// Its top folder. Until that is found, and where there is none, the folder it was
/// opened for.
fn repository_of<'a>(view: &Entity<RepositoryPage>, cx: &'a App) -> &'a AbsPath {
    let view = view.read(cx);
    view.root(cx).unwrap_or_else(|| view.folder(cx))
}

/// The same for an insight.
fn insight_of<'a>(view: &Entity<InsightPage>, cx: &'a App) -> &'a AbsPath {
    let view = view.read(cx);
    view.root(cx).unwrap_or_else(|| view.folder())
}
