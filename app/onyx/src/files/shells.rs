//! Opens terminals in tabs, and closes those that the user has left.

use gpui_kit::{Context, Entity, Window};
use onyx_core::AbsPath;
use onyx_terminal_ui::{TerminalEvent, TerminalView};
use onyx_workbench::TabContent;

use super::Files;
use crate::tab::TabView;

impl Files {
    /// Opens a terminal in a folder.
    pub(crate) fn open_shell(
        &mut self,
        folder: AbsPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_in_front(&TabContent::Terminal(folder), window, cx);
    }

    /// Runs something else in new terminals.
    #[cfg(test)]
    pub(crate) fn use_shell(&mut self, program: onyx_terminal::Program) {
        self.shell = program;
    }

    #[allow(
        clippy::trivially_copy_pass_by_ref,
        reason = "GPUI hands events out like this"
    )]
    pub(super) fn on_terminal_event(
        &mut self,
        view: &Entity<TerminalView>,
        event: &TerminalEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            TerminalEvent::ActivityChanged => {
                // The folder is where new tabs start, and what the next start opens.
                self.remember(cx);
                self.workspace.update(cx, |_, cx| cx.notify());
            }
            TerminalEvent::Left => self.close_shell(view, window, cx),
        }
    }

    fn close_shell(
        &mut self,
        view: &Entity<TerminalView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tabs = self.tabs(cx);
        let shows = |tab: &&Entity<TabView>| matches!(tab.read(cx), TabView::Terminal(shown) if shown == view);
        let Some(tab) = tabs.iter().find(shows).cloned() else {
            return;
        };
        // Leaving a shell is no wish to leave Onyx.
        if tabs.len() == 1 {
            let folder = tab.read(cx).folder(cx);
            self.open_behind(folder, window, cx);
        }
        let id = tab.entity_id();
        self.workspace
            .update(cx, |workspace, cx| workspace.close_anyway(id, window, cx));
    }
}
