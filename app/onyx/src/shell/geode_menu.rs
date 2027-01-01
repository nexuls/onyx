//! The menu of the folders in Geode: which one is on screen, and which one more.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, ClickEvent, Context, DismissEvent, Div, MouseButton, PathPromptOptions, Pixels,
    WeakEntity, Window, div, px,
};
use onyx_core::AbsPath;
use onyx_ui::components::{Room, icon_button};
use onyx_ui::tokens::{menu, space};
use onyx_ui::{ActiveStrata as _, Logo, MenuCommands as _, ToHsla as _, logo, menu_row};

use super::Shell;
use super::geode_picker::Named;
use crate::tab::name_of;

/// So many closed folders are offered.
const OFFERED: usize = 8;
/// What the Kit leaves free on both sides of a row. Rows with names have a width of
/// their own, since the Kit would let long ones run out of the menu.
const BESIDE: Pixels = px(24.0);

impl Shell {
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

/// The open folders, those that were closed last, and any other.
pub(super) fn fill(
    menu: PopupMenu,
    shell: &WeakEntity<Shell>,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let Some(this) = shell.upgrade() else {
        return menu;
    };
    let this = this.read(cx);
    let open = this.open_geodes(cx);
    let current = this.geode.as_ref().map(|geode| geode.folder.clone());
    let left = this.memory.read(cx).session().geodes.left();
    let left: Vec<_> = left
        .iter()
        .take(OFFERED)
        .map(|left| left.folder.clone())
        .collect();
    // Below the button, and as wide.
    let width = (px(this.sidebar.width()) - space::SMALL).max(menu::NARROWEST);
    let this_menu = cx.weak_entity();
    let menu = open.into_iter().enumerate().fold(menu, |menu, (at, open)| {
        let is_current = current.as_ref() == Some(&open.folder);
        menu.row(open_row(
            at,
            open,
            is_current,
            width - BESIDE,
            shell,
            &this_menu,
        ))
    });
    let menu = menu.when(!left.is_empty(), PopupMenu::separator);
    let has_left = !left.is_empty();
    let menu = left.into_iter().enumerate().fold(menu, |menu, (at, left)| {
        menu.row(closed_row(at, left, width - BESIDE, shell, &this_menu))
    });
    // Also the way for the keys, which cannot reach the crosses in the rows.
    let menu = menu.when(has_left, |menu| {
        let shell = shell.clone();
        let row = menu_row("Forget closed folders", IconName::ListX);
        menu.row(row.on_click(move |_, _, cx| {
            let _ = shell.update(cx, |shell, cx| {
                shell
                    .memory
                    .update(cx, |it, cx| it.forget_closed_geodes(cx));
            });
        }))
    });
    let chooser = shell.clone();
    let choose = menu_row("Choose a folder…", IconName::FolderOpen);
    let choose = choose.on_click(move |_, window, cx| {
        let _ = chooser.update(cx, |_, cx| Shell::choose_geode(window, cx));
    });
    let menu = menu.separator().row(choose);
    // The crosses in the rows cannot be reached with keys.
    let menu = menu.when_some(current, |menu, folder| {
        let shell = shell.clone();
        let row = menu_row("Close this folder", IconName::X);
        menu.row(row.on_click(move |_, window, cx| {
            let _ = shell.update(cx, |shell, cx| shell.close_geode(&folder, window, cx));
        }))
    });
    menu.min_w(width).max_w(width)
}

fn enter(
    folder: AbsPath,
    shell: &WeakEntity<Shell>,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let shell = shell.clone();
    move |_, window, cx| {
        // Fails only while the window closes.
        let _ = shell.update(cx, |shell, cx| shell.enter_geode(&folder, window, cx));
    }
}

/// A folder that was closed, and can be opened again, with a cross that forgets it.
fn closed_row(
    at: usize,
    folder: AbsPath,
    width: Pixels,
    shell: &WeakEntity<Shell>,
    menu: &WeakEntity<PopupMenu>,
) -> PopupMenuItem {
    let name = name_of(&folder);
    let label = name.clone();
    let (gone, owner, menu) = (folder.clone(), shell.clone(), menu.clone());
    let row = PopupMenuItem::element(move |_, cx| {
        let palette = cx.strata().palette();
        let (gone, owner) = (gone.clone(), owner.clone());
        let forget = icon_button(("forget-geode", at), IconName::X, Room::Row)
            .accessibility_label(format!("Forget {name}"))
            .tooltip("Remove from this list");
        let forget = cross(forget, &menu, move |_, cx| {
            // Fails only when the window closes.
            let _ = owner.update(cx, |shell, cx| {
                shell.memory.update(cx, |it, cx| it.forget_geode(&gone, cx));
            });
        });
        let icon = Icon::new(IconName::RotateCcw).with_size(menu::ICON);
        div()
            .h(menu::ROW)
            .w(width)
            .flex()
            .items_center()
            .gap(menu::AFTER_ICON)
            .text_color(palette.text.hsla())
            .child(icon.flex_none().text_color(palette.muted.hsla()))
            .child(div().flex_1().min_w_0().truncate().child(name.clone()))
            .child(forget)
    });
    row.accessibility_label(label)
        .on_click(enter(folder, shell))
}

/// A button at the end of a row, which closes the menu and does not choose the row.
fn cross(
    button: Button,
    menu: &WeakEntity<PopupMenu>,
    act: impl Fn(&mut Window, &mut App) + 'static,
) -> Div {
    let menu = menu.clone();
    let button = button.on_click(move |_, window, cx| {
        cx.stop_propagation();
        // Fails only when the window closes.
        let _ = menu.update(cx, |_, cx| cx.emit(DismissEvent));
        act(window, cx);
    });
    div()
        .flex_none()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(button)
}

/// An open folder, with a cross that closes it.
fn open_row(
    at: usize,
    open: Named,
    is_current: bool,
    width: Pixels,
    shell: &WeakEntity<Shell>,
    menu: &WeakEntity<PopupMenu>,
) -> PopupMenuItem {
    let Named {
        folder,
        name,
        around,
    } = open;
    let label = if is_current {
        format!("{name}, on screen").into()
    } else {
        name.clone()
    };
    let (gone, owner, menu) = (folder.clone(), shell.clone(), menu.clone());
    let row = PopupMenuItem::element(move |_, cx| {
        let palette = cx.strata().palette();
        let muted = palette.muted.hsla();
        let (gone, owner) = (gone.clone(), owner.clone());
        let close = icon_button(("close-geode", at), IconName::X, Room::Row)
            .accessibility_label(format!("Close {name}"))
            .tooltip("Close");
        let close = cross(close, &menu, move |window, cx| {
            // Fails only when the window closes.
            let _ = owner.update(cx, |shell, cx| shell.close_geode(&gone, window, cx));
        });
        let around = around.clone();
        let around = around.map(|around| div().flex_1().truncate().text_color(muted).child(around));
        // Its place is kept in the other rows, so that all crosses are in line.
        let check = Icon::new(IconName::Check)
            .with_size(menu::ICON)
            .text_color(palette.accent.hsla());
        let check = div()
            .flex_none()
            .size(menu::ICON)
            .children(is_current.then_some(check));
        div()
            .h(menu::ROW)
            .w(width)
            .flex()
            .items_center()
            .gap(menu::AFTER_ICON)
            .text_color(palette.text.hsla())
            .child(logo(Logo::Geode, menu::ICON, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .gap(space::TIGHT)
                    .child(div().min_w_0().truncate().child(name.clone()))
                    .children(around),
            )
            .child(check)
            .child(close)
    });
    row.accessibility_label(label)
        .on_click(enter(folder, shell))
}
