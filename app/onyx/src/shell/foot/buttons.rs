//! The buttons at the bottom of the sidebar: the settings, the tools that the user wants to
//! have there, and a menu with all others.
//!
//! How many fit follows from the width of the sidebar. What has no room goes into the menu,
//! above what is always there.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Anchor, App, Context, Entity, Pixels, Role, Window, div, px, transparent_black};
use onyx_appearance_ui::AppearanceModel;
use onyx_settings::{General, Shelf, Tool};
use onyx_ui::components::{Available as _, Room, icon_button};
use onyx_ui::tokens::{Appearance, bar, button, radius, space};
use onyx_ui::{
    ActiveStrata as _, Hover, Logo, MenuCommands as _, ToHsla as _, hover_on_base, menu_row,
    with_key,
};

use super::Foot;
use crate::settings::{OpenSettings, Page};
use crate::tools::{Deed, deed, face};

/// Between two buttons.
const APART: Pixels = px(2.0);
/// The button for the settings, whose icon is in line with those of the places.
const SETTINGS: Pixels = px(32.0);
/// Free around a long menu in a low window.
const AROUND_MENU: Pixels = px(96.0);

/// Whether a tool can do something now.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Standing {
    Ready,
    /// Not with what is in front. It keeps its place, since that changes with every tab.
    Idle,
    /// It makes no sense in this folder, so nobody has to see it.
    Absent,
}

impl Foot {
    /// The lower line. It is as high as the status bars of the panes beside it.
    pub(super) fn buttons(
        &self,
        general: &General,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        // The window is not being changed while its parts are drawn.
        let shell = self.shell.upgrade();
        let (width, on_screen) = shell.map_or((px(0.0), Logo::Onyx), |shell| {
            let shell = shell.read(cx);
            (px(shell.sidebar.width()), shell.on_screen())
        });
        let toolbar = match on_screen {
            Logo::Onyx => &general.onyx_tools,
            Logo::Geode => general.tools_in_geode(),
        };
        let on = |shelf| {
            let tools = toolbar.on(shelf).iter();
            let tools = tools.map(|tool| (*tool, self.standing(*tool, cx)));
            let tools = tools.filter(|(_, standing)| *standing != Standing::Absent);
            tools.collect::<Vec<_>>()
        };
        let (mut own, always) = (on(Shelf::Bar), on(Shelf::Menu));
        let room = width - space::SMALL - SETTINGS;
        let left_out = own.split_off(fitting(own.len(), !always.is_empty(), room));
        let own: Vec<_> = own
            .into_iter()
            .map(|(tool, standing)| Self::tool_button(tool, standing, cx).into_any_element())
            .collect();
        let has_more = !left_out.is_empty() || !always.is_empty();
        div()
            .flex_none()
            .h(bar::FOOTER)
            .pl(space::SMALL)
            .flex()
            .items_center()
            .gap(APART)
            .child(Self::settings_button(window, cx))
            .children(own)
            .children(has_more.then(|| {
                let more = Self::more_button(left_out, always, cx);
                div().ml_auto().flex_none().child(more)
            }))
    }

    fn standing(&self, tool: Tool, cx: &App) -> Standing {
        let is_ready = match tool {
            Tool::GitView | Tool::GitInsight | Tool::GitHistory => {
                return if self.has_repository {
                    Standing::Ready
                } else {
                    Standing::Absent
                };
            }
            Tool::NewFolder | Tool::NewFile => {
                let shell = self.shell.upgrade();
                shell.is_some_and(|shell| shell.read(cx).target(cx).is_some())
            }
            Tool::Preview => {
                let shell = self.shell.upgrade();
                shell.is_some_and(|shell| shell.read(cx).files.read(cx).aside(cx).is_some())
            }
            Tool::Brightness => {
                let looks = self.sources.appearance.read(cx).settings();
                looks.theme.has_both()
            }
            Tool::Terminal
            | Tool::OtherTerminal
            | Tool::Browser
            | Tool::JoinPresentation
            | Tool::DiskUsage
            | Tool::Undo
            | Tool::Redo
            | Tool::Trash
            | Tool::NewTab
            | Tool::ReopenTab
            | Tool::SplitRight
            | Tool::SplitDown
            | Tool::Themes
            | Tool::Shortcuts => true,
        };
        if is_ready {
            Standing::Ready
        } else {
            Standing::Idle
        }
    }

    fn tool_button(tool: Tool, standing: Standing, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (icon, name) = face_now(tool, cx);
        let is_ready = standing == Standing::Ready;
        let tip = match deed(tool) {
            Deed::Send(command) => with_key(name, command.as_ref(), cx),
            Deed::SwitchBrightness if !is_ready => "This theme is only light or only dark".into(),
            Deed::OpenTrash | Deed::SwitchBrightness | Deed::ShowThemes => name.into(),
        };
        icon_button(name, icon, Room::Bar)
            .available(is_ready)
            .accessibility_label(name)
            .tooltip(tip)
            .on_click(cx.listener(move |foot, _, window, cx| foot.act(tool, window, cx)))
    }

