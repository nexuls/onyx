//! Connects the commands that change files with the files on screen.
//!
//! The `browse` slice knows which files are chosen, the `transfer` slice what to
//! do with them. They meet here.

use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, Window};
use onyx_core::{AbsPath, NameRules, NewName, NonEmpty};
use onyx_player_ui::PlayerEvent;
use onyx_transfer::{Intent, Request, Settings};
use onyx_transfer_ui::{
    Copy, CreateLink, Cut, DeleteForGood, Duplicate, MoveToTrash, NewFile, NewFolder, Paste,
    PasteAsLinks, Redo, TransferEvent, TransferModel, Undo,
};
use onyx_ui::{ActiveSettings as _, FileDrop};

use super::Shell;
use super::closing::Leaving;
use super::properties::Back;
use crate::files::{Files, FilesEvent};
use crate::settings::Page;

type Model = TransferModel;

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
                    let Some(folder) = shell.target(cx) else {
                        return;
                    };
                    #[allow(clippy::redundant_closure_call, reason = "gives it its types")]
                    shell.transfers.update(cx, |model, cx| ($run)(model, folder, cx));
                })))*
            };
        }
        let frame = about_chosen!(frame,
            Copy => |model, items, cx| model.put_on_clipboard(items, Intent::Copy, cx);
            Cut => |model, items, cx| model.put_on_clipboard(items, Intent::Move, cx);
            MoveToTrash => TransferModel::throw_away;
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
            PasteAsLinks => |model: &mut Model, folder, cx| model.paste_links(folder, cx);
            NewFolder => make_folder;
            NewFile => make_file;
        );
        frame
            .on_action(cx.listener(|shell, _: &Paste, _, cx| {
                let folder = shell.target(cx);
                // What was copied in an archive has no files yet.
                let folder = folder.filter(|folder| !shell.paste_from_archive(folder, cx));
                if let Some(folder) = folder {
                    shell
                        .transfers
                        .update(cx, |model, cx| model.paste(folder, cx));
                }
            }))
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
        if let Some(items) = self.chosen(cx) {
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
                if let Some(geode) = &self.geode {
                    if let Some(last) = paths.last().cloned() {
                        geode
                            .tree
                            .update(cx, |tree, cx| tree.choose(last, *made, cx));
                    }
                } else {
                    self.files
                        .update(cx, |files, cx| files.choose(paths, *made, cx));
                }
            }
            TransferEvent::Moved(moves) => self.follow_moves(moves, window, cx),
            TransferEvent::Finished => {
                for files in self.all_files() {
                    files.update(cx, |files, cx| {
                        files.refresh_if_not_live(cx);
                        files.refresh_asides(window, cx);
                    });
                }
                self.repositories
                    .update(cx, |repositories, cx| repositories.look_again(cx));
                self.refresh_trash(cx);
                self.refresh_properties(window, cx);
            }
            TransferEvent::LongJobEnded { title } => {
                let is_wanted = cx.settings::<Settings>().tells_desktop;
                if is_wanted && !window.is_window_active() {
                    tell_desktop(title.clone(), cx);
                }
            }
            // There may be unsaved texts as well.
            TransferEvent::ReadyToClose => self.close(window, cx),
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
            FilesEvent::TabWanted(tab) => {
                window.activate_window();
                self.show_tab(tab, window, cx);
            }
            FilesEvent::TabCloseDoubted(tab) => {
                self.ask_before(Leaving::Tab(tab.clone()), window, cx);
            }
            FilesEvent::LookWanted => self.show_quick_preview(window, cx),
            FilesEvent::FolderWanted(folder) => self.show_in_tree(folder, window, cx),
            FilesEvent::PropertiesWanted(wanted) => {
                self.change_properties(wanted, Back::ToTheFiles, window, cx);
            }
            FilesEvent::FilmWants(film, event) => match event {
                PlayerEvent::ExtentWanted(extent) => self.give_room(film, *extent, window, cx),
                PlayerEvent::StepWanted(way) => self.step_from_film(*way, cx),
                PlayerEvent::LookWanted => self.show_film(film, window, cx),
                // Those in a tab tell the tabs, and others stay with their file.
                PlayerEvent::FileChanged => {}
                PlayerEvent::KeysLeft => self.files.update(cx, |it, cx| it.focus(window, cx)),
            },
            FilesEvent::ArchiveWants(event) => self.on_archive_event(event, cx),
            FilesEvent::FilmLeft(film) => self.make_small(film, window, cx),
            FilesEvent::BrowserSettingsWanted => {
                self.open_settings(Some(Page::Browser), window, cx);
            }
            FilesEvent::CloseWanted => match &self.geode {
                Some(geode) => self.close_geode(&geode.folder.clone(), window, cx),
                None => self.close(window, cx),
            },
        }
    }

    /// Puts files that were dropped anywhere in the window into a folder.
    pub(super) fn drop_files(&self, files: &FileDrop, into: &AbsPath, cx: &mut Context<Self>) {
        let (files, into) = (files.clone(), into.clone());
        self.transfers
            .update(cx, |model, cx| model.drop_files(files, into, cx));
    }
}

/// The desktop may take a moment to answer, and may have no notifications at all.
fn tell_desktop(title: String, cx: &App) {
    cx.background_spawn(async move {
        if let Err(error) = onyx_platform::notify(&title) {
            log::warn!("the desktop could not be told: {error}");
        }
    })
    .detach();
}

pub(super) fn make_folder(model: &mut Model, folder: AbsPath, cx: &mut Context<Model>) {
    if let Some(name) = name("New folder") {
        model.run(Request::CreateFolder { folder, name }, cx);
    }
}

pub(super) fn make_file(model: &mut Model, folder: AbsPath, cx: &mut Context<Model>) {
    if let Some(name) = name("New file") {
        model.run(Request::CreateFile { folder, name }, cx);
    }
}

/// A name that every volume accepts.
fn name(text: &str) -> Option<NewName> {
    NewName::parse(text, NameRules::of_this_system()).ok()
}
