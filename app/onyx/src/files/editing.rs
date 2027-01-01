//! Opens files as text, follows those that move, and knows what would be lost with a tab.

use gpui_kit::{App, Context, Entity, Window};
use onyx_browse_ui::BrowseView;
use onyx_core::AbsPath;
use onyx_editor_ui::{EditorEvent, EditorView};
use onyx_web::Address;
use onyx_workbench_ui::TabState;

use super::Files;
use crate::closing::Losses;
use crate::own_app::View;
use crate::tab::TabView;

impl Files {
    /// Shows a file in the editor to stay, whatever it is.
    pub(crate) fn edit(&mut self, file: AbsPath, window: &mut Window, cx: &mut Context<Self>) {
        self.open_in(View::Text, file, window, cx);
        // Whoever wants to edit Markdown needs no page of it.
        if let Some(editor) = self.current(cx).read(cx).editor().cloned() {
            editor.update(cx, |editor, cx| editor.show_source(window, cx));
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
        for reader in self.readers(cx) {
            if let Some(text) = reader.read(cx).text().cloned()
                && let Some(new) = new_place(text.read(cx).path())
            {
                text.update(cx, |text, cx| text.follow_to(new, window, cx));
            }
        }
        for tab in self.tabs(cx) {
            let tab = tab.read(cx);
            let (editor, viewer) = (tab.editor().cloned(), tab.viewer().cloned());
            let (player, page) = (tab.player().cloned(), tab.web().cloned());
            if let Some(page) = page
                && let Some(new) = page.read(cx).file().and_then(|file| new_place(&file))
            {
                page.update(cx, |page, cx| page.go(Address::File(new), cx));
            }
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
            if let Some(player) = player
                && let Some(new) = new_place(player.read(cx).path())
            {
                player.update(cx, |player, cx| player.follow_to(new, cx));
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

    pub(crate) fn on_editor_event(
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
            EditorEvent::FolderWanted(folder) => self.show_folder(folder.clone(), window, cx),
            EditorEvent::LinkWanted(link) => self.follow_link(link.clone(), window, cx),
            EditorEvent::Saved => self.load_pages_with(&view.read(cx).path().clone(), cx),
            EditorEvent::PageWanted(file) => {
                self.open_in(View::Page, file.clone(), window, cx);
            }
            // It is in one, and only a reader offers this.
            EditorEvent::TabWanted => {}
            EditorEvent::OtherAppWanted(file) => cx.open_with_system(file.as_path()),
        }
    }
}

/// What would be lost if these tabs closed now.
pub(crate) fn losses(tabs: &[Entity<TabView>], cx: &App) -> Losses {
    let mut losses = Losses::default();
    for tab in tabs {
        let label = tab.read(cx).label(None, cx);
        if tab.read(cx).is_presenting(cx) {
            losses.talks.push(label.title);
            continue;
        }
        match label.state {
            TabState::Idle | TabState::Passing => {}
            TabState::Unsaved => losses.unsaved.push(label.title),
            TabState::Running => losses.running.push(label.title),
        }
    }
    losses
}
