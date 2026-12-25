//! The button that opens one more folder in Geode, and its menu.

use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu};
use gpui_kit::prelude::*;
use gpui_kit::{Context, PathPromptOptions, WeakEntity, Window};
use onyx_core::AbsPath;
use onyx_ui::{Logo, MenuCommands as _, menu_row};

use super::Shell;
use crate::tab::name_of;

/// So many closed folders are offered.
const OFFERED: usize = 8;

impl Shell {
    /// Opens one more folder.
    pub(super) fn add_geode(cx: &Context<Self>) -> impl IntoElement + use<> {
        let shell = cx.weak_entity();
        Button::new("add-geode")
            .ghost()
            .xsmall()
            .flex_none()
            .icon(IconName::Plus)
            .accessibility_label("Open another folder in Geode")
            .tooltip("Open another folder in Geode")
            .dropdown_menu(move |menu, _, cx| fill(menu, &shell, cx))
    }

    /// Lets the user choose a folder in the dialog of the system.
    fn choose_geode(window: &Window, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open in Geode".into()),
        });
        cx.spawn_in(window, async move |shell, cx| {
            // The dialog is gone without an answer when Onyx closes.
            let Ok(chosen) = chosen.await else {
                return;
            };
            // Fails when the window has closed.
            let _ = shell.update_in(cx, |shell, window, cx| match chosen {
                Ok(paths) => {
                    let path = paths.into_iter().flatten().next();
                    if let Some(folder) = path.and_then(|path| AbsPath::parse(path).ok()) {
                        shell.enter_geode(&folder, window, cx);
                    }
                }
                Err(error) => shell.transfers.update(cx, |model, cx| {
                    model.report("No folder can be chosen here", format!("{error}."), cx);
                }),
            });
        })
        .detach();
    }
}

/// The folders that were closed last, and any other.
fn fill(menu: PopupMenu, shell: &WeakEntity<Shell>, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let Some(this) = shell.upgrade() else {
        return menu;
    };
    let left = this.read(cx).memory.read(cx).session().geodes.left();
    let folders: Vec<_> = left
        .iter()
        .take(OFFERED)
        .map(|left| left.folder.clone())
        .collect();
    let any = !folders.is_empty();
    let menu = folders.into_iter().fold(menu, |menu, folder| {
        let shell = shell.clone();
        let item = menu_row(name_of(&folder), Logo::Geode);
        menu.row(item.on_click(move |_, window, cx| {
            // Fails only while the window closes.
            let _ = shell.update(cx, |shell, cx| shell.enter_geode(&folder, window, cx));
        }))
    });
    let shell = shell.clone();
    let choose = menu_row("Choose a folder…", IconName::FolderOpen);
    let choose = choose.on_click(move |_, window, cx| {
        let _ = shell.update(cx, |_, cx| Shell::choose_geode(window, cx));
    });
    menu.when(any, PopupMenu::separator).row(choose)
}
