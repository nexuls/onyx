//! [`RepositoryView`]: the changes of a repository, and its history below them.
//!
//! It fills a tab of the explorer, and in Geode a part of the sidebar. What is chosen
//! in it opens in tabs, so it only tells the app.

use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, SharedString, Subscription, Window,
};
use onyx_core::AbsPath;
use onyx_git::{Area, CommitId, Head, HistoryOf, References, RepoPath};

use crate::file_list::{FileList, FileListEvent};
use crate::folder::Whereabouts;
use crate::history_view::{HistoryEvent, HistoryView};
use crate::{FolderModel, Ground, Repositories};

mod render;
#[cfg(test)]
mod tests;

/// What the user wants to see. The app does it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RepositoryEvent {
    /// Show a commit.
    CommitOpened(CommitId),
    /// Show the current changes, with this file. A folder stands for its files.
    ChangeOpened(Area, RepoPath),
}

/// The changes and the history of a repository.
pub struct RepositoryView {
    folder: AbsPath,
    model: Entity<FolderModel>,
    repositories: Entity<Repositories>,
    files: Entity<FileList>,
    history: Entity<HistoryView>,
    /// What the history on screen was made from.
    read: Option<Origin>,
    _subscriptions: [Subscription; 4],
}

/// If one of these is another one, then so is the history.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Origin {
    root: AbsPath,
    head: Head,
    references: References,
}

impl EventEmitter<RepositoryEvent> for RepositoryView {}

impl Focusable for RepositoryView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.history.focus_handle(cx)
    }
}

impl RepositoryView {
    /// The repository around a folder, if there is one. `ground` is what the view
    /// lies on.
    pub fn new(
        folder: AbsPath,
        repositories: Entity<Repositories>,
        ground: Ground,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let model = cx.new(|cx| FolderModel::new(folder.clone(), repositories.clone(), cx));
        let files = cx.new(|cx| FileList::new(ground, cx));
        let history = cx.new(|cx| HistoryView::new(window, cx).on(ground));
        Self {
            _subscriptions: [
                cx.observe(&model, |view, _, cx| view.follow(cx)),
                cx.observe(&repositories, |_, _, cx| cx.notify()),
                cx.subscribe(&files, |_, _, event, cx| match event {
                    // Looking around in the list opens nothing.
                    FileListEvent::Moved(_) => {}
                    FileListEvent::Pressed((area, path)) | FileListEvent::Entered((area, path)) => {
                        cx.emit(RepositoryEvent::ChangeOpened(*area, path.clone()));
                    }
                }),
                cx.subscribe(&history, |_, _, event, cx| match event {
                    HistoryEvent::Opened(id) => {
                        cx.emit(RepositoryEvent::CommitOpened(id.clone()));
                    }
                }),
            ],
            folder,
            model,
            repositories,
            files,
            history,
            read: None,
        }
    }

    /// The folder it was opened for.
    #[must_use]
    pub const fn folder(&self) -> &AbsPath {
        &self.folder
    }

    /// The top folder of the repository, once it is found.
    #[must_use]
    pub fn root<'a>(&self, cx: &'a App) -> Option<&'a AbsPath> {
        self.model.read(cx).root(cx)
    }

    /// Reads everything again. For when the user asks for it.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.model.update(cx, FolderModel::refresh);
        self.read = None;
        cx.notify();
    }

    /// It comes on screen, or the window to the front.
    pub fn look_again(&self, cx: &mut Context<Self>) {
        self.model.update(cx, FolderModel::look_again);
    }

    /// Whether everything is on screen that will be.
    #[must_use]
    pub fn is_settled(&self, cx: &App) -> bool {
        match self.model.read(cx).whereabouts() {
            Whereabouts::Unknown => false,
            Whereabouts::Nowhere => true,
            Whereabouts::In(_) => self.read.is_some() && self.history.read(cx).is_settled(),
        }
    }

    /// The branch, in the words of the status line.
    fn branch(&self, cx: &App) -> Option<SharedString> {
        let versions = self.model.read(cx).versions(cx)?;
        Some(versions.branch.into())
    }

    fn follow(&self, cx: &mut Context<Self>) {
        if let Whereabouts::In(model) = self.model.read(cx).whereabouts() {
            let state = model.read(cx).state();
            // While it cannot be read, what was known is better than nothing.
            if let Some(changed) = state.map(|state| state.status.changed()) {
                self.files.update(cx, |files, cx| files.set(&changed, cx));
            }
        }
        cx.notify();
    }

    /// Reads the history if it is another one by now. A view that is not on screen
    /// waits, since there can be very many commits.
    fn catch_up(&mut self, cx: &mut Context<Self>) {
        let Whereabouts::In(model) = self.model.read(cx).whereabouts() else {
            return;
        };
        let model = model.read(cx);
        let Some(state) = model.state() else {
            return;
        };
        let origin = Origin {
            root: model.repository().root().clone(),
            head: state.status.head.clone(),
            references: state.references.clone(),
        };
        if self.read.as_ref() == Some(&origin) {
            return;
        }
        self.read = Some(origin);
        let repository = model.repository().clone();
        self.history.update(cx, |history, cx| {
            let of = history.of().cloned().unwrap_or(HistoryOf::AllBranches);
            history.open(repository, of, cx);
        });
    }
}
