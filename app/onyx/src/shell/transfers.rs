//! Connects the commands that change files with the files on screen.
//!
//! The `browse` slice knows which files are chosen, the `transfer` slice what to
//! do with them. They meet here.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Window};
use onyx_core::{AbsPath, NameRules, NewName, NonEmpty};
use onyx_transfer::{Intent, Request};
use onyx_transfer_ui::{
    Copy, CreateLink, Cut, DeleteForGood, Duplicate, MoveToTrash, NewFile, NewFolder, Paste,
    PasteAsLinks, Redo, TransferEvent, TransferModel, Undo,
};
use onyx_ui::FileDrop;

use super::Shell;
use crate::files::{Files, FilesEvent};

impl Shell {
    /// Connects every command that changes files.
    pub(super) fn with_transfers<E: InteractiveElement>(frame: E, cx: &mut Context<Self>) -> E {
        /// Commands about the chosen files.
        macro_rules! about_chosen {
            ($frame:expr, $($action:ident => $run:expr;)*) => {
                $frame$(.on_action(cx.listener(|shell, _: &$action, _, cx| {
                    shell.with_chosen(cx, $run);
                })))*
            };
        }
        /// Commands about the folder on screen.
        macro_rules! about_folder {
            ($frame:expr, $($action:ident => $run:expr;)*) => {
                $frame$(.on_action(cx.listener(|shell, _: &$action, _, cx| {
                    let view = shell.files.read(cx).view(cx);
                    let Some(folder) = view.map(|view| view.read(cx).folder().clone()) else {
                        return;
                    };
                    #[allow(clippy::redundant_closure_call, reason = "gives it its types")]
                    shell.transfers.update(cx, |model, cx| ($run)(model, folder, cx));
                })))*
            };
        }
        type Model = TransferModel;
        let frame = about_chosen!(frame,
            Copy => |model, items, cx| model.put_on_clipboard(items, Intent::Copy, cx);
            Cut => |model, items, cx| model.put_on_clipboard(items, Intent::Move, cx);
            MoveToTrash => |model, items, cx| model.run(Request::Trash(items), cx);
            DeleteForGood => TransferModel::delete_for_good;
            Duplicate => |model, items, cx| {
                if let Some(into) = items.first().parent() {
                    model.run(Request::Copy { items, into }, cx);
                }
            };
            CreateLink => |model, items, cx| {
                if let Some(into) = items.first().parent() {
                    model.run(Request::Link { items, into }, cx);
                }
            };
        );
        let frame = about_folder!(frame,
            Paste => |model: &mut Model, folder, cx| model.paste(folder, cx);
            PasteAsLinks => |model: &mut Model, folder, cx| model.paste_links(folder, cx);
            NewFolder => |model: &mut Model, folder, cx| {
                if let Some(name) = name("New folder") {
                    model.run(Request::CreateFolder { folder, name }, cx);
                }
            };
            NewFile => |model: &mut Model, folder, cx| {
                if let Some(name) = name("New file") {
                    model.run(Request::CreateFile { folder, name }, cx);
                }
            };
        );
        frame
            .on_action(cx.listener(|shell, _: &Undo, _, cx| {
                shell.transfers.update(cx, Model::undo);
            }))
            .on_action(cx.listener(|shell, _: &Redo, _, cx| {
                shell.transfers.update(cx, Model::redo);
            }))
    }

    fn with_chosen(
        &self,
        cx: &mut Context<Self>,
        run: impl FnOnce(&mut TransferModel, NonEmpty<AbsPath>, &mut Context<TransferModel>),
    ) {
        let Some(view) = self.files.read(cx).view(cx).map(|view| view.read(cx)) else {
            return;
        };
        // Some keys pass through the field for a new name, and must not reach
        // the file while its name is being typed.
        if view.is_naming() {
            return;
        }
        if let Some(items) = view.chosen() {
            self.transfers.update(cx, |model, cx| run(model, items, cx));
        }
    }

    pub(super) fn on_transfer_event(
        &mut self,
        _: &Entity<TransferModel>,
        event: &TransferEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            TransferEvent::Arrived { paths, made } => {
                self.files
                    .update(cx, |files, cx| files.choose(paths, *made, cx));
            }
            TransferEvent::Finished => {
                self.files.update(cx, Files::refresh_if_not_live);
                self.refresh_trash(cx);
            }
            TransferEvent::ReadyToClose => window.remove_window(),
        }
    }

    pub(super) fn on_files_event(
        &mut self,
        _: &Entity<Files>,
        event: &FilesEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            FilesEvent::RenameWanted { item, name } => {
                let (item, name) = (item.clone(), name.clone());
                self.transfers.update(cx, |model, cx| {
                    model.run(Request::Rename { item, name }, cx);
                });
            }
            FilesEvent::FilesDropped { files, into } => self.drop_files(files, into, cx),
            FilesEvent::CloseWanted => self.close(window, cx),
        }
    }

    /// Puts files that were dropped anywhere in the window into a folder.
    pub(super) fn drop_files(&self, files: &FileDrop, into: &AbsPath, cx: &mut Context<Self>) {
        let (files, into) = (files.clone(), into.clone());
        self.transfers
            .update(cx, |model, cx| model.drop_files(files, into, cx));
    }

    /// Closes the window, unless jobs are running. Then the user is asked.
    pub(super) fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.may_close(cx) {
            window.remove_window();
        }
    }

    /// Whether the window can close now. If not, it asks.
    pub(super) fn may_close(&mut self, cx: &mut Context<Self>) -> bool {
        let busy = self.transfers.read(cx).is_busy();
        if busy {
            self.transfers.update(cx, TransferModel::leave);
        }
        !busy
    }
}

/// A name that every volume accepts.
fn name(text: &str) -> Option<NewName> {
    NewName::parse(text, NameRules::of_this_system()).ok()
}
