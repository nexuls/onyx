//! Opens tabs and panes.

use gpui_kit::{App, AppContext as _, Context, Entity, Window};
use onyx_core::AbsPath;
use onyx_settings::General;
use onyx_ui::ActiveSettings as _;
use onyx_workbench::{Side, TabContent, Tabs, Workspace};

use super::{Files, FilesEvent, Place};
use crate::tab::{Surroundings, TabView};

impl Files {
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
            around: self.place.around(),
        };
        TabView::new(content, surroundings, window, cx)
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
