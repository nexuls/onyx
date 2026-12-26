//! [`ChangesView`]: a page about one commit, or about everything that is not
//! committed.
//!
//! It is the content of a tab, or stands beside the list of a repository. All files stand
//! below each other, or only one is shown, with or without a list of them.

use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, Pixels, SharedString, Subscription,
    Task, Window,
};
use onyx_core::AbsPath;
use onyx_git::{Action, Area, CommitId, Details, DiffOf, RepoPath};

use crate::diff_view::{Arrangement, DiffEvent, DiffView, FileKey};
use crate::file_list::{FileList, FileListEvent, Purpose};
use crate::repository_model::RepositoryModel;
use crate::{Choice, FolderModel, Ground, Repositories, words};

mod heading;
mod reading;
mod render;
#[cfg(test)]
mod tests;

/// What the user wants. The app does it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChangesEvent {
    /// The page has another title now.
    TitleChanged,
    /// Open a file to work with it.
    FileWanted(AbsPath),
    /// Another file is on screen, if there is one at a time.
    FileShown(Option<FileKey>),
}

/// How a page shows its files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Layout {
    /// All below each other.
    Below,
    /// One at a time, beside a list of them.
    List,
    /// One at a time, which something else chooses with [`ChangesView::show_file`].
    Chosen,
    /// Only this one, or those in this folder.
    Only(RepoPath),
}

/// A page about a commit or the current changes.
pub struct ChangesView {
    /// Where the repository was when the page was opened.
    root: AbsPath,
    of: DiffOf,
    layout: Layout,
    folder: Entity<FolderModel>,
    repositories: Entity<Repositories>,
    source: Option<Source>,
    details: Option<Details>,
    diff: Entity<DiffView>,
    list: Option<List>,
    /// Something changed since it was read last. It is read again when the page is on
    /// screen, since nobody sees the others.
    outdated: bool,
    reading: Option<Task<()>>,
    _subscriptions: [Subscription; 3],
}

/// The repository, once it is found.
struct Source {
    model: Entity<RepositoryModel>,
    _changes: Subscription,
}

/// The files beside the diff.
struct List {
    files: Entity<FileList>,
    width: Pixels,
    _events: Subscription,
}

impl EventEmitter<ChangesEvent> for ChangesView {}

impl Focusable for ChangesView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.list {
            Some(list) => list.files.focus_handle(cx),
            None => self.diff.focus_handle(cx),
        }
    }
}

impl ChangesView {
    /// A page about a change in the repository with this top folder.
    pub fn new(
        root: AbsPath,
        of: DiffOf,
        layout: Layout,
        repositories: Entity<Repositories>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let looks = repositories.read(cx).looks();
        let folder = cx.new(|cx| FolderModel::new(root.clone(), repositories.clone(), cx));
        let arrangement = match layout {
            Layout::Below | Layout::Only(_) => Arrangement::Below,
            Layout::List | Layout::Chosen => Arrangement::Beside,
        };
        let diff = cx.new(|cx| DiffView::new(looks.columns, arrangement, cx));
        let list = match layout {
            Layout::Below | Layout::Chosen | Layout::Only(_) => None,
            Layout::List => {
                let files = cx.new(|cx| FileList::new(Ground::Sheet, Purpose::Look, cx));
                Some(List {
                    _events: cx.subscribe_in(&files, window, Self::on_list_event),
                    files,
                    width: render::USUAL,
                })
            }
        };
        Self {
            _subscriptions: [
                cx.observe(&folder, |view, _, cx| view.find_source(cx)),
                cx.observe(&repositories, |view, repositories, cx| {
                    let columns = repositories.read(cx).looks().columns;
                    view.diff
                        .update(cx, |diff, cx| diff.set_columns(columns, cx));
                    cx.notify();
                }),
                cx.subscribe(&diff, |view, _, event, cx| view.on_diff_event(event, cx)),
            ],
            root,
            of,
            layout,
            folder,
            repositories,
            source: None,
            details: None,
            diff,
            list,
            outdated: false,
            reading: None,
        }
    }

    /// The top folder of its repository.
    #[must_use]
    pub const fn root(&self) -> &AbsPath {
        &self.root
    }

    /// What it is about.
    #[must_use]
    pub const fn of(&self) -> &DiffOf {
        &self.of
    }

