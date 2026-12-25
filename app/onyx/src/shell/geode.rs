//! Geode: one folder as a workspace, in place of the explorer.
//!
//! The name is of the plain stone that shows its crystals once it is opened. The
//! folder lies in the sidebar as a tree, and the tabs beside it hold its files.
//! These tabs are others than those of the explorer, which wait unchanged until
//! Geode is closed.

use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Focusable as _, Subscription, Window};
use onyx_core::{AbsPath, NonEmpty};
use onyx_geode_ui::{OpenInGeode, ToggleGeode, TreeEvent, TreeView};
use onyx_transfer::Request;
use onyx_ui::Glide;
use onyx_workbench::TabContent;

use super::closing::Leaving;
use super::transfers::{make_file, make_folder};
use super::{Shell, chrome};
use crate::files::{Files, Place};
use crate::menu;

/// What there is only while a folder is open in Geode.
pub(super) struct Geode {
    pub(super) tree: Entity<TreeView>,
    /// The tabs that come back afterwards.
    explorer: Entity<Files>,
    _events: Subscription,
}

impl Shell {
    /// Listens to the tabs that come on screen.
    pub(super) fn hear(
        files: &Entity<Files>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> [Subscription; 2] {
        [
            cx.observe(files, |shell, _, cx| shell.note_current(cx)),
            cx.subscribe_in(files, window, Self::on_files_event),
        ]
    }

    /// The sidebar marks what the current tab shows.
    fn note_current(&self, cx: &mut Context<Self>) {
        let files = self.files.read(cx);
        if let Some(geode) = &self.geode {
            let file = match files.current(cx).read(cx).content(cx) {
                TabContent::File(file) => Some(file),
                TabContent::Folder(_) | TabContent::Terminal(_) | TabContent::Start(_) => None,
            };
            geode.tree.update(cx, |tree, cx| tree.set_current(file, cx));
        } else {
            let folder = files.folder(cx);
            let places = &self.places;
            places.update(cx, |places, cx| places.set_folder(&folder, cx));
        }
        cx.notify();
    }

    /// The tabs of the explorer, wherever they are.
    pub(super) fn explorer(&self) -> &Entity<Files> {
        let below = self.geode.as_ref().map(|geode| &geode.explorer);
        below.unwrap_or(&self.files)
    }

    /// All tabs, also those that cannot be seen now.
    pub(super) fn all_files(&self) -> Vec<Entity<Files>> {
        let below = self.geode.as_ref().map(|geode| geode.explorer.clone());
        std::iter::once(self.files.clone()).chain(below).collect()
    }

    /// Opens a folder in Geode, as it was left there.
    pub(super) fn enter_geode(
        &mut self,
        folder: AbsPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.geode.is_some() {
            return;
        }
        let memory = self.memory.clone();
        let left = memory.update(cx, |memory, cx| memory.enter_geode(folder.clone(), cx));
        let tree = cx.new(|cx| {
            let mut tree = TreeView::new(folder.clone(), left.unfolded, window, cx);
            tree.set_menu(menu::fill_tree(cx.weak_entity()));
            tree.set_cut(Rc::clone(self.transfers.read(cx).cut()), cx);
            tree
        });
        let chrome = chrome::chrome(&cx.weak_entity());
        let files = cx.new(|cx| {
            let (home, program) = (self.home.clone(), self.program.clone());
            let place = Place::Geode(folder);
            Files::new(place, &left.tabs, home, memory, program, chrome, window, cx)
        });
        let geode = Geode {
            _events: cx.subscribe_in(&tree, window, Self::on_tree_event),
            tree: tree.clone(),
            explorer: self.show_files(files, window, cx),
        };
        self.geode = Some(geode);
        self.note_current(cx);
        // Nothing is open yet, so the first keys choose a file.
        let current = self.files.read(cx).current(cx).read(cx).content(cx);
        if matches!(current, TabContent::Start(_)) && self.sidebar.is_open() {
            window.focus(&tree.focus_handle(cx), cx);
        }
    }

    /// Goes back to the explorer, whatever is lost with the tabs of Geode.
    pub(super) fn leave_geode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(geode) = self.geode.take() {
            self.show_files(geode.explorer, window, cx);
            self.memory.update(cx, |memory, cx| memory.leave_geode(cx));
            self.note_current(cx);
        }
    }

    /// Puts other tabs on screen, and hands back those that were there.
    fn show_files(
        &mut self,
        files: Entity<Files>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<Files> {
        self.file_events = Self::hear(&files, window, cx);
        self.arrival = Glide::from(0.0, window, cx);
        files.update(cx, |files, cx| files.focus(window, cx));
        std::mem::replace(&mut self.files, files)
    }

    /// Goes back to the explorer, but asks first if something would be lost.
    pub(super) fn close_geode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.geode.is_some() && !self.ask_before(Leaving::Geode, window, cx) {
            self.leave_geode(window, cx);
        }
    }

