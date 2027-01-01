//! The menu of the right mouse button: what can be done with the chosen files,
//! or with the folder if none is chosen.
//!
//! It holds commands of several slices, which know nothing of each other.

use gpui_kit::assets::IconName;
use gpui_kit::component::menu::PopupMenu;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, WeakEntity, Window};
use onyx_apps_ui::OpenWith;
use onyx_archive::{sounds_like_archive, sounds_like_package};
use onyx_archive_ui::{Compress, ExtractHere, ExtractToFolder, LookInside};
use onyx_browse_ui::{BrowseView, Open, OpenInNewTab, QuickPreview, Refresh, Rename, SelectAll};
use onyx_core::{AbsPath, NonEmpty};
use onyx_editor_ui::EditText;
use onyx_geode_ui::{OpenInGeode, OpenLine, RenameLine, TreeView};
use onyx_git_ui::{OpenInsight, OpenRepository, ShowHistory};
use onyx_places_ui::TogglePin;
use onyx_properties_ui::ShowProperties;
use onyx_terminal_ui::OpenShell;
use onyx_transfer_ui::{
    Copy, CreateLink, Cut, DeleteForGood, Duplicate, MoveToTrash, NewFile, NewFolder, Paste,
    PasteAsLinks,
};
use onyx_ui::{Logo, MenuCommands as _};
use onyx_web::is_page;

use crate::memory::Memory;
use crate::web::ViewAsPage;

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
        let chosen = view.chosen();
        let one = chosen.as_ref().is_none_or(|items| items.count() == 1);
        match chosen {
            Some(items) => {
                let folder = view.chosen_folder();
                let folder = folder.map(|folder| Folder {
                    pinned: pins.contains(&folder),
                });
                let file = view.chosen_file().map(|file| File {
                    page: is_page(&file),
                    inside: has_inside(&items),
                });
                let kind = Chosen {
                    folder,
                    file,
                    archives: are_archives(&items),
                };
                about_items(menu, items.count(), kind)
            }
            None => about_folder(menu, pins.contains(view.folder())),
        }
        .when(view.is_versioned(), |menu| {
            with_git(menu.separator().when(one, with_history))
        })
        .map(with_properties)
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
        let (chosen, file) = (tree.chosen().is_some(), tree.chosen_file());
        let page = file.as_ref().is_some_and(is_page);
        let file = file.is_some();
        let archives = tree.chosen().is_some_and(|items| are_archives(&items));
        let inside = tree.chosen().is_some_and(|items| has_inside(&items));
        let menu = menu.when(file, |menu| {
            menu.command("Open", IconName::SquareArrowOutUpRight, OpenLine)
                .when(onyx_apps::CAN_BE_LISTED, with_apps)
                .command("Edit as text", IconName::FilePen, EditText)
                .when(page, with_page)
                .when(inside, with_looking)
                .separator()
        });
        let menu = menu.when(archives, with_extracting);
        let menu = menu
            .command("New folder", IconName::FolderPlus, NewFolder)
            .command("New empty file", IconName::FilePlus, NewFile);
        let menu = with_terminal(menu)
            .when(chosen && !file, with_geode)
            .separator();
        let paste = IconName::ClipboardPaste;
        if chosen {
            menu.command("Cut", IconName::Scissors, Cut)
                .command("Copy", IconName::Copy, Copy)
                .command("Paste", paste, Paste)
                .command("Duplicate", IconName::CopyPlus, Duplicate)
                .command("Rename", IconName::TextCursorInput, RenameLine)
                .map(with_compressing)
                .separator()
                .command("Move to the trash", IconName::Trash, MoveToTrash)
                .risky_command("Delete for good…", IconName::Shredder, DeleteForGood)
        } else {
            menu.command("Paste", paste, Paste)
        }
        .when(tree.is_versioned(), |menu| {
            with_git(with_history(menu.separator()))
        })
        .map(with_properties)
    }
}

/// What is known of the chosen files.
#[derive(Clone, Copy)]
struct Chosen {
    /// The only one, if it is a folder.
    folder: Option<Folder>,
    /// The only one, if it is a file.
    file: Option<File>,
    /// Whether all of them can be unpacked, going by their names.
    archives: bool,
}

/// What matters about a file that is chosen alone.
#[derive(Clone, Copy)]
struct File {
    /// Whether it can also be seen as a page.
    page: bool,
    /// Whether it is an archive, or a file of a program that is one inside.
    inside: bool,
}

fn are_archives(items: &NonEmpty<AbsPath>) -> bool {
    items.iter().all(sounds_like_archive)
}

fn has_inside(items: &NonEmpty<AbsPath>) -> bool {
    let file = items.first();
    items.count() == 1 && (sounds_like_archive(file) || sounds_like_package(file))
}