    /// The only file that it shows, or a folder.
    #[must_use]
    pub const fn only(&self) -> Option<&RepoPath> {
        match &self.layout {
            Layout::Only(path) => Some(path),
            Layout::Below | Layout::List | Layout::Chosen => None,
        }
    }

    /// Goes on to another commit. The one on screen stays until that is read.
    pub(crate) fn show_commit(&mut self, id: CommitId, cx: &mut Context<Self>) {
        let of = DiffOf::Commit(id);
        if self.of != of {
            self.of = of;
            self.reading = None;
            self.outdated = self.source.is_some();
            self.diff.update(cx, |diff, _| diff.begin_anew());
            cx.notify();
        }
    }

    /// The next commit that is read begins at this file.
    pub(crate) fn begin_at(&self, file: FileKey, cx: &mut Context<Self>) {
        self.diff.update(cx, |diff, _| diff.begin_at(file));
    }

    /// A few words for its tab. A commit has only its number until it is read.
    #[must_use]
    pub fn title(&self) -> SharedString {
        match (&self.of, &self.details) {
            (DiffOf::Current, _) => match &self.layout {
                Layout::Only(path) => words::folder_and_name(path).1.into(),
                Layout::Below | Layout::List | Layout::Chosen => "Changes".into(),
            },
            (DiffOf::Commit(id), None) => id.short().to_owned().into(),
            (DiffOf::Commit(id), Some(details)) => {
                format!("{} {}", id.short(), details.commit.subject).into()
            }
        }
    }

    /// Goes to a file, now or as soon as it is read. A folder stands for its files.
    pub fn show_file(&self, area: Area, path: RepoPath, cx: &mut Context<Self>) {
        self.diff
            .update(cx, |diff, cx| diff.show_file(&(area, path), cx));
    }

    /// Reads everything again. For when the user asks for it.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.folder.update(cx, FolderModel::refresh);
        self.outdated = self.source.is_some();
        cx.notify();
    }

    /// The page comes on screen, or the window to the front.
    pub fn look_again(&self, cx: &mut Context<Self>) {
        self.folder.update(cx, FolderModel::look_again);
    }

    /// Whether everything is on screen that will be.
    #[must_use]
    pub fn is_settled(&self, cx: &App) -> bool {
        !self.outdated && self.reading.is_none() && self.diff.read(cx).is_settled()
    }

    fn on_diff_event(&mut self, event: &DiffEvent, cx: &mut Context<Self>) {
        match event {
            DiffEvent::Shown | DiffEvent::FileShown => {
                let file = self.diff.read(cx).file_on_screen();
                cx.emit(ChangesEvent::FileShown(file));
                if let Some(list) = &self.list {
                    let diff = self.diff.read(cx);
                    let (files, chosen) = (diff.changed().to_vec(), diff.file_on_screen());
                    list.files.update(cx, |list, cx| {
                        list.set(&files, cx);
                        list.choose(chosen, cx);
                    });
                }
                cx.notify();
            }
            DiffEvent::FileWanted(path) => {
                let file = path.in_folder(&self.root);
                cx.emit(ChangesEvent::FileWanted(file));
            }
            DiffEvent::LinesWanted(lines) => {
                let action = Action::Lines(lines.clone());
                self.with_model(cx, |model, cx| model.act(action, cx));
            }
            DiffEvent::StagingWanted(area, path) => {
                self.with_model(cx, |model, cx| model.stage(*area, Some(path), cx));
            }
        }
    }

    fn with_model(
        &self,
        cx: &mut Context<Self>,
        act: impl FnOnce(&mut RepositoryModel, &mut Context<RepositoryModel>),
    ) {
        if let Some(source) = &self.source {
            source.model.update(cx, act);
        }
    }

    fn on_list_event(
        &mut self,
        _: &Entity<FileList>,
        event: &FileListEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            FileListEvent::Chosen(file, Choice::Moved | Choice::Pressed) => {
                self.diff.update(cx, |diff, cx| diff.show_file(file, cx));
            }
            FileListEvent::Chosen(file, Choice::Opened) => {
                self.diff.update(cx, |diff, cx| diff.show_file(file, cx));
                window.focus(&self.diff.focus_handle(cx), cx);
            }
            // This list is not for that.
            FileListEvent::StagingWanted(..) | FileListEvent::DiscardWanted(_) => {}
        }
    }
}
