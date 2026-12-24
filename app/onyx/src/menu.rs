//! The menu of the right mouse button: what can be done with the chosen files,
//! or with the folder if none is chosen.
//!
//! It holds commands of several slices, which know nothing of each other.

use gpui_kit::assets::IconName;
use gpui_kit::component::menu::PopupMenu;
use gpui_kit::prelude::*;
use gpui_kit::{Context, WeakEntity, Window};
use onyx_browse_ui::{BrowseView, Open, OpenInNewTab, Refresh, Rename, SelectAll};
use onyx_transfer_ui::{
    Copy, Cut, DeleteForGood, Duplicate, MoveToTrash, NewFile, NewFolder, Paste,
};

/// Fills the menu of one folder view.
pub(crate) fn fill(
    view: WeakEntity<BrowseView>,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu {
    move |menu, _, cx| {
        let Some(view) = view.upgrade() else {
            return menu;
        };
        let view = view.read(cx);
        match view.chosen() {
            Some(items) => about_items(menu, items.count(), view.chosen_folder().is_some()),
            None => about_folder(menu),
        }
    }
}

fn about_items(menu: PopupMenu, count: usize, is_folder: bool) -> PopupMenu {
    menu.when(count == 1, |menu| {
        menu.menu_with_icon("Open", IconName::ExternalLink, Box::new(Open))
            .when(is_folder, |menu| {
                menu.menu_with_icon("Open in a new tab", IconName::Plus, Box::new(OpenInNewTab))
            })
            .separator()
    })
    .menu_with_icon("Cut", IconName::Scissors, Box::new(Cut))
    .menu_with_icon("Copy", IconName::Copy, Box::new(Copy))
    .menu_with_icon("Duplicate", IconName::CopyPlus, Box::new(Duplicate))
    .when(count == 1, |menu| {
        menu.menu_with_icon("Rename", IconName::PencilLine, Box::new(Rename))
    })
    .separator()
    .menu_with_icon("Move to the trash", IconName::Trash, Box::new(MoveToTrash))
    .menu_with_icon("Delete for good…", IconName::X, Box::new(DeleteForGood))
}

fn about_folder(menu: PopupMenu) -> PopupMenu {
    menu.menu_with_icon("New folder", IconName::FolderPlus, Box::new(NewFolder))
        .menu_with_icon("New empty file", IconName::FilePlus, Box::new(NewFile))
        .separator()
        .menu_with_icon("Paste", IconName::ClipboardPaste, Box::new(Paste))
        .menu("Select everything", Box::new(SelectAll))
        .separator()
        .menu_with_icon("Refresh", IconName::RefreshCw, Box::new(Refresh))
}
