//! Opens tabs and panes.

use std::rc::Rc;

use gpui_kit::{AppContext as _, Context, Entity, Window};
use onyx_browse_ui::BrowseView;
use onyx_core::AbsPath;
use onyx_workbench::Side;

use super::Files;
use crate::menu;

impl Files {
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

    pub(super) fn listen(
        &mut self,
        view: &Entity<BrowseView>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let events = cx.subscribe_in(view, window, Self::on_browse_event);
        self.events.insert(view.entity_id(), events);
        let (memory, cut) = (self.memory.clone(), Rc::clone(&self.cut));
        view.update(cx, |view, cx| {
            view.set_menu(menu::fill(cx.weak_entity(), memory));
            view.set_cut(cut, cx);
        });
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
