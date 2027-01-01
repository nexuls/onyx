//! Connects the tree of Geode with the files, and the commands for files with what
//! is chosen: in the tree, or in the folder on screen.

use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::{App, Context, Entity, Focusable as _, Window};
use onyx_core::{AbsPath, NonEmpty};
use onyx_geode_ui::{TreeEvent, TreeView};
use onyx_git_ui::Subject;
use onyx_player_ui::SeenFilms;
use onyx_transfer::Request;
use onyx_web::is_page;
use onyx_workbench::SidePart;

use super::Shell;
use super::transfers::{make_file, make_folder};
use crate::own_app::View;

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
        if self.geode.is_some() {
            let tree = self.tree_in_front(cx)?;
            return tree.chosen().filter(|_| !tree.is_naming());
        }
        let view = self.files.read(cx).view(cx)?.read(cx);
        view.chosen().filter(|_| !view.is_naming())
    }

    /// Where new and pasted files go.
    pub(super) fn target(&self, cx: &App) -> Option<AbsPath> {
        if self.geode.is_some() {
            return Some(self.tree_in_front(cx)?.folder());
        }
        let view = self.files.read(cx).view(cx)?;
        Some(view.read(cx).folder().clone())
    }

    /// Shows the chosen file as text, whatever it is.
    pub(super) fn edit_chosen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(file) = self.chosen_file(cx) {
            self.with_files(window, cx, |files, window, cx| files.edit(file, window, cx));
        }
    }

    /// Shows the chosen file as a page, if it is one.
    pub(super) fn view_chosen_as_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(file) = self.chosen_file(cx).filter(is_page) {
            self.with_files(window, cx, |files, window, cx| {
                files.open_in(View::Page, file, window, cx);
            });
        }
    }

    /// The only file that is chosen, in the tree of Geode or in the folder on screen.
    fn chosen_file(&self, cx: &App) -> Option<AbsPath> {
        if self.geode.is_some() {
            let tree = self.tree_in_front(cx).filter(|tree| !tree.is_naming());
            tree.and_then(TreeView::chosen_file)
        } else {
            self.files.read(cx).chosen_file(cx)
        }
    }

    /// Shows the commits that changed what is chosen, or else the folder around it. While the
    /// keys are in the tabs, it is about the file that is open there.
    pub(super) fn show_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tree = self.tree_in_front(cx).filter(|tree| !tree.is_naming());
        let tree = tree.filter(|tree| tree.focus_handle(cx).contains_focused(window, cx));
        let subject = match tree {
            Some(tree) => {
                let file = tree.chosen_file().map(Subject::File);
                Some(file.unwrap_or_else(|| Subject::Folder(tree.folder())))
            }
            None => self.files.read(cx).subject(cx),
        };
        if let Some(subject) = subject {
            self.with_files(window, cx, |files, window, cx| {
                files.open_history(subject, window, cx);
            });
        }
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
            self.show_side(SidePart::Files, window, cx);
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
        SeenFilms::follow(moves, cx);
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
