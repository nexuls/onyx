//! [`Files`]: the folder views of a window, one in each tab.
//!
//! This is where the `workbench` slice, which knows only panes and tabs, meets
//! the `browse` slice, which knows only one folder.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui_kit::{
    App, AppContext as _, Context, Entity, EntityId, EventEmitter, Subscription, Window,
};
use onyx_browse::ViewSettings;
use onyx_browse_ui::{BrowseEvent, BrowseView};
use onyx_core::{AbsPath, NewName};
use onyx_ui::FileDrop;
use onyx_workbench::{ClosedTabs, PaneId, Workspace};
use onyx_workbench_ui::{Chrome, WorkspaceEvent, WorkspaceView};

use self::label::label;
use crate::memory::Memory;

mod label;
mod opening;

/// The folders of a window.
pub(crate) type Folders = WorkspaceView<BrowseView>;

/// Opens, closes and finds the folder views of a window.
pub(crate) struct Files {
    workspace: Entity<Folders>,
    closed: ClosedTabs<(PaneId, AbsPath)>,
    home: Option<AbsPath>,
    memory: Entity<Memory>,
    /// Files that were cut, wherever they are.
    cut: Rc<HashSet<AbsPath>>,
    /// What each open view reports. An entry goes with its tab.
    events: HashMap<EntityId, Subscription>,
    _workspace_events: [Subscription; 2],
    _activation: Subscription,
}

/// What this part of the app cannot do on its own.
#[derive(Clone, Debug)]
pub(crate) enum FilesEvent {
    /// The user typed a new name for a file.
    RenameWanted { item: AbsPath, name: NewName },
    /// The user dropped files on a folder.
    FilesDropped { files: FileDrop, into: AbsPath },
    /// The user closed the last tab.
    CloseWanted,
}

impl EventEmitter<FilesEvent> for Files {}

impl Files {
    /// Opens a view for each of these folders.
    pub(crate) fn new(
        folders: &Workspace<AbsPath>,
        home: Option<AbsPath>,
        memory: Entity<Memory>,
        chrome: Chrome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let settings = memory.read(cx).view();
        let views = folders.map(|folder| {
            let (folder, home) = (folder.clone(), home.clone());
            cx.new(|cx| BrowseView::new(folder, home, settings, window, cx))
        });
        let opened: Vec<_> = views
            .panes()
            .flat_map(|pane| pane.tabs.iter())
            .cloned()
            .collect();
        let label_home = home.clone();
        let workspace = cx.new(|_| {
            let describe = move |view: &BrowseView, _: &App| label(view, label_home.as_ref());
            WorkspaceView::new(views, describe, chrome)
        });
        let events = [
            cx.subscribe_in(&workspace, window, Self::on_workspace_event),
            // The current tab may be another one now.
            cx.observe(&workspace, |files, _, cx| {
                files.remember(cx);
                cx.notify();
            }),
        ];
        let activation = cx.observe_window_activation(window, |files, window, cx| {
            if window.is_window_active() {
                files.refresh_if_not_live(cx);
            }
        });
        let mut files = Self {
            workspace,
            closed: ClosedTabs::default(),
            home,
            memory,
            cut: Rc::default(),
            events: HashMap::new(),
            _workspace_events: events,
            _activation: activation,
        };
        for view in opened {
            files.listen(&view, window, cx);
        }
        files
    }

