//! [`ChangesView`]: a page about one commit, or about everything that is not
//! committed.
//!
//! It is the content of a tab. In the explorer all files stand below each other. In
//! Geode a list of them stands beside the diff of the chosen one.

use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, Pixels, SharedString, Subscription,
    Task, Window,
};
use onyx_core::AbsPath;
use onyx_git::{Area, Compared, Comparison, Details, DiffOf, GitError, RepoPath};

use crate::diff_view::{Arrangement, DiffEvent, DiffView};
use crate::file_list::{FileList, FileListEvent};
use crate::folder::Whereabouts;
use crate::repositories::{RepositoryModel, WasRead};
use crate::{FolderModel, Ground, Repositories, words};

mod heading;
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
}

/// A page about a commit or the current changes.
pub struct ChangesView {
    /// Where the repository was when the page was opened.
    root: AbsPath,
    of: DiffOf,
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
        arrangement: Arrangement,
        repositories: Entity<Repositories>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let looks = repositories.read(cx).looks();
        let folder = cx.new(|cx| FolderModel::new(root.clone(), repositories.clone(), cx));
        let diff = cx.new(|cx| DiffView::new(looks.columns, arrangement, cx));
        let list = match arrangement {
            Arrangement::Below => None,
            Arrangement::Beside => {
                let files = cx.new(|cx| FileList::new(Ground::Sheet, cx));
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

    /// A few words for its tab. A commit has only its number until it is read.
    #[must_use]
    pub fn title(&self) -> SharedString {
        match (&self.of, &self.details) {
            (DiffOf::Current, _) => "Changes".into(),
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

    fn find_source(&mut self, cx: &mut Context<Self>) {
        match self.folder.read(cx).whereabouts() {
            Whereabouts::Unknown => {}
            Whereabouts::Nowhere => {
                self.source = None;
                self.fail("There is no repository in this folder any more.", cx);
            }
            Whereabouts::In(model) => {
                let known = self.source.as_ref();
                if known.is_some_and(|known| known.model == model) {
                    return;
                }
                let changes = cx.subscribe(&model, |view, _, _: &WasRead, cx| {
                    // Nothing can change a commit.
                    if view.of == DiffOf::Current {
                        view.outdated = true;
                        cx.notify();
                    }
                });
                self.source = Some(Source {
                    model,
                    _changes: changes,
                });
                self.outdated = true;
                cx.notify();
            }
        }
    }

    /// Reads the diff if it is another one by now. A page that is not on screen waits.
    fn catch_up(&mut self, cx: &mut Context<Self>) {
        // One that is on its way goes first, or changes without an end would never
        // let one arrive.
        if !self.outdated || self.reading.is_some() {
            return;
        }
        let Some(source) = &self.source else {
            return;
        };
        self.outdated = false;
        let repository = source.model.read(cx).repository().clone();
        let (sender, answer) = async_channel::bounded(1);
        let comparison = Comparison::start(repository, self.of.clone(), move |compared| {
            // Fails when nobody waits any more.
            let _ = sender.send_blocking(compared);
        });
        self.reading = Some(cx.spawn(async move |view, cx| {
            let answer = answer.recv().await;
            drop(comparison);
            // Fails when the view is gone.
            let _ = view.update(cx, |view, cx| {
                view.reading = None;
                view.take(answer.unwrap_or(Err(GitError::Cancelled)), cx);
            });
        }));
    }

    fn take(&mut self, answer: Result<Option<Compared>, GitError>, cx: &mut Context<Self>) {
        match answer {
            Ok(Some(compared)) => {
                self.details = compared.details;
                self.diff
                    .update(cx, |diff, cx| diff.show(compared.diff, cx));
                cx.emit(ChangesEvent::TitleChanged);
            }
            Ok(None) => self.fail("This commit does not exist any more.", cx),
            Err(error) => {
                log::warn!("could not read a diff: {error}");
                self.fail(words::failure(&error), cx);
            }
        }
        cx.notify();
    }

    fn fail(&mut self, words: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.outdated = false;
        self.reading = None;
        self.diff.update(cx, |diff, cx| diff.fail(words, cx));
        cx.notify();
    }

    fn on_diff_event(&mut self, event: &DiffEvent, cx: &mut Context<Self>) {
        match event {
            DiffEvent::Shown | DiffEvent::FileShown => {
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
            FileListEvent::Moved(file) | FileListEvent::Pressed(file) => {
                self.diff.update(cx, |diff, cx| diff.show_file(file, cx));
            }
            FileListEvent::Entered(file) => {
                self.diff.update(cx, |diff, cx| diff.show_file(file, cx));
                window.focus(&self.diff.focus_handle(cx), cx);
            }
        }
    }
}
