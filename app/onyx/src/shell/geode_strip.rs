//! The folders that are open in Geode, as tabs in the sidebar.
//!
//! They are also there while the explorer is on screen, as the way back.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, ClickEvent, Context, MouseButton, PathPromptOptions, Pixels, Role, SharedString,
    WeakEntity, Window, div, px,
};
use onyx_core::AbsPath;
use onyx_ui::tokens::{radius, space};
use onyx_ui::{ActiveStrata as _, Hover, ToHsla as _};

use super::Shell;
use crate::tab::name_of;

/// Tabs are as wide as their names, within these limits.
const NARROWEST: Pixels = px(48.0);
const WIDEST: Pixels = px(130.0);
/// So many closed folders are offered.
const OFFERED: usize = 8;

impl Shell {
    /// Nothing while no folder is open in Geode.
    pub(super) fn geode_strip(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let geodes = &self.memory.read(cx).session().geodes;
        let shown = geodes.shown().map(|geode| geode.folder.clone());
        let folders = geodes.open().iter().map(|geode| geode.folder.clone());
        let folders: Vec<_> = folders.collect();
        if folders.is_empty() {
            return None;
        }
        let tabs = folders.into_iter().enumerate().map(|(at, folder)| {
            let current = shown.as_ref() == Some(&folder);
            Self::geode_tab(at, folder, current, window, cx)
        });
        let tabs: Vec<_> = tabs.collect();
        let shell = cx.weak_entity();
        let more = Button::new("add-geode")
            .ghost()
            .xsmall()
            .icon(IconName::Plus)
            .accessibility_label("Open another folder in Geode")
            .tooltip("Open another folder in Geode")
            .dropdown_menu(move |menu, _, cx| fill(menu, &shell, cx));
        let tabs = div()
            .id("geodes")
            .role(Role::TabList)
            .aria_label("Open in Geode")
            .test_support()
            .flex_1()
            .min_w_0()
            .flex()
            .gap(px(2.0))
            .overflow_x_scroll()
            .track_scroll(&self.geode_strip)
            .children(tabs);
        let strip = div()
            .flex_none()
            .px(space::SMALL)
            .pb(space::SMALL)
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .child(tabs)
            .child(more);
        Some(strip)
    }

    fn geode_tab(
        at: usize,
        folder: AbsPath,
        current: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = cx.strata().palette();
        let id = ("geode", at);
        let hover = Hover::new(id, window, cx);
        let accent = palette.accent.hsla();
        let name = name_of(&folder);
        let path = SharedString::from(folder.as_path().display().to_string());
        let (gone, middle) = (folder.clone(), folder.clone());
        let close = Button::new("close")
            .ghost()
            .xsmall()
            .icon(IconName::X)
            .accessibility_label(format!("Close {name}"))
            .tooltip(path)
            .on_click(cx.listener(move |shell, _, window, cx| {
                cx.stop_propagation();
                shell.close_geode(&gone, window, cx);
            }));
        let shown = if current { 1.0 } else { hover.amount() };
        div()
            .id(id)
            .role(Role::Tab)
            .aria_label(name.clone())
            .aria_selected(current)
            .tab_index(0)
            .relative()
            .flex_none()
            .min_w(NARROWEST)
            .max_w(WIDEST)
            .h(px(28.0))
            .pl(space::SMALL)
            .pr(if current { px(22.0) } else { space::SMALL })
            .flex()
            .items_center()
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(if current {
                palette.hairline.hsla()
            } else {
                gpui_kit::transparent_black()
            })
            .focus_visible(|tab| tab.border_color(accent))
            .bg(if current {
                palette.sheet.hsla()
            } else {
                palette.hover.hsla().opacity(hover.amount())
            })
            .text_sm()
            .text_color(if current {
                palette.text.hsla()
            } else {
                palette.muted.hsla()
            })
            .on_hover(hover.listener())
            .on_click(cx.listener(move |shell, _, window, cx| {
                shell.enter_geode(&folder, window, cx);
            }))
            .on_aux_click(cx.listener(move |shell, event: &ClickEvent, window, cx| {
                if event.is_middle_click() {
                    shell.close_geode(&middle, window, cx);
                }
            }))
            .child(div().min_w_0().truncate().child(name))
            .child(
                // It lies above the name, which has little room as it is.
                div()
                    .absolute()
                    .right(px(2.0))
                    .rounded(radius::CONTROL)
                    .bg(if current {
                        palette.sheet
                    } else {
                        palette.hover
                    }
                    .hsla())
                    .opacity(shown)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(close),
            )
            .test_support()
            .into_any_element()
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
        let item = PopupMenuItem::new(name_of(&folder)).icon(IconName::Gem);
        menu.item(item.on_click(move |_, window, cx| {
            // Fails only while the window closes.
            let _ = shell.update(cx, |shell, cx| shell.enter_geode(&folder, window, cx));
        }))
    });
    let shell = shell.clone();
    let choose = PopupMenuItem::new("Choose a folder…").icon(IconName::FolderOpen);
    let choose = choose.on_click(move |_, window, cx| {
        let _ = shell.update(cx, |_, cx| Shell::choose_geode(window, cx));
    });
    menu.when(any, PopupMenu::separator).item(choose)
}
