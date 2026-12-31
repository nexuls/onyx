//! Opens what the `git` slice shows: repositories, commits and changes.
//!
//! Each of them has at most one tab. Opening it again shows that one.

use gpui_kit::{App, AppContext as _, Context, Entity, Window};
use onyx_core::AbsPath;
use onyx_git_ui::{
    ChangesEvent, ChangesView, Choice, InsightEvent, InsightPage, Layout, PathHistory,
    RepositoryEvent, RepositoryPage, Subject,
};
use onyx_workbench::TabContent;

use super::{Files, Place};
use crate::tab::TabView;

impl Files {
    /// How the files of a diff are laid out here.
    pub(super) const fn layout(place: &Place) -> Layout {
        match place {
            Place::Explorer => Layout::Below,
            Place::Geode(_) => Layout::List,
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

    /// Shows who wrote the repository around a folder, in what and when.
    pub(crate) fn open_insight(
        &mut self,
        folder: &AbsPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let links = self.links.get(&self.current(cx).entity_id());
        let versions = links.and_then(|links| links.versions.as_ref());
        let root = versions.and_then(|versions| versions.root(cx));
        if let Some(root) = root.filter(|_| self.folder(cx) == *folder) {
            self.show_insight(root, window, cx);
            return;
        }
        // The folder can lie deep in the repository, or have one of its own. Only its top
        // folder says whether there is a tab already.
        let folder = folder.clone();
        let look = cx.background_spawn(async move { top_folder(folder) });
        cx.spawn_in(window, async move |files, cx| {
            let folder = look.await;
            // Fails only while the window closes.
            let _ = files.update_in(cx, |files, window, cx| {
                files.show_insight(folder, window, cx);
            });
        })
        .detach();
    }

    /// The same for the top folder of a repository.
    pub(crate) fn show_insight(
        &mut self,
        root: AbsPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_only_once(&TabContent::Insight(root), window, cx);
    }

    /// Shows the commits that changed a file or folder.
    pub(crate) fn open_history(
        &mut self,
        subject: Subject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let content = match subject {
            Subject::File(file) => TabContent::FileHistory(file),
            Subject::Folder(folder) => TabContent::FolderHistory(folder),
        };
        self.show_only_once(&content, window, cx);
    }

    /// What the current tab offers a history of: what is chosen in it, or else its folder,
    /// or the file that is open. Nothing if several are chosen.
    pub(crate) fn subject(&self, cx: &App) -> Option<Subject> {
        match self.current(cx).read(cx) {
            TabView::Folder(view) => {
                let view = view.read(cx);
                let file = view.chosen_file().map(Subject::File);
                let one = file.or_else(|| view.chosen_folder().map(Subject::Folder));
                let around = || Subject::Folder(view.folder().clone());
                one.or_else(|| view.chosen().is_none().then(around))
            }
            TabView::File { view, .. } => Some(Subject::File(view.read(cx).path().clone())),
            TabView::Viewer { view, .. } => Some(Subject::File(view.read(cx).path().clone())),
            TabView::Player { view, .. } => Some(Subject::File(view.read(cx).path().clone())),
            TabView::Archive { view, .. } => Some(Subject::File(view.read(cx).path().clone())),
            TabView::Terminal(_)
            | TabView::Start(_)
            | TabView::Visit(_)
            | TabView::Repository(_)
            | TabView::Insight(_)
            | TabView::History(_)
            | TabView::Changes { .. } => None,
        }
    }

    fn show_only_once(
        &mut self,
        content: &TabContent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TabView> {
        if let Some(tab) = self.tab_with(content, cx) {
            self.show(&tab, window, cx);
            return tab;
        }
        self.open_in_front(content, window, cx);
        self.current(cx).clone()
    }

    /// Shows what the user has chosen in a repository. A click shows it for the moment, and
    /// two of them open it.
    pub(crate) fn follow_repository(
        &mut self,
        repository: AbsPath,
        event: &RepositoryEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (content, choice) = match event {
            RepositoryEvent::Commit(id, choice) => {
                let id = id.as_str().to_owned();
                (TabContent::Commit { repository, id }, *choice)
            }
            RepositoryEvent::TerminalWanted => {
                self.open_shell(repository, window, cx);
                return;
            }
            RepositoryEvent::Change(_, path, choice) => {
                let content = match &self.place {
                    Place::Explorer => TabContent::Changes(repository),
                    Place::Geode(_) => TabContent::Change {
                        file: path.in_folder(&repository),
                        repository,
                    },
                };
                (content, *choice)
            }
        };
        let tab = match choice {
            // A way through the list, which would open everything on it.
            Choice::Moved => return,
            Choice::Pressed => self.show_for_now(&content, window, cx),
            Choice::Opened => {
                let tab = self.show_only_once(&content, window, cx);
                Self::keep(&tab, cx);
                self.workspace.update(cx, |_, cx| cx.notify());
                tab
            }
        };
        if let (RepositoryEvent::Change(area, path, _), TabView::Changes { view, .. }) =
            (event, tab.read(cx))
        {
            let (view, path) = (view.clone(), path.clone());
            view.update(cx, |view, cx| view.show_file(*area, path, cx));
        }
    }

    /// Shows something in place of what else is only passing by. The keys stay in the list.
    fn show_for_now(
        &mut self,
        content: &TabContent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TabView> {
        let keys = window.focused(cx);
        if let Some(tab) = self.tab_with(content, cx) {
            self.show(&tab, window, cx);
        } else {
            let view = self.make(content, window, cx).for_now();
            self.replace_passing(view, window, cx);
        }
        if let Some(keys) = keys {
            window.focus(&keys, cx);
        }
        self.current(cx).clone()
    }

    fn tab_with(&self, content: &TabContent, cx: &App) -> Option<Entity<TabView>> {
        let mut tabs = self.tabs(cx).into_iter();
        tabs.find(|tab| tab.read(cx).content(cx) == *content)
    }

    pub(super) fn on_page_event(
        &mut self,
        page: &Entity<RepositoryPage>,
        event: &RepositoryEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(root) = page.read(cx).root(cx).cloned() {
            self.follow_repository(root, event, window, cx);
        }
    }

    pub(super) fn on_history_event(
        &mut self,
        page: &Entity<PathHistory>,
        event: &RepositoryEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(root) = page.read(cx).root(cx).cloned() {
            self.follow_repository(root, event, window, cx);
        }
    }

    pub(super) fn on_insight_event(
        &mut self,
        _: &Entity<InsightPage>,
        InsightEvent::HistoryWanted(file): &InsightEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_history(Subject::File(file.clone()), window, cx);
    }

    pub(super) fn on_file_wanted<V>(
        &mut self,
        _: &Entity<V>,
        event: &ChangesEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let ChangesEvent::FileWanted(file) = event {
            self.edit(file.clone(), window, cx);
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
            ChangesEvent::FileShown(_) => {}
            // It says itself if a file is gone, or no text.
            ChangesEvent::FileWanted(file) => self.edit(file.clone(), window, cx),
        }
    }
}

/// The nearest folder with a repository, or else the folder itself. Its tab says then that
/// there is none. Blocks.
fn top_folder(folder: AbsPath) -> AbsPath {
    let around = std::iter::successors(Some(folder.clone()), AbsPath::parent);
    let mut around = around.filter(|folder| {
        let data = folder.as_path().join(".git");
        data.symlink_metadata().is_ok()
    });
    around.next().unwrap_or(folder)
}

/// Looks for a repository that was made or changed unnoticed.
pub(super) fn look_again(tab: &Entity<TabView>, cx: &mut App) {
    match tab.read(cx) {
        TabView::Repository(view) => {
            let view = view.clone();
            view.update(cx, |view, cx| view.look_again(cx));
        }
        TabView::Insight(view) => {
            let view = view.clone();
            view.update(cx, |view, cx| view.look_again(cx));
        }
        TabView::Changes { view, .. } => {
            let view = view.clone();
            view.update(cx, |view, cx| view.look_again(cx));
        }
        TabView::History(view) => {
            let view = view.clone();
            view.update(cx, |view, cx| view.look_again(cx));
        }
        TabView::Folder(_)
        | TabView::File { .. }
        | TabView::Viewer { .. }
        | TabView::Player { .. }
        | TabView::Archive { .. }
        | TabView::Terminal(_)
        | TabView::Start(_)
        | TabView::Visit(_) => {}
    }
}
