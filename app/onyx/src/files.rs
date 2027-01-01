//! [`Files`]: the tabs of a window.
//!
//! This is where the `workbench` slice, which knows only panes and tabs, meets
//! the slices that show something in a tab.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui_kit::{
    App, AppContext as _, Context, Entity, EntityId, EventEmitter, Subscription, Task, Window,
};
use onyx_archive_ui::ArchiveEvent;
use onyx_browse_ui::BrowseView;
use onyx_core::{AbsPath, NewName};
use onyx_git_ui::Repositories;
use onyx_player_ui::{PlayerEvent, PlayerView};
use onyx_properties_ui::PropertiesEvent;
use onyx_terminal::Program;
use onyx_ui::FileDrop;
use onyx_workbench::{ClosedTabs, PaneId, TabContent, Workspace};
use onyx_workbench_ui::{Chrome, WorkspaceEvent, WorkspaceView};

use crate::aside::Aside;
use crate::memory::Memory;
use crate::own_app::OwnApp;
use crate::tab::{Surroundings, TabView};
use crate::versions::Versioned;

mod archives;
mod arriving;
mod editing;
mod films;
mod folders;
mod git;
mod listening;
mod opening;
mod peeking;
mod reading;
mod shells;
mod tools;
mod viewing;
mod web;

pub(crate) use editing::losses;
pub(crate) use reading::Spot;
use shells::program;
pub(crate) use viewing::{open_with, player_tools, viewer_tools};

/// What the tabs are for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    /// Any folders, as in every file manager.
    Explorer,
    /// This one, which lies beside them as a tree. The tabs hold no folders.
    Geode(AbsPath),
}

/// Opens, closes and finds the tabs of a window.
pub(crate) struct Files {
    place: Place,
    workspace: Entity<WorkspaceView<TabView>>,
    closed: ClosedTabs<(PaneId, TabContent)>,
    home: Option<AbsPath>,
    memory: Entity<Memory>,
    /// What runs in a terminal.
    shell: Program,
    /// Files that were cut, wherever they are.
    cut: Rc<HashSet<AbsPath>>,
    /// Finds out whether a file is text, to show it for a moment.
    peeking: Task<()>,
    repositories: Entity<Repositories>,
    apps: OwnApp,
    /// What each open view is connected with. An entry goes with its tab.
    links: HashMap<EntityId, Links>,
    /// The tab that was in front when we last looked.
    front: Option<EntityId>,
    _workspace_events: [Subscription; 2],
    _activation: Subscription,
}

/// What ends when a tab closes.
struct Links {
    /// What the view reports.
    _events: Subscription,
    /// The repository around the folder it shows, if it shows one.
    versions: Option<Versioned>,
    /// The preview beside the files, if it shows any.
    aside: Option<Entity<Aside>>,
}

/// What the views in the tabs are made with.
pub(crate) struct Supplies {
    pub(crate) home: Option<AbsPath>,
    pub(crate) memory: Entity<Memory>,
    /// What runs in a terminal.
    pub(crate) shell: Program,
    pub(crate) repositories: Entity<Repositories>,
    pub(crate) apps: OwnApp,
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
    /// The user wants to go to a tab from another window.
    TabWanted(Entity<TabView>),
    /// The user wants to see the chosen file for a moment.
    LookWanted,
    /// The user chose a folder that Geode shows in its tree.
    FolderWanted(AbsPath),
    /// The user changed something in the sidebar beside the files.
    PropertiesWanted(PropertiesEvent),
    /// A film shall have more room than its tab or sidebar, or less again, for example.
    FilmWants(Entity<PlayerView>, PlayerEvent),
    /// Something shall come out of an archive.
    ArchiveWants(ArchiveEvent),
    /// A film is no longer on screen, and still plays.
    FilmLeft(Entity<PlayerView>),
    /// The user wants to choose what draws pages.
    BrowserSettingsWanted,
    /// The user closed the last tab.
    CloseWanted,
}

impl EventEmitter<FilesEvent> for Files {}

impl Files {
    /// Opens a view for each of these.
    pub(crate) fn new(
        place: Place,
        tabs: &Workspace<TabContent>,
        supplies: Supplies,
        chrome: Chrome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let Supplies {
            home,
            memory,
            shell,
            repositories,
            apps,
        } = supplies;
        let program = program(&shell, cx);
        let views = tabs.map(|content| {
            let surroundings = Surroundings {
                home: home.clone(),
                settings: if let TabContent::Folder(folder) = content {
                    memory.read(cx).view_of(folder, cx)
                } else {
                    memory.read(cx).view()
                },
                shell: program.clone(),
                repositories: repositories.clone(),
                layout: Self::layout(&place),
                around: place.around(),
            };
            cx.new(|cx| TabView::new(content, surroundings, window, cx))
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
            cx.observe_in(&workspace, window, |files, _, window, cx| {
                files.remember(cx);
                files.note_front(cx);
                files.tell_readers(window, cx);
                cx.notify();
            }),
        ];
        let activation = cx.observe_window_activation(window, |files, window, cx| {
            if window.is_window_active() {
                files.refresh_if_not_live(cx);
            }
        });
        let mut files = Self {
            place,
            workspace,
            closed: ClosedTabs::default(),
            home,
            memory,
            shell,
            cut: Rc::default(),
            peeking: Task::ready(()),
            repositories,
            apps,
            links: HashMap::new(),
            front: None,
            _workspace_events: events,
            _activation: activation,
        };
        for view in opened {
            files.listen(&view, window, cx);
        }
        files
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
                let links = self.links.remove(&view.entity_id());
                if let Some(aside) = links.and_then(|links| links.aside) {
                    let reader = aside.read(cx).reader().clone();
                    self.rescue(&reader, window, cx);
                }
                let content = view.read(cx).lasting_content(cx);
                // The one is nothing, and the other is over.
                if !matches!(content, TabContent::Start(_) | TabContent::Visit(_)) {
                    self.closed.push(spot.position, (spot.pane, content));
                }
            }
            WorkspaceEvent::FilesDropped { files, into } => Self::pass_on(files, into, cx),
            WorkspaceEvent::PressedTwice(tab) => {
                Self::keep(tab, cx);
                self.workspace.update(cx, |_, cx| cx.notify());
            }
            WorkspaceEvent::CloseDoubted(tab) => {
                cx.emit(FilesEvent::TabCloseDoubted(tab.clone()));
            }
            WorkspaceEvent::LastTabCloseWanted => self.close_last(window, cx),
        }
    }

    /// Notes what is open, for the next start.
    fn remember(&self, cx: &mut Context<Self>) {
        let views = self.workspace.read(cx).workspace();
        let tabs = views.map(|view| view.read(cx).lasting_content(cx));
        self.memory.update(cx, |memory, cx| match &self.place {
            Place::Explorer => memory.remember_tabs(tabs, cx),
            Place::Geode(folder) => memory.remember_geode_tabs(folder, tabs, cx),
        });
    }

    /// Moving files is for the `transfer` slice.
    fn pass_on(files: &FileDrop, into: &AbsPath, cx: &mut Context<Self>) {
        let (files, into) = (files.clone(), into.clone());
        cx.emit(FilesEvent::FilesDropped { files, into });
    }

    pub(crate) const fn place(&self) -> &Place {
        &self.place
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
}
