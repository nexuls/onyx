//! The frame of the main window: the sidebar, and the panes beside it.
//!
//! There is no title bar and no status bar. Everything lies on one base layer:
//! the sidebar directly, and the panes as cards. The shell decides only where
//! things go. What fills the areas comes from the slices.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Focusable as _, Subscription, Window};
use onyx_appearance_ui::AppearanceModel;
use onyx_core::AbsPath;
use onyx_places_ui::{PlaceEvent, PlacesView};
use onyx_workbench::Sidebar;

use self::dialog::Dialog;
use crate::files::Files;
use crate::memory::Memory;
use crate::settings::Page;

mod chrome;
mod commands;
mod dialog;
mod render;
mod sidebar;

/// The root view of a window.
pub(crate) struct Shell {
    appearance: Entity<AppearanceModel>,
    files: Entity<Files>,
    places: Entity<PlacesView>,
    sidebar: Sidebar,
    memory: Entity<Memory>,
    /// How far the sidebar is open at the moment, from 0 to 1.
    sidebar_shown: f32,
    /// Lies over everything else.
    dialog: Option<Dialog>,
    /// Where the settings were left.
    settings_page: Page,
    _subscriptions: [Subscription; 4],
}

impl Shell {
    /// A window with one tab. `home` is where `~` leads.
    pub(crate) fn new(
        appearance: Entity<AppearanceModel>,
        folder: AbsPath,
        home: Option<AbsPath>,
        places: Entity<PlacesView>,
        memory: Entity<Memory>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let chrome = chrome::chrome(&cx.weak_entity());
        let files = cx.new(|cx| Files::new(folder, home, memory.clone(), chrome, window, cx));
        files.update(cx, |files, cx| files.focus(window, cx));
        let place_events = cx.subscribe_in(&places, window, |shell, _, event, window, cx| {
            shell.with_files(window, cx, |files, window, cx| match event {
                PlaceEvent::Chosen(folder) => files.go_to(folder.clone(), window, cx),
                PlaceEvent::NewTabWanted(folder) => files.open_behind(folder.clone(), window, cx),
                PlaceEvent::Left => files.focus(window, cx),
            });
        });
        let file_changes = cx.observe(&files, |shell, files, cx| {
            let folder = files.read(cx).view(cx).read(cx).folder().clone();
            let places = &shell.places;
            places.update(cx, |places, cx| places.set_folder(&folder, cx));
            cx.notify();
        });
        // Whatever had the keys may vanish: a closed sidebar, or the header of a
        // folder that became empty. Without this no key would work any more.
        let focus_lost = cx.on_focus_lost(window, |shell, window, cx| {
            if !shell.focus_dialog(window, cx) {
                shell.files.update(cx, |files, cx| files.focus(window, cx));
            }
        });
        let sidebar = memory.read(cx).sidebar();
        Self {
            _subscriptions: [
                place_events,
                file_changes,
                focus_lost,
                cx.observe(&appearance, |_, _, cx| cx.notify()),
            ],
            files,
            places,
            appearance,
            sidebar_shown: if sidebar.is_open() { 1.0 } else { 0.0 },
            sidebar,
            memory,
            dialog: None,
            settings_page: Page::default(),
        }
    }

    /// Runs a command for the files, and shows them if they were covered.
    fn with_files(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        run: impl FnOnce(&mut Files, &mut Window, &mut Context<Files>),
    ) {
        self.close_dialog(window, cx);
        self.files.update(cx, |files, cx| run(files, window, cx));
    }

    pub(crate) fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.change_sidebar(cx, Sidebar::toggle);
    }

    /// Changes the sidebar, now and at the next start.
    fn change_sidebar(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Sidebar)) {
        change(&mut self.sidebar);
        let sidebar = self.sidebar;
        self.memory
            .update(cx, |memory, cx| memory.remember_sidebar(sidebar, cx));
        cx.notify();
    }

    pub(crate) fn focus_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_dialog(window, cx);
        if !self.sidebar.is_open() {
            self.toggle_sidebar(cx);
        }
        window.focus(&self.places.focus_handle(cx), cx);
    }
}

#[cfg(test)]
mod tests;
