//! Opens tabs and panes.

use std::rc::Rc;

use gpui_kit::{App, AppContext as _, Context, Entity, Window};
use onyx_core::AbsPath;
use onyx_settings::General;
use onyx_ui::ActiveSettings as _;
use onyx_workbench::{Side, TabContent, Tabs};

use super::{Files, FilesEvent, Links, Place, player_tools, viewer_tools};
use crate::aside::{Aside, AsideEvent};
use crate::tab::{Surroundings, TabView, name_of};
use crate::versions::Versioned;
use crate::visiting::TitleChanged;
use crate::{begun, menu, thumbnails};

use super::tools::folder_tools;

impl Files {
    /// Makes the view for a tab. It looks like the one in front, which may not be
    /// the one that was changed last.
    fn open(
        &mut self,
        content: &TabContent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TabView> {
        let content = self.make(content, window, cx);
        let tab = cx.new(|_| content);
        self.listen(&tab, window, cx);
        tab
    }

    /// The content of a tab, not connected with anything yet.
    pub(super) fn make(
        &self,
        content: &TabContent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> TabView {
        let surroundings = Surroundings {
            home: self.home.clone(),
            settings: self.view_for(content, cx),
            shell: self.program(cx),
            repositories: self.repositories.clone(),
            layout: Self::layout(&self.place),
        };
        TabView::new(content, surroundings, window, cx)
    }

    /// Connects the view in a tab with everything else.
    pub(super) fn listen(
        &mut self,
        tab: &Entity<TabView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (mut versions, mut aside) = (None, None);
        let events = match tab.read(cx) {
            TabView::Folder(view) => {
                let view = view.clone();
                let (memory, cut) = (self.memory.clone(), Rc::clone(&self.cut));
                view.update(cx, |view, cx| {
                    view.set_menu(menu::fill(cx.weak_entity(), memory));
                    view.set_cut(cut, cx);
                    view.set_tools(folder_tools());
                    view.set_pictures(thumbnails::source(cx), cx);
                });
                begun::follow(&view, cx);
                versions = Some(Versioned::files(&view, &self.repositories, cx));
                let apps = self.apps.service();
                let tabs = cx.weak_entity();
                let beside = cx.new(|cx| Aside::new(&view, tabs, apps, window, cx));
                cx.subscribe(&beside, |_, _, AsideEvent(wanted), cx| {
                    cx.emit(FilesEvent::PropertiesWanted(wanted.clone()));
                })
                .detach();
                aside = Some(beside);
                cx.subscribe_in(&view, window, Self::on_browse_event)
            }
            TabView::File { view, .. } => {
                let view = view.clone();
                let start = match &self.place {
                    Place::Explorer => self.home.clone().map(|home| (home, "Home".into())),
                    Place::Geode(folder) => Some((folder.clone(), name_of(folder))),
                };
                view.update(cx, |view, _| match start {
                    Some((folder, name)) => view.start_way_at(folder, name),
                    None => view.stand_alone(),
                });
                cx.subscribe_in(&view, window, Self::on_editor_event)
            }
            TabView::Viewer { view, .. } => {
                let view = view.clone();
                view.update(cx, |view, _| view.set_tools(viewer_tools()));
                cx.subscribe_in(&view, window, |files, view, event, window, cx| {
                    files.on_viewer_event(view, *event, window, cx);
                })
            }
            TabView::Player { view, .. } => {
                let view = view.clone();
                view.update(cx, |view, cx| {
                    view.set_tools(player_tools());
                    view.walk_through_folder(cx);
                });
                cx.subscribe_in(&view, window, |files, view, event, _, cx| {
                    files.on_player_event(view, *event, cx);
                })
            }
            TabView::Terminal(view) => {
                let view = view.clone();
                cx.subscribe_in(&view, window, Self::on_terminal_event)
            }
            TabView::Repository(view) => {
                let view = view.clone();
                // It is only a way to a file, as the diffs in other tabs are.
                cx.subscribe_in(&view, window, Self::on_file_wanted)
                    .detach();
                cx.subscribe_in(&view, window, Self::on_page_event)
            }
            TabView::History(view) => {
                let view = view.clone();
                cx.subscribe_in(&view, window, Self::on_file_wanted)
                    .detach();
                cx.subscribe_in(&view, window, Self::on_history_event)
            }
            TabView::Insight(view) => {
                let view = view.clone();
                cx.subscribe_in(&view, window, Self::on_insight_event)
            }
            TabView::Changes { view, .. } => {
                let view = view.clone();
                cx.subscribe_in(&view, window, Self::on_changes_event)
            }
            TabView::Visit(view) => {
                let view = view.clone();
                cx.subscribe(&view, |files, _, TitleChanged, cx| {
                    files.workspace.update(cx, |_, cx| cx.notify());
                })
            }
            // Its buttons are commands, which the window hears.
            TabView::Start(_) => return,
        };
        let links = Links {
            _events: events,
            versions,
            aside,
        };
        self.links.insert(tab.entity_id(), links);
    }

    /// Opens a folder in a new tab, but stays in this one.
    pub(crate) fn open_behind(
        &mut self,
        folder: AbsPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_content_behind(&TabContent::Folder(folder), window, cx);
    }

    pub(super) fn open_content_behind(
        &mut self,
        content: &TabContent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab = self.open(content, window, cx);
        self.change(window, cx, |workspace| {
            workspace.focused_mut().tabs.open_behind(tab);
        });
    }

    pub(super) fn open_in_front(
        &mut self,
        content: &TabContent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab = self.open(content, window, cx);
        self.show_new(tab, window, cx);
    }

    /// Puts a tab that is new to the front, beside the one that led to it.
    pub(super) fn show_new(
        &mut self,
        tab: Entity<TabView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_at(|tabs| tabs.open(tab), window, cx);
    }

    fn show_at(
        &mut self,
        open: impl FnOnce(&mut Tabs<Entity<TabView>>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let before = self.current(cx).clone();
        self.change(window, cx, |workspace| {
            open(&mut workspace.focused_mut().tabs);
        });
        // The start page has done its duty.
        if matches!(before.read(cx), TabView::Start(_)) {
            self.close_anyway(&before, window, cx);
        }
    }

    /// What a new tab shows: a folder, usually the current one, to go two ways from it,
    /// or the start page.
    fn beginning(&self, cx: &App) -> TabContent {
        match &self.place {
            Place::Explorer => {
                let general = cx.settings::<General>();
                let folder = general.new_tab_in(self.home.as_ref()).cloned();
                TabContent::Folder(folder.unwrap_or_else(|| self.folder(cx)))
            }
            Place::Geode(folder) => TabContent::Start(folder.clone()),
        }
    }

    /// Puts the beginning behind the only tab, which is about to close.
    pub(super) fn begin_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let beginning = self.beginning(cx);
        self.open_content_behind(&beginning, window, cx);
    }

    /// The user closes the only tab. The explorer closes with it, as a web browser
    /// does, and Geode when nothing at all is open in it.
    pub(super) fn close_last(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let only = self.current(cx).clone();
        let is_start = matches!(only.read(cx), TabView::Start(_));
        if self.place == Place::Explorer || is_start {
            cx.emit(FilesEvent::CloseWanted);
            return;
        }
        self.begin_again(window, cx);
        // Now something can be lost with it without the window.
        self.workspace.update(cx, |workspace, cx| {
            let spot = workspace.workspace().find(|tab| *tab == only);
            if let Some(spot) = spot {
                workspace.close(spot, window, cx);
            }
        });
    }

    pub(crate) fn close_anyway(
        &mut self,
        tab: &Entity<TabView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = tab.entity_id();
        self.workspace
            .update(cx, |workspace, cx| workspace.close_anyway(id, window, cx));
    }

    pub(crate) fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let beginning = self.beginning(cx);
        let tab = self.open(&beginning, window, cx);
        // It has nothing to do with the one on screen.
        self.show_at(|tabs| tabs.open_last(tab), window, cx);
    }

    /// Opens a pane beside the focused one.
    pub(crate) fn split(&mut self, side: Side, window: &mut Window, cx: &mut Context<Self>) {
        // Beside each other is where two views of one folder are most useful.
        let beside = match &self.place {
            Place::Explorer => TabContent::Folder(self.folder(cx)),
            Place::Geode(_) => self.beginning(cx),
        };
        let tab = self.open(&beside, window, cx);
        self.change(window, cx, |workspace| {
            workspace.split(workspace.focused().id(), side, tab);
        });
    }

    pub(crate) fn reopen_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((position, (pane, content))) = self.closed.pop() else {
            return;
        };
        let tab = self.open(&content, window, cx);
        self.change(window, cx, |workspace| {
            // Its pane may be gone, and then the focused one takes it.
            workspace.focus(pane);
            workspace.focused_mut().tabs.open_at(position, tab);
        });
    }

    pub(crate) fn close_current_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.workspace.update(cx, |workspace, cx| {
            let spot = workspace.workspace().current();
            workspace.close(spot, window, cx);
        });
    }
}
