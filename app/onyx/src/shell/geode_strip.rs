//! Switches between the explorer and the folders that are open in Geode.
//!
//! One track in the sidebar, like the other choices between a few options. It is
//! there as soon as a folder is open in Geode, in the explorer as well.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu};
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Axis, ClickEvent, Context, Div, ElementId, MouseButton, PathPromptOptions,
    Pixels, Role, SharedString, Stateful, WeakEntity, Window, div, px, transparent_black,
};
use onyx_core::AbsPath;
use onyx_ui::tokens::{Color, radius, space};
use onyx_ui::{ActiveStrata as _, Hover, MenuCommands as _, ToHsla as _, menu_row, scroll_fade};

use super::Shell;
use crate::tab::name_of;

/// Tabs fill the track, and are at least as wide as their names, within limits.
const NARROWEST: Pixels = px(56.0);
const LONGEST_NAME: Pixels = px(130.0);
/// Of a tab. The track is a little higher.
const HEIGHT: Pixels = px(26.0);
/// So many closed folders are offered.
const OFFERED: usize = 8;

impl Shell {
    /// Nothing while no folder is open in Geode.
    pub(super) fn geode_strip(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let palette = cx.strata().palette();
        let geodes = &self.memory.read(cx).session().geodes;
        let shown = geodes.shown().map(|geode| geode.folder.clone());
        let folders = geodes.open().iter().map(|geode| geode.folder.clone());
        let folders: Vec<_> = folders.collect();
        if folders.is_empty() {
            return None;
        }
        let explorer = Self::explorer_tab(shown.is_none(), window, cx);
        let tabs = folders.into_iter().enumerate().map(|(at, folder)| {
            let current = shown.as_ref() == Some(&folder);
            Self::geode_tab(at, folder, current, window, cx)
        });
        let tabs: Vec<_> = tabs.collect();
        let shell = cx.weak_entity();
        let more = Button::new("add-geode")
            .ghost()
            .xsmall()
            .flex_none()
            .icon(IconName::Plus)
            .accessibility_label("Open another folder in Geode")
            .tooltip("Open another folder in Geode")
            .dropdown_menu(move |menu, _, cx| fill(menu, &shell, cx));
        let track = palette.raised.hsla();
        let scrolled = div()
            .id("geodes")
            .size_full()
            .flex()
            .gap(px(2.0))
            .overflow_x_scroll()
            .track_scroll(&self.geode_strip)
            .children(tabs);
        let scrolled = div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(scrolled)
            .child(scroll_fade(&self.geode_strip, Axis::Horizontal, track));
        let strip = div()
            .id("geode-strip")
            .role(Role::TabList)
            .aria_label("Open in Geode")
            .test_support()
            .h(HEIGHT + px(6.0))
            .p(px(2.0))
            .flex()
            .items_center()
            .gap(px(2.0))
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(palette.hairline.hsla())
            .bg(track)
            .child(explorer)
            .child(scrolled)
            .child(more);
        Some(
            div()
                .flex_none()
                .px(space::SMALL)
                .pb(space::SMALL)
                .child(strip),
        )
    }

    fn explorer_tab(
        current: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let hover = Hover::new("explorer-tab", window, cx);
        tab(
            "explorer-tab",
            "Explorer".into(),
            current,
            hover.amount(),
            cx,
        )
        .flex_none()
        .w(px(30.0))
        .on_hover(hover.listener())
        .on_click(cx.listener(|shell, _, window, cx| shell.show_explorer(window, cx)))
        .child(Icon::new(IconName::Compass).with_size(px(15.0)))
        .test_support()
    }

    fn geode_tab(
        at: usize,
        folder: AbsPath,
        current: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = ("geode", at);
        let hover = Hover::new(id, window, cx);
        let shown = hover.amount();
        let name = name_of(&folder);
        let path = SharedString::from(folder.as_path().display().to_string());
        let (gone, middle) = (folder.clone(), folder.clone());
        let close = Button::new("close")
            .ghost()
            .xsmall()
            .icon(IconName::X)
            .accessibility_label(format!("Close {name}"))
            .tooltip(format!("Close {path}"))
            .on_click(cx.listener(move |shell, _, window, cx| {
                cx.stop_propagation();
                shell.close_geode(&gone, window, cx);
            }));
        let surface = back(current, cx);
        tab(id, name.clone(), current, shown, cx)
            .flex_grow(1.0)
            .flex_shrink_0()
            .min_w(NARROWEST)
            .px(px(10.0))
            .on_hover(hover.listener())
            .on_click(cx.listener(move |shell, _, window, cx| {
                shell.enter_geode(&folder, window, cx);
            }))
            .on_aux_click(cx.listener(move |shell, event: &ClickEvent, window, cx| {
                if event.is_middle_click() {
                    shell.close_geode(&middle, window, cx);
                }
            }))
            .child(div().max_w(LONGEST_NAME).truncate().child(name))
            // It comes with the pointer and lies above the name, so that all of the
            // tab is there for the name otherwise.
            .child(
                div()
                    .absolute()
                    .right(px(2.0))
                    .rounded(radius::CONTROL - px(2.0))
                    .bg(surface.hsla())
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

/// What lies behind the words of a tab that the pointer is on.
fn back(current: bool, cx: &App) -> Color {
    let palette = cx.strata().palette();
    if current {
        palette.selection
    } else {
        palette.hover
    }
}

/// What all tabs have in common. `hovered` goes from 0 to 1.
fn tab(
    id: impl Into<ElementId>,
    name: SharedString,
    current: bool,
    hovered: f32,
    cx: &App,
) -> Stateful<Div> {
    let palette = cx.strata().palette();
    let accent = palette.accent.hsla();
    let amount = if current { 1.0 } else { hovered };
    let words = if current { palette.text } else { palette.muted };
    div()
        .id(id)
        .role(Role::Tab)
        .aria_label(name)
        .aria_selected(current)
        .tab_index(0)
        .relative()
        .h(HEIGHT)
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::CONTROL - px(2.0))
        .border_1()
        .border_color(transparent_black())
        .focus_visible(|tab| tab.border_color(accent))
        .bg(back(current, cx).hsla().opacity(amount))
        .text_sm()
        .text_color(words.hsla())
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
        let item = menu_row(name_of(&folder), IconName::Gem);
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
