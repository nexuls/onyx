//! [`RepositoryView`]: the changes of a repository with the next commit, or its history.
//!
//! Only one of the two is on screen. It stands in the sidebar of Geode, and at the left of
//! a [`RepositoryPage`](crate::RepositoryPage). What is chosen in it is shown elsewhere, so
//! it only tells.

use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Window};
use onyx_core::AbsPath;
use onyx_git::{Area, CommitId, Head, HistoryOf, References, RepoPath};

use self::over::Over;
use crate::commit_box::CommitBox;
use crate::diff_view::FileKey;
use crate::file_list::{FileList, FileListEvent, Purpose};
use crate::folder::Whereabouts;
use crate::history_view::{HistoryEvent, HistoryView};
use crate::{Choice, FolderModel, Ground, Repositories};

mod over;
mod render;
#[cfg(test)]
mod tests;
mod unfinished;

/// What the user has chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RepositoryEvent {
    /// A commit.
    Commit(CommitId, Choice),
    /// A file among the current changes. A folder stands for its files.
    Change(Area, RepoPath, Choice),
    /// Not something to look at: they go on in a terminal.
    TerminalWanted,
}

/// What of a repository is on screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Part {
    /// What is not committed.
    #[default]
    Changes,
    /// The commits.
    History,
}

/// The changes or the history of a repository.
pub struct RepositoryView {
    part: Part,
    folder: AbsPath,
    repositories: Entity<Repositories>,
    model: Entity<FolderModel>,
    files: Entity<FileList>,
    commit: Entity<CommitBox>,
    history: Entity<HistoryView>,
    /// Covers the part for a moment.
    over: Option<Over>,
    ground: Ground,
    focus: FocusHandle,
    /// What the history on screen was made from.
    read: Option<Origin>,
    _subscriptions: [Subscription; 3],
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
        if let Some(over) = &self.over {
            return over.focus_handle(cx);
        }
        match self.part {
            // Without files, their list is not there to take the keys.
            Part::Changes if self.files.read(cx).is_empty() => self.focus.clone(),
            Part::Changes => self.files.focus_handle(cx),
            Part::History => self.history.focus_handle(cx),
        }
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
        let files = cx.new(|cx| FileList::new(ground, Purpose::Stage, cx));
        let commit = cx.new(|cx| CommitBox::new(repositories.clone(), ground, window, cx));
        let history = cx.new(|cx| HistoryView::new(window, cx).on(ground));
        Self {
            _subscriptions: [
                cx.observe_in(&model, window, |view, _, window, cx| {
                    view.follow(window, cx);
                }),
                cx.subscribe(&files, |view, _, event, cx| match event {
                    FileListEvent::Chosen((area, path), choice) => {
                        cx.emit(RepositoryEvent::Change(*area, path.clone(), *choice));
                    }
                    FileListEvent::StagingWanted(area, path) => {
                        view.stage(*area, path.as_ref(), cx);
                    }
                    FileListEvent::DiscardWanted(path) => view.discard(path.as_ref(), cx),
                }),
                cx.subscribe(&history, |_, _, HistoryEvent(id, choice), cx| {
                    cx.emit(RepositoryEvent::Commit(id.clone(), *choice));
                }),
            ],
            part: Part::default(),
            folder,
            repositories,
            model,
            files,
            commit,
            history,
            over: None,
            ground,
            focus: cx.focus_handle(),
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

    /// What is on screen of it.
    #[must_use]
    pub const fn part(&self) -> Part {
        self.part
    }

    /// Brings the changes or the history on screen.
    pub fn show(&mut self, part: Part, cx: &mut Context<Self>) {
        if self.part != part || self.over.is_some() {
            self.part = part;
            self.over = None;
            cx.notify();
        }
    }

    pub(crate) const fn history(&self) -> &Entity<HistoryView> {
        &self.history
    }

    /// Marks the file that is shown elsewhere.
    pub(crate) fn mark(&self, file: Option<FileKey>, cx: &mut Context<Self>) {
        self.files.update(cx, |files, cx| files.choose(file, cx));
    }

    fn stage(&self, area: Area, path: Option<&RepoPath>, cx: &mut Context<Self>) {
        let Whereabouts::In(model) = self.model.read(cx).whereabouts() else {
            return;
        };
        model.update(cx, |model, cx| model.stage(area, path, cx));
    }

    fn discard(&self, path: Option<&RepoPath>, cx: &mut Context<Self>) {
        let Whereabouts::In(model) = self.model.read(cx).whereabouts() else {
            return;
        };
        let state = model.read(cx).state();
        if let Some(files) = state.and_then(|state| state.status.discarding(path)) {
            self.repositories.update(cx, |repositories, cx| {
                repositories.discard(&model, files, cx);
            });
        }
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
            Whereabouts::In(_) if let Some(over) = &self.over => over.is_settled(cx),
            Whereabouts::In(model) => match self.part {
                Part::Changes => model.read(cx).state().is_some(),
                Part::History => self.read.is_some() && self.history.read(cx).is_settled(),
            },
        }
    }

    fn follow(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Whereabouts::In(model) = self.model.read(cx).whereabouts() {
            let state = model.read(cx).state();
            // While it cannot be read, what was known is better than nothing.
            if let Some(changed) = state.map(|state| state.status.changed()) {
                self.files.update(cx, |files, cx| files.set(&changed, cx));
            }
            self.commit
                .update(cx, |commit, cx| commit.set_model(model, window, cx));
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