/// Beside "Edit as text", so both ways are there, whichever "Open" takes.
fn with_page(menu: PopupMenu) -> PopupMenu {
    menu.command("View as a page", IconName::Globe, ViewAsPage)
}

fn with_looking(menu: PopupMenu) -> PopupMenu {
    menu.command("Look inside", IconName::FileArchive, LookInside)
}

fn with_extracting(menu: PopupMenu) -> PopupMenu {
    let folder = "Extract to a new folder";
    menu.command("Extract here", IconName::PackageOpen, ExtractHere)
        .command(folder, IconName::FolderInput, ExtractToFolder)
        .separator()
}

fn with_compressing(menu: PopupMenu) -> PopupMenu {
    menu.command("Compress…", IconName::Package, Compress)
}

/// What matters about a folder that is chosen alone.
#[derive(Clone, Copy)]
struct Folder {
    pinned: bool,
}

fn with_pin(menu: PopupMenu, pinned: bool) -> PopupMenu {
    let (label, icon) = if pinned {
        ("Unpin from the sidebar", IconName::PinOff)
    } else {
        ("Pin to the sidebar", IconName::Pin)
    };
    menu.command(label, icon, TogglePin)
}

fn with_geode(menu: PopupMenu) -> PopupMenu {
    menu.command("Open in Geode", Logo::Geode, OpenInGeode)
}

fn with_terminal(menu: PopupMenu) -> PopupMenu {
    let icon = IconName::SquareTerminal;
    menu.command("Open a terminal here", icon, OpenShell)
}

/// Not if several are chosen, since a history is about one.
fn with_history(menu: PopupMenu) -> PopupMenu {
    menu.command("Show history", IconName::RotateCcwClock, ShowHistory)
}

/// About the whole repository, whatever is chosen, so they are the last ones.
fn with_git(menu: PopupMenu) -> PopupMenu {
    let insight = IconName::ChartNoAxesCombined;
    menu.command("Open Git view", IconName::GitBranch, OpenRepository)
        .command("Git insight", insight, OpenInsight)
}

/// Always the last one, as everywhere.
fn with_properties(menu: PopupMenu) -> PopupMenu {
    let icon = IconName::Info;
    menu.separator().command("Properties", icon, ShowProperties)
}

fn with_apps(menu: PopupMenu) -> PopupMenu {
    menu.command("Open with…", IconName::AppWindow, OpenWith)
}

fn about_items(menu: PopupMenu, count: usize, kind: Chosen) -> PopupMenu {
    let Chosen {
        folder,
        file,
        archives,
    } = kind;
    menu.when(count == 1, |menu| {
        menu.command("Open", IconName::SquareArrowOutUpRight, Open)
            .command("Quick preview", IconName::Eye, QuickPreview)
            .when(onyx_apps::CAN_BE_LISTED, with_apps)
            .when_some(file, |menu, file| {
                menu.command("Edit as text", IconName::FilePen, EditText)
                    .when(file.page, with_page)
                    .when(file.inside, with_looking)
            })
            .when_some(folder, |menu, folder| {
                let menu = menu.command("Open in a new tab", IconName::SquarePlus, OpenInNewTab);
                with_terminal(with_geode(with_pin(menu, folder.pinned)))
            })
            .separator()
    })
    .when(count > 1 && onyx_apps::CAN_BE_LISTED, |menu| {
        with_apps(menu).separator()
    })
    .when(archives, with_extracting)
    .command("Cut", IconName::Scissors, Cut)
    .command("Copy", IconName::Copy, Copy)
    .command("Duplicate", IconName::CopyPlus, Duplicate)
    .command("Create a link", IconName::Link, CreateLink)
    .when(count == 1, |menu| {
        menu.command("Rename", IconName::TextCursorInput, Rename)
    })
    .map(with_compressing)
    .separator()
    .command("Move to the trash", IconName::Trash, MoveToTrash)
    .risky_command("Delete for good…", IconName::Shredder, DeleteForGood)
}

fn about_folder(menu: PopupMenu, pinned: bool) -> PopupMenu {
    let menu = menu
        .command("New folder", IconName::FolderPlus, NewFolder)
        .command("New empty file", IconName::FilePlus, NewFile)
        .separator()
        .command("Paste", IconName::ClipboardPaste, Paste)
        .command("Paste as links", IconName::Link, PasteAsLinks)
        .command("Select everything", IconName::ListChecks, SelectAll)
        .separator();
    with_terminal(with_geode(with_pin(menu, pinned))).command(
        "Refresh",
        IconName::RefreshCw,
        Refresh,
    )
}
