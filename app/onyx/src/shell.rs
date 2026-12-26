//! The frame of the main window: the sidebar, and the panes beside it.
//!
//! There is no title bar, but a status bar at the bottom. Everything lies on one base
//! layer: the sidebar and the bar directly, and the panes as cards. The shell decides
//! only where things go. What fills the areas comes from the slices.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Focusable as _, ScrollHandle, Subscription, Window};
use onyx_appearance_ui::AppearanceModel;
use onyx_apps::AppService;
use onyx_core::AbsPath;
use onyx_git_ui::Repositories;
use onyx_places_ui::PlacesView;
use onyx_terminal::Program;
use onyx_transfer_ui::{Settled, TransferModel, TransferView};
use onyx_trash::Source;
use onyx_ui::Glide;
use onyx_workbench::{Sidebar, TabContent, Workspace};

use self::dialog::Dialog;
use self::geode_folder::Geode;
use self::status_bar::StatusBar;
use crate::files::{Files, Place};
use crate::memory::Memory;
use crate::settings::Page;
use crate::start;
use crate::terminal::Terminal;

mod apps;
mod chrome;
mod closing;
mod commands;
mod dialog;
mod geode;
mod geode_folder;
mod geode_heading;
mod geode_list;
mod geode_menu;
mod geode_sidebar;
mod places;
mod render;
mod repositories;
mod sidebar;
mod status_bar;
mod transfers;
mod tree;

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
    pub(crate) repositories: Entity<Repositories>,
}

/// The root view of a window.
pub(crate) struct Shell {
    appearance: Entity<AppearanceModel>,
    /// The tabs on screen: those of the explorer, or of Geode.
    files: Entity<Files>,
    /// Those of the explorer, which wait while Geode is on screen.
    explorer: Entity<Files>,
    /// The folder in Geode that is on screen, if the explorer is not.
    geode: Option<Geode>,
    /// All folders in Geode that were on screen since the start.
    geodes: Vec<Geode>,
    /// Where their tabs in the sidebar are scrolled to.
    geode_list: ScrollHandle,
    /// How far the current one of the two has appeared.
    arrival: Glide<f32>,
    /// What runs in the tabs that are terminals.
    program: Program,
    places: Entity<PlacesView>,
    transfers: Entity<TransferModel>,
    trash: Source,
    terminal: Terminal,
    apps: Arc<dyn AppService>,
    /// Those that a tab or a tree shows something of.
    repositories: Entity<Repositories>,
    home: Option<AbsPath>,
    /// Shows the jobs above everything else, and asks about them.
    questions: Entity<TransferView>,
    /// The line at the bottom.
    bar: Entity<StatusBar>,
    sidebar: Sidebar,
    memory: Entity<Memory>,
    /// How far the sidebar is open at the moment, from 0 to 1.
    sidebar_shown: f32,
    /// Lies over everything else.
    dialog: Option<Dialog>,
    /// Where the settings were left.
    settings_page: Page,
    #[allow(dead_code, reason = "kept because dropping them ends them")]
    file_events: [Subscription; 2],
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
            repositories,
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
            let (program, repositories) = (program.clone(), repositories.clone());
            Files::new(
                Place::Explorer,
                tabs,
                home,
                memory,
                program,
                repositories,
                chrome,
                window,
                cx,
            )
        });
        files.update(cx, |files, cx| files.focus(window, cx));
        let place_events = cx.subscribe_in(&places, window, Self::on_place_event);
        // Whatever had the keys may vanish: a closed sidebar, or the header of a
        // folder that became empty. Without this no key would work any more.
        let focus_lost = cx.on_focus_lost(window, |shell, window, cx| {
            shell.focus_top(window, cx);
        });
        let sidebar = memory.read(cx).sidebar();
        let mut shell = Self {
            file_events: Self::hear(&files, window, cx),
            _subscriptions: [
                place_events,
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
                    shell.show_cut(&cut, cx);
                }),
                cx.observe_window_activation(window, |shell, window, cx| {
                    if window.is_window_active() {
                        shell.transfers.update(cx, |model, cx| model.check_cut(cx));
                        if let Some(geode) = &shell.geode {
                            geode.look_again(cx);
                        }
                    }
                }),
                cx.subscribe_in(&transfers, window, Self::on_transfer_event),
                cx.observe(&appearance, |_, _, cx| cx.notify()),
                cx.subscribe_in(&repositories, window, Self::on_repositories_event),
                cx.observe(&repositories, |shell, repositories, cx| {
                    shell.remember_git(&repositories, cx);
                }),
            ],
            explorer: files.clone(),
            files,
            geode: None,
            geodes: Vec::new(),
            geode_list: ScrollHandle::new(),
            arrival: Glide::from(1.0, window, cx),
            program,
            places,
            transfers,
            trash,
            terminal,
            apps,
            bar: cx.new(|cx| StatusBar::new(repositories.clone(), questions.clone(), cx)),
            repositories,
            home,
            questions,
            appearance,
            sidebar_shown: if sidebar.is_open() { 1.0 } else { 0.0 },
            sidebar,
            memory,
            dialog: None,
            settings_page: Page::default(),
        };
        shell.go_on(window, cx);
        shell
    }

    /// Brings on screen what was there at the end.
    fn go_on(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let left = self.memory.read(cx).session().geodes.shown();
        if let Some(folder) = left.map(|geode| geode.folder.clone()) {
            self.enter_geode(&folder, window, cx);
        }
        self.note_current(cx);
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
}

#[cfg(test)]
mod tests;
