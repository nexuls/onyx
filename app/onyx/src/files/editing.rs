//! Opens files as text, follows those that move, and knows what would be lost with a tab.

use gpui_kit::{App, Context, Entity, Window};
use onyx_browse_ui::BrowseView;
use onyx_core::AbsPath;
use onyx_editor_ui::{EditorEvent, EditorView};
use onyx_workbench::TabContent;
use onyx_workbench_ui::TabState;

use super::{Files, FilesEvent, Place};
use crate::closing::Losses;
use crate::own_app::View;
use crate::tab::TabView;

impl Files {
    /// Shows a file in the editor to stay, whatever it is.
    pub(crate) fn edit(&mut self, file: AbsPath, window: &mut Window, cx: &mut Context<Self>) {
        self.open_in(View::Text, file, window, cx);
    }

    /// Shows the chosen file in the editor. Nothing happens for a folder.
    pub(crate) fn edit_chosen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = self.view(cx).map(|view| view.read(cx));
        let view = view.filter(|view| !view.is_naming());
        if let Some(file) = view.and_then(BrowseView::chosen_file) {
            self.edit(file, window, cx);
        }
    }

    /// Texts and pictures go along with files that were moved or renamed.
    pub(crate) fn follow_moves(
        &self,
        moves: &[(AbsPath, AbsPath)],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let new_place = |old: &AbsPath| {
            let new = moves.iter().fold(old.clone(), |path, (from, to)| {
                path.moved_along(from, to).unwrap_or(path)
            });
            (new != *old).then_some(new)
        };
        for tab in self.tabs(cx) {
            let tab = tab.read(cx);
            let (editor, viewer) = (tab.editor().cloned(), tab.viewer().cloned());
            if let Some(editor) = editor
                && let Some(new) = new_place(editor.read(cx).path())
            {
                editor.update(cx, |editor, cx| editor.follow_to(new, window, cx));
            }
            if let Some(viewer) = viewer
                && let Some(new) = new_place(viewer.read(cx).path())
            {
                viewer.update(cx, |viewer, cx| viewer.follow_to(new, cx));
            }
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
        view: &Entity<EditorView>,
        event: &EditorEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            EditorEvent::UnsavedChanged => {
                // Whoever writes in a file wants to keep it.
                if view.read(cx).is_unsaved(cx) {
                    let mut tabs = self.tabs(cx).into_iter();
                    if let Some(tab) = tabs.find(|tab| tab.read(cx).editor() == Some(view)) {
                        Self::keep(&tab, cx);
                    }
                }
                self.workspace.update(cx, |_, cx| cx.notify());
            }
            EditorEvent::FolderWanted(folder) => match &self.place {
                Place::Explorer => {
                    self.open_in_front(&TabContent::Folder(folder.clone()), window, cx);
                }
                Place::Geode(_) => cx.emit(FilesEvent::FolderWanted(folder.clone())),
            },
            // Nobody follows links yet, and a text in a tab needs no other.
            EditorEvent::LinkWanted(_) | EditorEvent::TabWanted => {}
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
            TabState::Idle | TabState::Passing => {}
            TabState::Unsaved => losses.unsaved.push(label.title),
            TabState::Running => losses.running.push(label.title),
        }
    }
    losses
}