    fn on_tree_event(
        &mut self,
        _: &Entity<TreeView>,
        event: &TreeEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            TreeEvent::FileOpened(file) => self.with_files(window, cx, |_, window, cx| {
                Files::open_file(file.clone(), window, cx);
            }),
            TreeEvent::NewFileWanted(folder) => {
                let folder = folder.clone();
                self.transfers
                    .update(cx, |model, cx| make_file(model, folder, cx));
            }
            TreeEvent::NewFolderWanted(folder) => {
                let folder = folder.clone();
                self.transfers
                    .update(cx, |model, cx| make_folder(model, folder, cx));
            }
            TreeEvent::RenameWanted { item, name } => {
                let (item, name) = (item.clone(), name.clone());
                self.transfers.update(cx, |model, cx| {
                    model.run(Request::Rename { item, name }, cx);
                });
            }
            TreeEvent::FilesDropped { files, into } => self.drop_files(files, into, cx),
            TreeEvent::FoldsChanged => {
                if let Some(geode) = &self.geode {
                    let unfolded = geode.tree.read(cx).unfolded();
                    self.memory
                        .update(cx, |memory, cx| memory.remember_folds(unfolded, cx));
                }
            }
            TreeEvent::Left => {
                self.with_files(window, cx, |files, window, cx| files.focus(window, cx));
            }
        }
    }

    /// What the commands for files act on: what is chosen in the tree, or in the
    /// folder on screen.
    pub(super) fn chosen(&self, cx: &Context<Self>) -> Option<NonEmpty<AbsPath>> {
        // Some keys pass through the field for a new name, and must not reach
        // the file while its name is being typed.
        if let Some(geode) = &self.geode {
            let tree = geode.tree.read(cx);
            return tree.chosen().filter(|_| !tree.is_naming());
        }
        let view = self.files.read(cx).view(cx)?.read(cx);
        view.chosen().filter(|_| !view.is_naming())
    }

    /// Where new and pasted files go.
    pub(super) fn target(&self, cx: &Context<Self>) -> Option<AbsPath> {
        if let Some(geode) = &self.geode {
            return Some(geode.tree.read(cx).folder());
        }
        let view = self.files.read(cx).view(cx)?;
        Some(view.read(cx).folder().clone())
    }

    /// Shows the chosen file as text, whatever it is.
    pub(super) fn edit_chosen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tree = self.geode.as_ref().map(|geode| geode.tree.read(cx));
        let file = tree.filter(|tree| !tree.is_naming());
        let file = file.and_then(TreeView::chosen_file);
        let in_tree = self.geode.is_some();
        self.with_files(window, cx, |files, window, cx| match file {
            Some(file) => files.edit(file, window, cx),
            None if in_tree => {}
            None => files.edit_chosen(window, cx),
        });
    }

    /// Goes to a folder in the tree.
    pub(super) fn show_in_tree(
        &mut self,
        folder: &AbsPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(geode) = &self.geode {
            let folder = folder.clone();
            geode
                .tree
                .update(cx, |tree, cx| tree.choose(folder, false, cx));
            self.focus_sidebar(window, cx);
        }
    }

    pub(super) fn show_cut(&self, cut: &Rc<HashSet<AbsPath>>, cx: &mut Context<Self>) {
        for files in self.all_files() {
            files.update(cx, |files, cx| files.show_cut(cut, cx));
        }
        if let Some(geode) = &self.geode {
            let cut = Rc::clone(cut);
            geode.tree.update(cx, |tree, cx| tree.set_cut(cut, cx));
        }
    }

    /// Everything that shows a file finds it again after it was moved.
    pub(super) fn follow_moves(
        &self,
        moves: &[(AbsPath, AbsPath)],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // First the tree, which else would look for the new path of the text.
        if let Some(geode) = &self.geode {
            geode.tree.update(cx, |tree, cx| {
                for (from, to) in moves {
                    tree.follow_move(from, to, cx);
                }
            });
        }
        for files in self.all_files() {
            files.update(cx, |files, cx| files.follow_moves(moves, window, cx));
        }
    }

    pub(super) fn with_geode<E: InteractiveElement>(frame: E, cx: &mut Context<Self>) -> E {
        frame
            .on_action(cx.listener(|shell, _: &ToggleGeode, window, cx| {
                if shell.questions.read(cx).asks() {
                    return;
                }
                shell.close_dialog(window, cx);
                if shell.geode.is_some() {
                    shell.close_geode(window, cx);
                } else {
                    let folder = shell.files.read(cx).folder(cx);
                    shell.enter_geode(folder, window, cx);
                }
            }))
            .on_action(cx.listener(|shell, _: &OpenInGeode, window, cx| {
                let folder = shell.folder_in_question(window, cx);
                shell.enter_geode(folder, window, cx);
            }))
    }
}
