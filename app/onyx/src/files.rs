//! [`Files`]: the folder views of a window, one in each tab.
//!
//! This is where the `workbench` slice, which knows only tabs, meets the
//! `browse` slice, which knows only one folder.

use gpui_kit::{
    App, AppContext as _, Context, Entity, Focusable as _, IntoElement, Render, SharedString,
    Subscription, Window,
};
use onyx_browse_ui::{BrowseEvent, BrowseView};
use onyx_core::AbsPath;
use onyx_workbench::{ClosedTabs, Closing, Tabs};
use onyx_workbench_ui::TabEvent;

/// All tabs of a window.
pub(crate) struct Files {
    tabs: Tabs<Tab>,
    closed: ClosedTabs<AbsPath>,
    home: Option<AbsPath>,
    _activation: Subscription,
}

pub(crate) struct Tab {
    view: Entity<BrowseView>,
    _events: Subscription,
    _changes: Subscription,
}

impl Files {
    pub(crate) fn new(
        folder: AbsPath,
        home: Option<AbsPath>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let tab = Self::tab(folder, home.clone(), window, cx);
        let activation = cx.observe_window_activation(window, |files, window, cx| {
            if window.is_window_active() {
                let view = &files.tabs.current().view;
                view.update(cx, |view, _| view.refresh_if_not_live());
            }
        });
        Self {
            tabs: Tabs::new(tab),
            closed: ClosedTabs::default(),
            home,
            _activation: activation,
        }
    }

    fn tab(
        folder: AbsPath,
        home: Option<AbsPath>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Tab {
        let view = cx.new(|cx| BrowseView::new(folder, home, window, cx));
        Tab {
            _events: cx.subscribe_in(&view, window, Self::on_browse_event),
            _changes: cx.observe(&view, |_, _, cx| cx.notify()),
            view,
        }
    }

    fn on_browse_event(
        &mut self,
        _: &Entity<BrowseView>,
        event: &BrowseEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            BrowseEvent::FolderChanged => cx.notify(),
            BrowseEvent::FileOpened(file) => cx.open_with_system(file.as_path()),
            BrowseEvent::NewTabWanted(folder) => self.open_behind(folder.clone(), window, cx),
        }
    }

    /// Shows a folder in the current tab.
    pub(crate) fn go_to(&mut self, folder: AbsPath, window: &mut Window, cx: &mut Context<Self>) {
        self.view().update(cx, |view, cx| view.go_to(folder, cx));
        self.focus(window, cx);
    }

    /// Opens a folder in a new tab, but stays in this one.
    pub(crate) fn open_behind(
        &mut self,
        folder: AbsPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab = Self::tab(folder, self.home.clone(), window, cx);
        self.tabs.open_behind(tab);
        cx.notify();
    }

    /// The view on screen.
    pub(crate) fn view(&self) -> &Entity<BrowseView> {
        &self.tabs.current().view
    }

    pub(crate) fn status(&self, cx: &App) -> SharedString {
        self.view().read(cx).status()
    }

    pub(crate) fn titles(&self, cx: &App) -> Vec<SharedString> {
        let title = |tab: &Tab| {
            let view = tab.view.read(cx);
            let folder = view.folder();
            if self.home.as_ref() == Some(folder) {
                return "Home".into();
            }
            match folder.name() {
                Some(name) => name.display().to_string().into(),
                None => folder.as_path().display().to_string().into(),
            }
        };
        self.tabs.iter().map(title).collect()
    }

    pub(crate) fn position(&self) -> usize {
        self.tabs.position()
    }

    pub(crate) fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.view().focus_handle(cx), cx);
    }

    /// Shows another tab. `choose` picks it.
    pub(crate) fn switch(
        &mut self,
        choose: impl FnOnce(&mut Tabs<Tab>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        choose(&mut self.tabs);
        self.focus(window, cx);
        cx.notify();
    }

    /// Opens a second tab with the current folder, to go two ways from it.
    pub(crate) fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let folder = self.view().read(cx).folder().clone();
        let tab = Self::tab(folder, self.home.clone(), window, cx);
        self.tabs.open(tab);
        self.focus(window, cx);
        cx.notify();
    }

    pub(crate) fn reopen_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((position, folder)) = self.closed.pop() {
            let tab = Self::tab(folder, self.home.clone(), window, cx);
            self.tabs.open_at(position, tab);
            self.focus(window, cx);
            cx.notify();
        }
    }

    pub(crate) fn close_current_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_tab(self.tabs.position(), window, cx);
    }

    /// Closing the only tab closes the window, as in a web browser.
    fn close_tab(&mut self, position: usize, window: &mut Window, cx: &mut Context<Self>) {
        match self.tabs.close(position) {
            Closing::Closed(tab) => {
                let folder = tab.view.read(cx).folder().clone();
                self.closed.push(position, folder);
                self.focus(window, cx);
                cx.notify();
            }
            Closing::OnlyTab => window.remove_window(),
            Closing::NoSuchTab => {}
        }
    }

    pub(crate) fn on_tab_event(
        &mut self,
        event: TabEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            TabEvent::Selected(position) => {
                self.switch(|tabs| tabs.select(position), window, cx);
            }
            TabEvent::CloseWanted(position) => self.close_tab(position, window, cx),
            TabEvent::NewWanted => self.new_tab(window, cx),
            TabEvent::Moved { from, to } => {
                self.tabs.move_tab(from, to);
                cx.notify();
            }
        }
    }
}

impl Render for Files {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.view().clone()
    }
}
