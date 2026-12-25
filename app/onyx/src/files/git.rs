//! Opens what the `git` slice shows: repositories, commits and changes.
//!
//! Each of them has at most one tab. Opening it again shows that one.

use gpui_kit::{App, Context, Entity, Window};
use onyx_core::AbsPath;
use onyx_git::{Area, CommitId, RepoPath};
use onyx_git_ui::{Arrangement, ChangesEvent, ChangesView, RepositoryEvent, RepositoryView};
use onyx_workbench::TabContent;

use super::{Files, Place};
use crate::tab::TabView;

impl Files {
    /// How the files of a diff are laid out here.
    pub(super) const fn arrangement(place: &Place) -> Arrangement {
        match place {
            Place::Explorer => Arrangement::Below,
            Place::Geode(_) => Arrangement::Beside,
        }
    }

    /// Shows the repository around the folder of the current tab.
    pub(crate) fn open_repository(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let links = self.links.get(&self.current(cx).entity_id());
        let versions = links.and_then(|links| links.versions.as_ref());
        let root = versions.and_then(|versions| versions.root(cx));
        // Without one, the tab says that there is none.
        let folder = root.unwrap_or_else(|| self.folder(cx));
        self.show_only_once(&TabContent::Repository(folder), window, cx);
    }

    /// Shows what a commit changed.
    pub(crate) fn open_commit(
        &mut self,
        repository: AbsPath,
        id: &CommitId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = id.as_str().to_owned();
        self.show_only_once(&TabContent::Commit { repository, id }, window, cx);
    }

    /// Shows the current changes, and among them this file.
    pub(crate) fn open_changes(
        &mut self,
        repository: AbsPath,
        area: Area,
        path: RepoPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab = self.show_only_once(&TabContent::Changes(repository), window, cx);
        if let TabView::Changes(view) = tab.read(cx) {
            let view = view.clone();
            view.update(cx, |view, cx| view.show_file(area, path, cx));
        }
    }

    fn show_only_once(
        &mut self,
        content: &TabContent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TabView> {
        let mut tabs = self.tabs(cx).into_iter();
        let open = tabs.find(|tab| tab.read(cx).content(cx) == *content);
        if let Some(tab) = open {
            self.show(&tab, window, cx);
            return tab;
        }
        self.open_in_front(content, window, cx);
        self.current(cx).clone()
    }

    /// Does what the user wants in a repository, in a tab or in the sidebar.
    pub(crate) fn follow_repository(
        &mut self,
        view: &Entity<RepositoryView>,
        event: &RepositoryEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = view.read(cx).root(cx).cloned() else {
            return;
        };
        match event {
            RepositoryEvent::CommitOpened(id) => self.open_commit(root, id, window, cx),
            RepositoryEvent::ChangeOpened(area, path) => {
                self.open_changes(root, *area, path.clone(), window, cx);
            }
        }
    }

    pub(super) fn on_changes_event(
        &mut self,
        _: &Entity<ChangesView>,
        event: &ChangesEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            ChangesEvent::TitleChanged => self.workspace.update(cx, |_, cx| cx.notify()),
            // It says itself if a file is gone, or no text.
            ChangesEvent::FileWanted(file) => self.edit(file.clone(), window, cx),
        }
    }
}

/// Looks for a repository that was made or changed unnoticed.
pub(super) fn look_again(tab: &Entity<TabView>, cx: &mut App) {
    match tab.read(cx) {
        TabView::Repository(view) => {
            let view = view.clone();
            view.update(cx, |view, cx| view.look_again(cx));
        }
        TabView::Changes(view) => {
            let view = view.clone();
            view.update(cx, |view, cx| view.look_again(cx));
        }
        TabView::Folder(_) | TabView::File { .. } | TabView::Terminal(_) | TabView::Start(_) => {}
    }
}
