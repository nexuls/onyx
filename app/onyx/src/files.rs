//! [`Files`]: the folder views of a window, one in each tab.
//!
//! This is where the `workbench` slice, which knows only panes and tabs, meets
//! the `browse` slice, which knows only one folder.

use std::collections::HashMap;

use gpui_kit::{
    App, AppContext as _, Context, Entity, EntityId, EventEmitter, Subscription, Window,
};
use onyx_browse::ViewSettings;
use onyx_browse_ui::{BrowseEvent, BrowseView};
use onyx_core::{AbsPath, NewName};
use onyx_ui::FileDrop;
use onyx_workbench::{ClosedTabs, PaneId, Side, Workspace};
use onyx_workbench_ui::{Chrome, WorkspaceEvent, WorkspaceView};

use self::label::label;
use crate::memory::Memory;
use crate::menu;

mod label;

/// The folders of a window.
pub(crate) type Folders = WorkspaceView<BrowseView>;

/// Opens, closes and finds the folder views of a window.
pub(crate) struct Files {
    workspace: Entity<Folders>,
    closed: ClosedTabs<(PaneId, AbsPath)>,
    home: Option<AbsPath>,
    memory: Entity<Memory>,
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
    pub(crate) fn new(
        folder: AbsPath,
        home: Option<AbsPath>,
        memory: Entity<Memory>,
        chrome: Chrome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let settings = memory.read(cx).view();
        let first = cx.new(|cx| BrowseView::new(folder, home.clone(), settings, window, cx));
        let label_home = home.clone();
        let workspace = cx.new(|_| {
            let describe = move |view: &BrowseView, _: &App| label(view, label_home.as_ref());
            WorkspaceView::new(first.clone(), describe, chrome)
        });
        let events = [
            cx.subscribe_in(&workspace, window, Self::on_workspace_event),
            // The current tab may be another one now.
            cx.observe(&workspace, |_, _, cx| cx.notify()),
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
            events: HashMap::new(),
            _workspace_events: events,
            _activation: activation,
        };
        files.listen(&first, window, cx);
        files
    }

    /// Makes the view for a tab. It looks like the one in front, which may not be
    /// the one that was changed last.
    fn open(
        &mut self,
        folder: AbsPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<BrowseView> {
        let settings = self.view(cx).read(cx).settings();
        let home = self.home.clone();
        let view = cx.new(|cx| BrowseView::new(folder, home, settings, window, cx));
        self.listen(&view, window, cx);
        view
    }

    fn listen(&mut self, view: &Entity<BrowseView>, window: &Window, cx: &mut Context<Self>) {
        let events = cx.subscribe_in(view, window, Self::on_browse_event);
        self.events.insert(view.entity_id(), events);
        let memory = self.memory.clone();
        view.update(cx, |view, cx| {
            view.set_menu(menu::fill(cx.weak_entity(), memory));
        });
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

    /// Changes how every open folder is shown, and those opened later.
    pub(crate) fn change_settings(
        &mut self,
        cx: &mut Context<Self>,
        change: impl Fn(&mut ViewSettings),
    ) {
        let panes = self.workspace.read(cx).workspace().panes();
        let views: Vec<_> = panes.flat_map(|pane| pane.tabs.iter()).cloned().collect();
        for view in views {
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

    /// Opens a folder in a new tab, but stays in this one.
    pub(crate) fn open_behind(
        &mut self,
        folder: AbsPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = self.open(folder, window, cx);
        self.change(window, cx, |workspace| {
            workspace.focused_mut().tabs.open_behind(view);
        });
    }

    /// Opens a second tab with the current folder, to go two ways from it.
    pub(crate) fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = self.open_same(window, cx);
        self.change(window, cx, |workspace| {
            workspace.focused_mut().tabs.open(view);
        });
    }

    /// Opens a pane with the current folder beside the focused one.
    pub(crate) fn split(&mut self, side: Side, window: &mut Window, cx: &mut Context<Self>) {
        let view = self.open_same(window, cx);
        self.change(window, cx, |workspace| {
            workspace.split(workspace.focused().id(), side, view);
        });
    }

    fn open_same(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<BrowseView> {
        let folder = self.view(cx).read(cx).folder().clone();
        self.open(folder, window, cx)
    }

    pub(crate) fn reopen_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((position, (pane, folder))) = self.closed.pop() else {
            return;
        };
        let view = self.open(folder, window, cx);
        self.change(window, cx, |workspace| {
            // Its pane may be gone, and then the focused one takes it.
            workspace.focus(pane);
            workspace.focused_mut().tabs.open_at(position, view);
        });
    }

    pub(crate) fn close_current_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.workspace.update(cx, |workspace, cx| {
            let spot = workspace.workspace().current();
            workspace.close(spot, window, cx);
        });
    }
}
