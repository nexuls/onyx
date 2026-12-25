//! The menu of the right mouse button: what can be done with the chosen files,
//! or with the folder if none is chosen.
//!
//! It holds commands of several slices, which know nothing of each other.

use gpui_kit::assets::IconName;
use gpui_kit::component::menu::PopupMenu;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, WeakEntity, Window};
use onyx_apps_ui::OpenWith;
use onyx_browse_ui::{BrowseView, Open, OpenInNewTab, Refresh, Rename, SelectAll};
use onyx_editor_ui::EditText;
use onyx_geode_ui::{OpenInGeode, OpenLine, RenameLine, TreeView};
use onyx_places_ui::TogglePin;
use onyx_terminal_ui::OpenShell;
use onyx_transfer_ui::{
    Copy, CreateLink, Cut, DeleteForGood, Duplicate, MoveToTrash, NewFile, NewFolder, Paste,
    PasteAsLinks,
};

use crate::memory::Memory;

/// Fills the menu of one folder view. `memory` knows what is pinned.
pub(crate) fn fill(
    view: WeakEntity<BrowseView>,
    memory: Entity<Memory>,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu {
    move |menu, _, cx| {
        let Some(view) = view.upgrade() else {
            return menu;
        };
        let view = view.read(cx);
        let pins = memory.read(cx).pins();
        match view.chosen() {
            Some(items) => {
                let folder = view.chosen_folder();
                let folder = folder.map(|folder| Folder {
                    pinned: pins.contains(&folder),
                });
                about_items(menu, items.count(), folder, view.chosen_file().is_some())
            }
            None => about_folder(menu, pins.contains(view.folder())),
        }
    }
}

/// Fills the menu of the tree in Geode.
pub(crate) fn fill_tree(
    tree: WeakEntity<TreeView>,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu {
    move |menu, _, cx| {
        let Some(tree) = tree.upgrade() else {
            return menu;
        };
        let tree = tree.read(cx);
        let (chosen, file) = (tree.chosen().is_some(), tree.chosen_file().is_some());
        let menu = menu.when(file, |menu| {
            menu.menu_with_icon("Open", IconName::ExternalLink, Box::new(OpenLine))
                .when(onyx_apps::CAN_BE_LISTED, with_apps)
                .menu_with_icon("Edit as text", IconName::FilePen, Box::new(EditText))
                .separator()
        });
        let menu = menu
            .menu_with_icon("New folder", IconName::FolderPlus, Box::new(NewFolder))
            .menu_with_icon("New empty file", IconName::FilePlus, Box::new(NewFile));
        let menu = with_terminal(menu)
            .when(chosen && !file, with_geode)
            .separator();
        let paste = IconName::ClipboardPaste;
        if chosen {
            menu.menu_with_icon("Cut", IconName::Scissors, Box::new(Cut))
                .menu_with_icon("Copy", IconName::Copy, Box::new(Copy))
                .menu_with_icon("Paste", paste, Box::new(Paste))
                .menu_with_icon("Duplicate", IconName::CopyPlus, Box::new(Duplicate))
                .menu_with_icon("Rename", IconName::PencilLine, Box::new(RenameLine))
                .separator()
                .menu_with_icon("Move to the trash", IconName::Trash, Box::new(MoveToTrash))
                .menu_with_icon("Delete for good…", IconName::X, Box::new(DeleteForGood))
        } else {
            menu.menu_with_icon("Paste", paste, Box::new(Paste))
        }
    }
}

/// What matters about a folder that is chosen alone.
#[derive(Clone, Copy)]
struct Folder {
    pinned: bool,
}

fn with_pin(menu: PopupMenu, pinned: bool) -> PopupMenu {
    let label = if pinned {
        "Unpin from the sidebar"
    } else {
        "Pin to the sidebar"
    };
    menu.menu_with_icon(label, IconName::PanelLeft, Box::new(TogglePin))
}

fn with_geode(menu: PopupMenu) -> PopupMenu {
    menu.menu_with_icon("Open in Geode", IconName::Gem, Box::new(OpenInGeode))
}

fn with_terminal(menu: PopupMenu) -> PopupMenu {
    let icon = IconName::SquareTerminal;
    menu.menu_with_icon("Open a terminal here", icon, Box::new(OpenShell))
}

fn with_apps(menu: PopupMenu) -> PopupMenu {
    menu.menu_with_icon("Open with…", IconName::AppWindow, Box::new(OpenWith))
}

fn about_items(menu: PopupMenu, count: usize, folder: Option<Folder>, file: bool) -> PopupMenu {
    menu.when(count == 1, |menu| {
        menu.menu_with_icon("Open", IconName::ExternalLink, Box::new(Open))
            .when(onyx_apps::CAN_BE_LISTED, with_apps)
            .when(file, |menu| {
                menu.menu_with_icon("Edit as text", IconName::FilePen, Box::new(EditText))
            })
            .when_some(folder, |menu, folder| {
                let icon = IconName::Plus;
                let menu = menu.menu_with_icon("Open in a new tab", icon, Box::new(OpenInNewTab));
                with_terminal(with_geode(with_pin(menu, folder.pinned)))
            })
            .separator()
    })
    .when(count > 1 && onyx_apps::CAN_BE_LISTED, |menu| {
        with_apps(menu).separator()
    })
    .menu_with_icon("Cut", IconName::Scissors, Box::new(Cut))
    .menu_with_icon("Copy", IconName::Copy, Box::new(Copy))
    .menu_with_icon("Duplicate", IconName::CopyPlus, Box::new(Duplicate))
    .menu_with_icon("Create a link", IconName::Link, Box::new(CreateLink))
    .when(count == 1, |menu| {
        menu.menu_with_icon("Rename", IconName::PencilLine, Box::new(Rename))
    })
    .separator()
    .menu_with_icon("Move to the trash", IconName::Trash, Box::new(MoveToTrash))
    .menu_with_icon("Delete for good…", IconName::X, Box::new(DeleteForGood))
}

fn about_folder(menu: PopupMenu, pinned: bool) -> PopupMenu {
    let menu = menu
        .menu_with_icon("New folder", IconName::FolderPlus, Box::new(NewFolder))
        .menu_with_icon("New empty file", IconName::FilePlus, Box::new(NewFile))
        .separator()
        .menu_with_icon("Paste", IconName::ClipboardPaste, Box::new(Paste))
        .menu_with_icon("Paste as links", IconName::Link, Box::new(PasteAsLinks))
        .menu("Select everything", Box::new(SelectAll))
        .separator();
    with_terminal(with_geode(with_pin(menu, pinned))).menu_with_icon(
        "Refresh",
        IconName::RefreshCw,
        Box::new(Refresh),
    )
}
