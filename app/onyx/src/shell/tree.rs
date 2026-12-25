//! Connects the tree of Geode with the files, and the commands for files with what
//! is chosen: in the tree, or in the folder on screen.

use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::{Context, Entity, Window};
use onyx_core::{AbsPath, NonEmpty};
use onyx_geode_ui::{TreeEvent, TreeView};
use onyx_transfer::Request;

use super::Shell;
use super::transfers::{make_file, make_folder};
use crate::files::Files;

impl Shell {
    pub(super) fn on_tree_event(
        &mut self,
        tree: &Entity<TreeView>,
        event: &TreeEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            TreeEvent::FilePeeked(file) => self.with_files(window, cx, |files, window, cx| {
                files.peek(file.clone(), window, cx);
            }),
            TreeEvent::FileOpened(file) => self.with_files(window, cx, |files, window, cx| {
                files.open_file(file.clone(), window, cx);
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
                let tree = tree.read(cx);
                let (folder, unfolded) = (tree.root().clone(), tree.unfolded());
                self.memory.update(cx, |memory, cx| {
                    memory.remember_folds(&folder, unfolded, cx);
                });
            }
            TreeEvent::BranchPressed => {
                self.with_files(window, cx, Files::open_repository);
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
        for geode in &self.geodes {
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
        for geode in &self.geodes {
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
}
