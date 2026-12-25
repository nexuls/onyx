//! [`Files`]: the tabs of a window.
//!
//! This is where the `workbench` slice, which knows only panes and tabs, meets
//! the slices that show something in a tab.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui_kit::{
    App, AppContext as _, Context, Entity, EntityId, EventEmitter, Subscription, Window,
};
use onyx_browse::ViewSettings;
use onyx_browse_ui::{BrowseEvent, BrowseView};
use onyx_core::{AbsPath, NewName};
use onyx_terminal::Program;
use onyx_ui::FileDrop;
use onyx_workbench::{ClosedTabs, PaneId, TabContent, Workspace};
use onyx_workbench_ui::{Chrome, WorkspaceEvent, WorkspaceView};

use crate::memory::Memory;
use crate::tab::TabView;

mod editing;
mod opening;
mod shells;

pub(crate) use editing::losses;

/// Opens, closes and finds the tabs of a window.
pub(crate) struct Files {
    workspace: Entity<WorkspaceView<TabView>>,
    closed: ClosedTabs<(PaneId, TabContent)>,
    home: Option<AbsPath>,
    memory: Entity<Memory>,
    /// What runs in a terminal.
    shell: Program,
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
    /// The user wants to close a tab, and something would be lost with it.
    TabCloseDoubted(Entity<TabView>),
    /// The user closed the last tab.
    CloseWanted,
}

impl EventEmitter<FilesEvent> for Files {}

impl Files {
    /// Opens a view for each of these.
    pub(crate) fn new(
        tabs: &Workspace<TabContent>,
        home: Option<AbsPath>,
        memory: Entity<Memory>,
        shell: Program,
        chrome: Chrome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let settings = memory.read(cx).view();
        let views = tabs.map(|content| {
            let (home, shell) = (home.clone(), shell.clone());
            cx.new(|cx| TabView::new(content, home, settings, shell, window, cx))
        });
        let opened: Vec<_> = views
            .panes()
            .flat_map(|pane| pane.tabs.iter())
            .cloned()
            .collect();
        let label_home = home.clone();
        let workspace = cx.new(|_| {
            let describe = move |view: &TabView, cx: &App| view.label(label_home.as_ref(), cx);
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
            shell,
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
            BrowseEvent::FileOpened(file) => Self::open_file(file.clone(), window, cx),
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
        _: &Entity<WorkspaceView<TabView>>,
        event: &WorkspaceEvent<TabView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            WorkspaceEvent::NewTabWanted => self.new_tab(window, cx),
            WorkspaceEvent::Closed(spot, view) => {
                self.events.remove(&view.entity_id());
                let content = view.read(cx).content(cx);
                self.closed.push(spot.position, (spot.pane, content));
            }
            WorkspaceEvent::FilesDropped { files, into } => Self::pass_on(files, into, cx),
            WorkspaceEvent::CloseDoubted(tab) => {
                cx.emit(FilesEvent::TabCloseDoubted(tab.clone()));
            }
            // As in a web browser.
            WorkspaceEvent::LastTabCloseWanted => cx.emit(FilesEvent::CloseWanted),
        }
    }

    /// Notes what is open, for the next start.
    fn remember(&self, cx: &mut Context<Self>) {
        let views = self.workspace.read(cx).workspace();
        let tabs = views.map(|view| view.read(cx).content(cx));
        self.memory
            .update(cx, |memory, cx| memory.remember_tabs(tabs, cx));
    }

    /// Moving files is for the `transfer` slice.
    fn pass_on(files: &FileDrop, into: &AbsPath, cx: &mut Context<Self>) {
        let (files, into) = (files.clone(), into.clone());
        cx.emit(FilesEvent::FilesDropped { files, into });
    }

    pub(crate) const fn workspace(&self) -> &Entity<WorkspaceView<TabView>> {
        &self.workspace
    }

    /// The tab that commands act on.
    pub(crate) fn current<'a>(&self, cx: &'a App) -> &'a Entity<TabView> {
        self.workspace.read(cx).current()
    }

    /// The files that commands act on, if the current tab shows any.
    pub(crate) fn view<'a>(&self, cx: &'a App) -> Option<&'a Entity<BrowseView>> {
        self.current(cx).read(cx).files()
    }

    /// The folder that new things start in.
    pub(crate) fn folder(&self, cx: &App) -> AbsPath {
        self.current(cx).read(cx).folder(cx)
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
        let views = panes.map(|pane| pane.tabs.current().read(cx).files().cloned());
        let views: Vec<_> = views.collect();
        for view in views.into_iter().flatten() {
            view.update(cx, |view, _| view.refresh_if_not_live());
        }
    }

    /// Chooses files that have just arrived, if they are in the folder on screen.
    /// Something the user made anew gets its name now.
    pub(crate) fn choose(&mut self, paths: &[AbsPath], made: bool, cx: &mut Context<Self>) {
        let Some(view) = self.view(cx).cloned() else {
            return;
        };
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

    /// Every open folder.
    fn all(&self, cx: &App) -> Vec<Entity<BrowseView>> {
        let tabs = self.tabs(cx).into_iter();
        tabs.filter_map(|tab| tab.read(cx).files().cloned())
            .collect()
    }

    /// How folders are shown: as the current one, or as the one changed last.
    pub(crate) fn settings(&self, cx: &App) -> ViewSettings {
        let view = self.view(cx).map(|view| view.read(cx).settings());
        view.unwrap_or_else(|| self.memory.read(cx).view())
    }

    /// Changes how every open folder is shown, and those opened later.
    pub(crate) fn change_settings(
        &mut self,
        cx: &mut Context<Self>,
        change: impl Fn(&mut ViewSettings),
    ) {
        let mut settings = self.settings(cx);
        change(&mut settings);
        for view in self.all(cx) {
            view.update(cx, |view, cx| {
                let mut settings = view.settings();
                change(&mut settings);
                view.show_as(settings, cx);
            });
        }
        self.memory
            .update(cx, |memory, cx| memory.remember_view(settings, cx));
        cx.notify();
    }

    /// Rearranges panes and tabs.
    pub(crate) fn change(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Workspace<Entity<TabView>>),
    ) {
        self.workspace
            .update(cx, |workspace, cx| workspace.change(window, cx, change));
    }

    /// Shows a folder in the current tab, or in a new one if that shows something
    /// else.
    pub(crate) fn go_to(&mut self, folder: AbsPath, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(view) = self.view(cx).cloned() {
            view.update(cx, |view, cx| view.go_to(folder, cx));
            self.focus(window, cx);
        } else {
            self.open_in_front(&TabContent::Folder(folder), window, cx);
        }
    }
}