    /// Does what the button says.
    fn act(&self, tool: Tool, window: &mut Window, cx: &mut Context<Self>) {
        // Fails only while the window closes.
        let _ = self.shell.update(cx, |shell, cx| match deed(tool) {
            Deed::Send(command) => window.dispatch_action(command, cx),
            Deed::OpenTrash => shell.open_trash(window, cx),
            Deed::ShowThemes => shell.open_settings(Some(Page::Appearance), window, cx),
            Deed::SwitchBrightness => {
                let looks = &shell.appearance;
                looks.update(cx, AppearanceModel::switch_brightness);
            }
        });
    }

    /// Opens the menu, with what has no room first.
    fn more_button(
        left_out: Vec<(Tool, Standing)>,
        always: Vec<(Tool, Standing)>,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let foot = cx.entity();
        icon_button("foot-more", IconName::Ellipsis, Room::Bar)
            .accessibility_label("More tools")
            .tooltip("More tools")
            .dropdown_menu_with_anchor(Anchor::BottomLeft, move |menu, window, cx| {
                let height = window.viewport_size().height - AROUND_MENU;
                let menu = menu.scrollable(true).max_h(height);
                // The commands go where the keys were, as those of the buttons do.
                let menu = match window.focused(cx) {
                    Some(focus) => menu.action_context(focus),
                    None => menu,
                };
                let menu = fill(menu, &left_out, &foot, cx);
                let both = !left_out.is_empty() && !always.is_empty();
                let menu = menu.when(both, PopupMenu::separator);
                fill(menu, &always, &foot, cx)
            })
    }

    fn settings_button(window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let hover = Hover::new("settings-row", window, cx);
        let tip = with_key("Settings", &OpenSettings, cx);
        div()
            .id("settings-row")
            .role(Role::Button)
            .aria_label("Settings")
            .tab_index(0)
            .flex_none()
            .h(button::BAR)
            .w(SETTINGS)
            .border_1()
            .border_color(transparent_black())
            .focus_visible(|row| row.border_color(palette.accent.hsla()))
            .flex()
            .items_center()
            .justify_center()
            .rounded(radius::CONTROL)
            .bg(hover_on_base(&palette).opacity(hover.amount()))
            .text_color(palette.text.hsla())
            .cursor_pointer()
            .on_hover(hover.listener())
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .on_click(cx.listener(|foot, _, window, cx| {
                // Fails only while the window closes.
                let _ = foot
                    .shell
                    .update(cx, |shell, cx| shell.toggle_settings(window, cx));
            }))
            .child(Icon::new(IconName::Settings).with_size(px(16.0)))
            .test_support()
    }
}

/// The one for light and dark says where it leads.
fn face_now(tool: Tool, cx: &App) -> (IconName, &'static str) {
    match (tool, cx.strata().palette().appearance) {
        (Tool::Brightness, Appearance::Light) => (IconName::Moon, "Switch to dark"),
        (Tool::Brightness, Appearance::Dark) => (IconName::Sun, "Switch to light"),
        _ => face(tool),
    }
}

fn fill(menu: PopupMenu, tools: &[(Tool, Standing)], foot: &Entity<Foot>, cx: &App) -> PopupMenu {
    tools.iter().fold(menu, |menu, (tool, standing)| {
        let (tool, (icon, name)) = (*tool, face_now(*tool, cx));
        let row = menu_row(name, icon).disabled(*standing == Standing::Idle);
        if let Deed::Send(command) = deed(tool) {
            return menu.row(row.action(command));
        }
        let foot = foot.downgrade();
        menu.row(row.on_click(move |_, window, cx| {
            let foot = foot.clone();
            // The menu gives the keys back as it closes, and a dialog has to get them after
            // that.
            window.defer(cx, move |window, cx| {
                // Fails only while the window closes.
                let _ = foot.update(cx, |foot, cx| foot.act(tool, window, cx));
            });
        }))
    })
}

/// How many of `count` buttons have room beside each other. The button of the menu needs
/// some of it as well, if there is anything for it.
fn fitting(count: usize, has_menu: bool, room: Pixels) -> usize {
    let each = button::BAR + APART;
    let fits = |count: usize| {
        #[expect(clippy::cast_precision_loss, reason = "there are about twenty")]
        let taken = each * count as f32;
        taken <= room
    };
    if !has_menu && fits(count) {
        return count;
    }
    (0..=count).rev().find(|count| fits(count + 1)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_has_no_room_makes_place_for_the_menu() {
        let each = f32::from(button::BAR + APART);
        for (count, has_menu, room, wanted) in [
            (4, false, 4.0, 4),
            (4, false, 3.9, 2),
            (4, true, 5.0, 4),
            (4, true, 4.9, 3),
            (4, true, 0.5, 0),
            (0, true, 9.0, 0),
        ] {
            let fit = fitting(count, has_menu, px(each * room));
            assert_eq!(fit, wanted, "{count} {has_menu} {room}");
        }
    }
}
