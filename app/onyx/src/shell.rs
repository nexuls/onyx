//! The frame of the main window: the sidebar, and the panes beside it.
//!
//! There is no title bar and no status bar. Everything lies on one base layer:
//! the sidebar directly, and the panes as cards. The shell decides only where
//! things go. What fills the areas comes from the slices.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Focusable as _, Subscription, Window};
use onyx_appearance_ui::AppearanceModel;
use onyx_apps::AppService;
use onyx_core::AbsPath;
use onyx_places_ui::{PlaceEvent, PlacesView};
use onyx_terminal::Program;
use onyx_transfer::Request;
use onyx_transfer_ui::{Settled, TransferModel, TransferView};
use onyx_trash::Source;
use onyx_workbench::{Sidebar, TabContent, Workspace};

use self::dialog::Dialog;
use crate::files::Files;
use crate::memory::Memory;
use crate::settings::Page;
use crate::start;
use crate::terminal::Terminal;

mod apps;
mod chrome;
mod closing;
mod commands;
mod dialog;
mod render;
mod sidebar;
mod transfers;

/// What the slices keep in memory, made before the window.
pub(crate) struct Models {
    pub(crate) appearance: Entity<AppearanceModel>,
    pub(crate) places: Entity<PlacesView>,
    pub(crate) memory: Entity<Memory>,
    pub(crate) transfers: Entity<TransferModel>,
    /// Where to look for what was thrown away.
    pub(crate) trash: Source,
    pub(crate) terminal: Terminal,
    /// What runs in the tabs that are terminals.
    pub(crate) shell: Program,
    pub(crate) apps: Arc<dyn AppService>,
}

/// The root view of a window.
pub(crate) struct Shell {
    appearance: Entity<AppearanceModel>,
    files: Entity<Files>,
    places: Entity<PlacesView>,
    transfers: Entity<TransferModel>,
    trash: Source,
    terminal: Terminal,
    apps: Arc<dyn AppService>,
    home: Option<AbsPath>,
    /// Shows the jobs above everything else, and asks about them.
    questions: Entity<TransferView>,
    sidebar: Sidebar,
    memory: Entity<Memory>,
    /// How far the sidebar is open at the moment, from 0 to 1.
    sidebar_shown: f32,
    /// Lies over everything else.
    dialog: Option<Dialog>,
    /// Where the settings were left.
    settings_page: Page,
    _subscriptions: [Subscription; 10],
}

impl Shell {
    /// A window with these tabs. `home` is where `~` leads.
    pub(crate) fn new(
        models: Models,
        tabs: &Workspace<TabContent>,
        home: Option<AbsPath>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let Models {
            appearance,
            places,
            memory,
            transfers,
            trash,
            terminal,
            shell: program,
            apps,
        } = models;
        let questions = cx.new(|cx| TransferView::new(transfers.clone(), window, cx));
        // Whatever had the keys before the question may be gone.
        let settled = cx.subscribe_in(&questions, window, |shell, _, _: &Settled, window, cx| {
            shell.focus_top(window, cx);
        });
        let shell = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            let may_close = shell.update(cx, |shell, cx| shell.may_close(window, cx));
            may_close.unwrap_or(true)
        });
        let chrome = chrome::chrome(&cx.weak_entity());
        let files = cx.new(|cx| {
            let (home, memory) = (home.clone(), memory.clone());
            Files::new(tabs, home, memory, program, chrome, window, cx)
        });
        files.update(cx, |files, cx| files.focus(window, cx));
        let place_events = cx.subscribe_in(&places, window, Self::on_place_event);
        let file_changes = cx.observe(&files, |shell, files, cx| {
            let folder = files.read(cx).folder(cx);
            let places = &shell.places;
            places.update(cx, |places, cx| places.set_folder(&folder, cx));
            cx.notify();
        });
        // Whatever had the keys may vanish: a closed sidebar, or the header of a
        // folder that became empty. Without this no key would work any more.
        let focus_lost = cx.on_focus_lost(window, |shell, window, cx| {
            shell.focus_top(window, cx);
        });
        let sidebar = memory.read(cx).sidebar();
        Self {
            _subscriptions: [
                place_events,
                file_changes,
                focus_lost,
                settled,
                cx.observe_window_bounds(window, |shell, window, cx| {
                    let size = start::size_of(window);
                    shell
                        .memory
                        .update(cx, |memory, cx| memory.remember_window(size, cx));
                }),
                cx.observe(&transfers, |shell, transfers, cx| {
                    let cut = Rc::clone(transfers.read(cx).cut());
                    shell.files.update(cx, |files, cx| files.show_cut(&cut, cx));
                }),
                cx.observe_window_activation(window, |shell, window, cx| {
                    if window.is_window_active() {
                        shell.transfers.update(cx, |model, cx| model.check_cut(cx));
                    }
                }),
                cx.subscribe_in(&transfers, window, Self::on_transfer_event),
                cx.subscribe_in(&files, window, Self::on_files_event),
                cx.observe(&appearance, |_, _, cx| cx.notify()),
            ],
            files,
            places,
            transfers,
            trash,
            terminal,
            apps,
            home,
            questions,
            appearance,
            sidebar_shown: if sidebar.is_open() { 1.0 } else { 0.0 },
            sidebar,
            memory,
            dialog: None,
            settings_page: Page::default(),
        }
    }

    fn on_place_event(
        &mut self,
        _: &Entity<PlacesView>,
        event: &PlaceEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            PlaceEvent::Chosen(folder) => self.with_files(window, cx, |files, window, cx| {
                files.go_to(folder.clone(), window, cx);
            }),
            PlaceEvent::NewTabWanted(folder) => self.with_files(window, cx, |files, window, cx| {
                files.open_behind(folder.clone(), window, cx);
            }),
            PlaceEvent::Left => {
                self.with_files(window, cx, |files, window, cx| files.focus(window, cx));
            }
            PlaceEvent::FilesDropped { files, into } => self.drop_files(files, into, cx),
            PlaceEvent::FilesThrownAway(files) => {
                let request = Request::Trash(files.items.clone());
                self.transfers
                    .update(cx, |model, cx| model.run(request, cx));
            }
            PlaceEvent::TrashWanted => self.open_trash(window, cx),
            PlaceEvent::PinsChanged(pins) => {
                let pins = pins.clone();
                self.memory
                    .update(cx, |memory, cx| memory.remember_pins(pins, cx));
            }
        }
    }

    /// Gives the keys to what lies on top.
    fn focus_top(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.questions.read(cx).asks() {
            window.focus(&self.questions.focus_handle(cx), cx);
        } else if !self.focus_dialog(window, cx) {
            self.files.update(cx, |files, cx| files.focus(window, cx));
        }
    }

    /// Runs a command for the files, and shows them if they were covered. A
    /// question has to be answered first.
    fn with_files(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        run: impl FnOnce(&mut Files, &mut Window, &mut Context<Files>),
    ) {
        if self.questions.read(cx).asks() {
            return;
        }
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
        if self.questions.read(cx).asks() {
            return;
        }
        self.close_dialog(window, cx);
        if !self.sidebar.is_open() {
            self.toggle_sidebar(cx);
        }
        window.focus(&self.places.focus_handle(cx), cx);
    }
}

#[cfg(test)]
mod tests;
