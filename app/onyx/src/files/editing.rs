//! Opens files as text, and knows what would be lost with a tab.

use gpui_kit::{App, AppContext as _, Context, Entity, Task, Window};
use onyx_browse_ui::BrowseView;
use onyx_core::AbsPath;
use onyx_editor::opens_as_text;
use onyx_editor_ui::{EditorEvent, EditorView};
use onyx_workbench::TabContent;
use onyx_workbench_ui::TabState;

use super::{Files, FilesEvent, Place};
use crate::closing::Losses;
use crate::tab::TabView;

impl Files {
    /// Opens a file as people expect: a text here, and anything else with its
    /// usual app. Which of them it is only the disk knows.
    pub(crate) fn open_file(&mut self, file: AbsPath, window: &Window, cx: &mut Context<Self>) {
        // The first of two clicks only wanted to look.
        self.peeking = Task::ready(());
        let looked = file.clone();
        let is_text = cx.background_spawn(async move { opens_as_text(&looked) });
        cx.spawn_in(window, async move |files, cx| {
            let is_text = is_text.await;
            // Fails when the window has closed.
            let _ = files.update_in(cx, |files, window, cx| {
                if is_text {
                    files.edit(file, window, cx);
                } else {
                    cx.open_with_system(file.as_path());
                }
            });
        })
        .detach();
    }

    /// Shows a file in the editor to stay: in the tab that has it, in place of one
    /// that only passes by, or in a new one.
    pub(crate) fn edit(&mut self, file: AbsPath, window: &mut Window, cx: &mut Context<Self>) {
        // Two editors for one file would overwrite each other.
        if let Some(tab) = self.tab_of(&file, cx) {
            Self::keep(&tab, cx);
            self.show(&tab, window, cx);
        } else {
            let mut content = TabView::passing(file, window, cx);
            content.keep();
            self.replace_passing(content, window, cx);
        }
    }

    /// The tab that has a file.
    pub(super) fn tab_of(&self, file: &AbsPath, cx: &App) -> Option<Entity<TabView>> {
        let has = |tab: &Entity<TabView>| {
            let editor = tab.read(cx).editor();
            editor.is_some_and(|editor| editor.read(cx).path() == file)
        };
        self.tabs(cx).into_iter().find(has)
    }

    /// Shows the chosen file in the editor. Nothing happens for a folder.
    pub(crate) fn edit_chosen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = self.view(cx).map(|view| view.read(cx));
        let view = view.filter(|view| !view.is_naming());
        if let Some(file) = view.and_then(BrowseView::chosen_file) {
            self.edit(file, window, cx);
        }
    }

    /// Texts go along with files that were moved or renamed.
    pub(crate) fn follow_moves(
        &self,
        moves: &[(AbsPath, AbsPath)],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for tab in self.tabs(cx) {
            let Some(editor) = tab.read(cx).editor().cloned() else {
                continue;
            };
            let old = editor.read(cx).path().clone();
            let new = moves.iter().fold(old.clone(), |path, (from, to)| {
                path.moved_along(from, to).unwrap_or(path)
            });
            if new != old {
                editor.update(cx, |editor, cx| editor.follow_to(new, window, cx));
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
