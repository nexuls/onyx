//! Opens files as text, and knows what would be lost with a tab.

use gpui_kit::{App, Context, Entity, Window};
use onyx_browse_ui::BrowseView;
use onyx_core::AbsPath;
use onyx_editor_ui::{EditorEvent, EditorView};
use onyx_workbench::TabContent;
use onyx_workbench_ui::TabState;

use super::Files;
use crate::closing::Losses;
use crate::tab::TabView;

impl Files {
    /// Shows a file in the editor, in the tab that has it or in a new one.
    pub(crate) fn edit(&mut self, file: AbsPath, window: &mut Window, cx: &mut Context<Self>) {
        // Two editors for one file would overwrite each other.
        let content = TabContent::File(file);
        let mut open = self.tabs(cx).into_iter();
        let open = open.find(|tab| tab.read(cx).content(cx) == content);
        match open {
            Some(tab) => self.show(&tab, window, cx),
            None => self.open_in_front(&content, window, cx),
        }
    }

    /// Shows the chosen file in the editor. Nothing happens for a folder.
    pub(crate) fn edit_chosen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = self.view(cx).map(|view| view.read(cx));
        let view = view.filter(|view| !view.is_naming());
        if let Some(file) = view.and_then(BrowseView::chosen_file) {
            self.edit(file, window, cx);
        }
    }

    /// Brings a tab to the front.
    pub(crate) fn show(
        &mut self,
        tab: &Entity<TabView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.change(window, cx, |workspace| {
            if let Some(spot) = workspace.find(|other| other == tab) {
                workspace.focus(spot.pane);
                workspace.focused_mut().tabs.select(spot.position);
            }
        });
    }

    /// Every tab, in every pane.
    pub(crate) fn tabs(&self, cx: &App) -> Vec<Entity<TabView>> {
        let panes = self.workspace.read(cx).workspace().panes();
        panes.flat_map(|pane| pane.tabs.iter()).cloned().collect()
    }

    pub(super) fn on_editor_event(
        &mut self,
        _: &Entity<EditorView>,
        event: &EditorEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            EditorEvent::UnsavedChanged => self.workspace.update(cx, |_, cx| cx.notify()),
            EditorEvent::OtherAppWanted(file) => cx.open_with_system(file.as_path()),
        }
    }
}

/// What would be lost if these tabs closed now.
pub(crate) fn losses(tabs: &[Entity<TabView>], cx: &App) -> Losses {
    let mut losses = Losses::default();
    for tab in tabs {
        let label = tab.read(cx).label(None, cx);
        match label.state {
            TabState::Idle => {}
            TabState::Unsaved => losses.unsaved.push(label.title),
            TabState::Running => losses.running.push(label.title),
        }
    }
    losses
}
