//! Opens tabs and panes.

use std::rc::Rc;

use gpui_kit::{AppContext as _, Context, Entity, Window};
use onyx_core::AbsPath;
use onyx_workbench::{Side, TabContent};

use super::Files;
use crate::menu;
use crate::tab::TabView;

impl Files {
    /// Makes the view for a tab. It looks like the one in front, which may not be
    /// the one that was changed last.
    fn open(
        &mut self,
        content: &TabContent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TabView> {
        let (home, settings) = (self.home.clone(), self.settings(cx));
        let shell = self.shell.clone();
        let tab = cx.new(|cx| TabView::new(content, home, settings, shell, window, cx));
        self.listen(&tab, window, cx);
        tab
    }

    /// Connects the view in a tab with everything else.
    pub(super) fn listen(
        &mut self,
        tab: &Entity<TabView>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let events = match tab.read(cx) {
            TabView::Folder(view) => {
                let view = view.clone();
                let (memory, cut) = (self.memory.clone(), Rc::clone(&self.cut));
                view.update(cx, |view, cx| {
                    view.set_menu(menu::fill(cx.weak_entity(), memory));
                    view.set_cut(cut, cx);
                });
                cx.subscribe_in(&view, window, Self::on_browse_event)
            }
            TabView::File(view) => {
                let view = view.clone();
                cx.subscribe_in(&view, window, Self::on_editor_event)
            }
            TabView::Terminal(view) => {
                let view = view.clone();
                cx.subscribe_in(&view, window, Self::on_terminal_event)
            }
            // Its buttons are commands, which the window hears.
            TabView::Start(_) => return,
        };
        self.events.insert(tab.entity_id(), events);
    }

    /// Opens a folder in a new tab, but stays in this one.
    pub(crate) fn open_behind(
        &mut self,
        folder: AbsPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab = self.open(&TabContent::Folder(folder), window, cx);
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
        self.change(window, cx, |workspace| {
            workspace.focused_mut().tabs.open(tab);
        });
    }

    /// Opens a second tab with the current folder, to go two ways from it.
    pub(crate) fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let folder = TabContent::Folder(self.folder(cx));
        self.open_in_front(&folder, window, cx);
    }

    /// Opens a pane with the current folder beside the focused one.
    pub(crate) fn split(&mut self, side: Side, window: &mut Window, cx: &mut Context<Self>) {
        let folder = TabContent::Folder(self.folder(cx));
        let tab = self.open(&folder, window, cx);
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
