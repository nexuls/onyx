//! The frame of the main window: the sidebar, and the panes beside it.
//!
//! There is no title bar, and each pane has a status bar of its own. Everything lies on
//! one base layer: the sidebar directly, and the panes as cards. The shell decides only
//! where things go. What fills the areas comes from the slices.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Focusable as _, Subscription, Window};
use onyx_appearance_ui::AppearanceModel;
use onyx_apps::AppService;
use onyx_core::AbsPath;
use onyx_git_ui::Repositories;
use onyx_places_ui::PlacesView;
use onyx_terminal::Program;
use onyx_transfer_ui::{Settled, TransferModel, TransferView};
use onyx_trash::Source;
use onyx_updates_ui::UpdateModel;
use onyx_workbench::{Sidebar, TabContent, Workspace};

use self::dialog::Dialog;
use self::foot::{Foot, Sources};
use self::geode_folder::Geode;
use self::passage::Passage;
use self::small::Small;
use self::stage::Stage;
use self::status_bar::Bars;
use self::updates::Updates;
use crate::files::{Files, Place, Supplies};
use crate::memory::Memory;
use crate::own_app::OwnApp;
use crate::settings::Page;
use crate::start;
use crate::terminal::Terminal;

mod apps;
mod chrome;
mod closing;
mod commands;
mod dialog;
mod foot;
mod geode;
mod geode_folder;
mod geode_menu;
mod geode_picker;
mod geode_sidebar;
mod passage;
mod places;
mod properties;
mod quick;
mod render;
mod repositories;
mod shrunk;
mod side_menu;
mod sidebar;
mod small;
mod stage;
mod status_bar;
mod switcher;
mod transfers;
mod tree;
mod updates;

pub(crate) use self::updates::after_end;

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
    pub(crate) updates: Entity<UpdateModel>,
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
    /// The way from one of them to the next.
    passage: Passage,
    /// What runs in the tabs that are terminals.
    program: Program,
    places: Entity<PlacesView>,
    transfers: Entity<TransferModel>,
    trash: Source,
    terminal: Terminal,
    apps: OwnApp,
    /// Those that a tab or a tree shows something of.
    repositories: Entity<Repositories>,
    home: Option<AbsPath>,
    /// Shows the jobs above everything else, and asks about them.
    questions: Entity<TransferView>,
    /// The lines at the bottom of the panes.
    bars: Bars,
    sidebar: Sidebar,
    /// The line at the bottom of it.
    foot: Entity<Foot>,
    memory: Entity<Memory>,
    /// How far the sidebar is open at the moment, from 0 to 1.
    sidebar_shown: f32,
    /// Lies over everything else.
    dialog: Option<Dialog>,
    /// A film that has all of the window or the screen.
    stage: Option<Stage>,
    /// A film that goes on in a corner.
    small: Small,
    updates: Updates,
    /// Where the settings were left.
    settings_page: Page,
    #[allow(dead_code, reason = "kept because dropping them ends them")]
    file_events: [Subscription; 2],
    _subscriptions: [Subscription; 9],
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
            updates,
        } = models;
        let apps = OwnApp::new(apps, memory.read(cx).apps().clone());
        let questions = cx.new(|cx| TransferView::new(transfers.clone(), window, cx));
        Self::ask_before_closing(window, cx);
        let chrome = chrome::chrome(&cx.weak_entity(), Place::Explorer);
        let files = cx.new(|cx| {
            let supplies = Supplies {
                home: home.clone(),
                memory: memory.clone(),
                shell: program.clone(),
                repositories: repositories.clone(),
                apps: apps.clone(),
            };
            Files::new(Place::Explorer, tabs, supplies, chrome, window, cx)
        });
        files.update(cx, |files, cx| files.focus(window, cx));
        let place_events = cx.subscribe_in(&places, window, Self::on_place_event);
        // Whatever had the keys may vanish: a closed sidebar, or the header of a
        // folder that became empty. Without this no key would work any more.
        let focus_lost = cx.on_focus_lost(window, |shell, window, cx| {
            shell.focus_top(window, cx);
        });
        let bars = Bars::new(repositories.clone(), questions.clone(), cx);
        let sources = Sources {
            appearance: appearance.clone(),
            places: places.clone(),
            transfers: transfers.clone(),
            questions: questions.clone(),
            bell: bars.bell.clone(),
            repositories: repositories.clone(),
        };
        let mut shell = Self {
            foot: Foot::below(cx.weak_entity(), sources, cx),
            file_events: Self::hear(&files, window, cx),
            _subscriptions: [
                place_events,
                focus_lost,
                // Whatever had the keys before the question may be gone.
                cx.subscribe_in(&questions, window, |shell, _, _: &Settled, window, cx| {
                    shell.focus_top(window, cx);
                }),
                cx.observe_window_bounds(window, |shell, window, cx| {
                    if !shell.note_full_screen(window, cx) {
                        let size = start::size_of(window);
                        shell
                            .memory
                            .update(cx, |memory, cx| memory.remember_window(size, cx));
                    }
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
            ],
            explorer: files.clone(),
            files,
            geode: None,
            geodes: Vec::new(),
            passage: Passage::over(window, cx),
            program,
            places,
            transfers,
            trash,
            terminal,
            apps,
            bars,
            repositories,
            home,
            questions,
            appearance,
            sidebar_shown: f32::from(memory.read(cx).sidebar().is_open()),
            sidebar: memory.read(cx).sidebar(),
            memory,
            dialog: None,
            stage: None,
            small: Small::default(),
            updates: Updates::new(updates, window, cx),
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
            // The explorer was never on screen, so nothing leaves it.
            self.passage = Passage::over(window, cx);
            self.bars.forget_left();
        }
        self.note_current(cx);
    }

    /// Gives the keys to what lies on top.
    fn focus_top(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.questions.read(cx).asks() {
            window.focus(&self.questions.focus_handle(cx), cx);
        } else if !self.focus_stage(window, cx) && !self.focus_dialog(window, cx) {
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