    fn on_browse_event(
        &mut self,
        view: &Entity<BrowseView>,
        event: &BrowseEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            // The tab says something else now.
            BrowseEvent::FolderChanged => self.workspace.update(cx, |_, cx| cx.notify()),
            BrowseEvent::SettingsChanged => {
                let settings = view.read(cx).settings();
                self.memory
                    .update(cx, |memory, cx| memory.remember_view(settings, cx));
            }
            BrowseEvent::FileOpened(file) => cx.open_with_system(file.as_path()),
            BrowseEvent::RenameWanted { item, name } => cx.emit(FilesEvent::RenameWanted {
                item: item.clone(),
                name: name.clone(),
            }),
            BrowseEvent::FilesDropped { files, into } => Self::pass_on(files, into, cx),
            BrowseEvent::NewTabWanted(folder) => self.open_behind(folder.clone(), window, cx),
        }
    }

    fn on_workspace_event(
        &mut self,
        _: &Entity<Folders>,
        event: &WorkspaceEvent<BrowseView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            WorkspaceEvent::NewTabWanted => self.new_tab(window, cx),
            WorkspaceEvent::Closed(spot, view) => {
                self.events.remove(&view.entity_id());
                let folder = view.read(cx).folder().clone();
                self.closed.push(spot.position, (spot.pane, folder));
            }
            WorkspaceEvent::FilesDropped { files, into } => Self::pass_on(files, into, cx),
            // As in a web browser.
            WorkspaceEvent::LastTabCloseWanted => cx.emit(FilesEvent::CloseWanted),
        }
    }

    /// Notes what is open, for the next start.
    fn remember(&self, cx: &mut Context<Self>) {
        let views = self.workspace.read(cx).workspace();
        let folders = views.map(|view| view.read(cx).folder().clone());
        self.memory
            .update(cx, |memory, cx| memory.remember_folders(folders, cx));
    }

    /// Moving files is for the `transfer` slice.
    fn pass_on(files: &FileDrop, into: &AbsPath, cx: &mut Context<Self>) {
        let (files, into) = (files.clone(), into.clone());
        cx.emit(FilesEvent::FilesDropped { files, into });
    }

    pub(crate) const fn workspace(&self) -> &Entity<Folders> {
        &self.workspace
    }

    /// The view that commands act on.
    pub(crate) fn view<'a>(&self, cx: &'a App) -> &'a Entity<BrowseView> {
        self.workspace.read(cx).current()
    }

    pub(crate) fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.workspace
            .update(cx, |workspace, cx| workspace.focus(window, cx));
    }

    /// Lists folders again whose changes nobody would notice, as on some network
    /// drives.
    pub(crate) fn refresh_if_not_live(&mut self, cx: &mut Context<Self>) {
        // Every pane may show a folder, not only the focused one.
        let panes = self.workspace.read(cx).workspace().panes();
        let views: Vec<_> = panes.map(|pane| pane.tabs.current().clone()).collect();
        for view in views {
            view.update(cx, |view, _| view.refresh_if_not_live());
        }
    }

    /// Chooses files that have just arrived, if they are in the folder on screen.
    /// Something the user made anew gets its name now.
    pub(crate) fn choose(&mut self, paths: &[AbsPath], made: bool, cx: &mut Context<Self>) {
        let view = self.view(cx).clone();
        let folder = view.read(cx).folder().clone();
        let here = paths
            .iter()
            .filter(|path| path.parent().as_ref() == Some(&folder));
        let mut names: Vec<_> = here.filter_map(AbsPath::name).collect();
        view.update(cx, |view, cx| match names.pop() {
            Some(name) if made => view.rename_when_there(name, cx),
            Some(last) => view.choose(names.into_iter().chain([last]), cx),
            None => {}
        });
    }

    /// Shows in every open folder which files were cut.
    pub(crate) fn show_cut(&mut self, cut: &Rc<HashSet<AbsPath>>, cx: &mut Context<Self>) {
        if Rc::ptr_eq(&self.cut, cut) {
            return;
        }
        self.cut = Rc::clone(cut);
        for view in self.all(cx) {
            view.update(cx, |view, cx| view.set_cut(Rc::clone(cut), cx));
        }
    }

    fn all(&self, cx: &App) -> Vec<Entity<BrowseView>> {
        let panes = self.workspace.read(cx).workspace().panes();
        panes.flat_map(|pane| pane.tabs.iter()).cloned().collect()
    }

    /// Changes how every open folder is shown, and those opened later.
    pub(crate) fn change_settings(
        &mut self,
        cx: &mut Context<Self>,
        change: impl Fn(&mut ViewSettings),
    ) {
        for view in self.all(cx) {
            view.update(cx, |view, cx| {
                let mut settings = view.settings();
                change(&mut settings);
                view.show_as(settings, cx);
            });
        }
        let settings = self.view(cx).read(cx).settings();
        self.memory
            .update(cx, |memory, cx| memory.remember_view(settings, cx));
        cx.notify();
    }

    /// Rearranges panes and tabs.
    pub(crate) fn change(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Workspace<Entity<BrowseView>>),
    ) {
        self.workspace
            .update(cx, |workspace, cx| workspace.change(window, cx, change));
    }

    /// Shows a folder in the current tab.
    pub(crate) fn go_to(&mut self, folder: AbsPath, window: &mut Window, cx: &mut Context<Self>) {
        let view = self.view(cx).clone();
        view.update(cx, |view, cx| view.go_to(folder, cx));
        self.focus(window, cx);
    }
}
