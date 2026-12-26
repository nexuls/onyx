//! The switch between Onyx, which browses all files, and Geode, which works in one
//! folder. It is in the head of the sidebar, and beside the tabs while that is closed.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::base::motion::transition;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{App, Pixels, Role, Toggled, WeakEntity, Window, div, px, transparent_black};
use onyx_ui::tokens::{button, motion, radius, space};
use onyx_ui::{ActiveStrata as _, Logo, ToHsla as _, logo};

use super::Shell;
use super::chrome::icon_button;

/// One half of the switch.
const HALF: Pixels = px(28.0);
/// Between the halves and the line around them.
const INSET: Pixels = px(2.0);
const LINE: Pixels = px(1.0);
/// The switch, and the button for the sidebar behind it.
pub(super) const WIDTH: Pixels = px(2.0 * (28.0 + 2.0 + 1.0) + 4.0 + 28.0);

const KEY: &str = if cfg!(target_os = "macos") {
    "⇧⌘G"
} else {
    "Ctrl+Shift+G"
};

/// The switch and the button that opens or closes the sidebar, which stay together
/// wherever they are. `current` is on screen, and `open` tells about the sidebar.
pub(super) fn switch_and_sidebar(
    current: Logo,
    open: bool,
    shell: &WeakEntity<Shell>,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let toggle = if open {
        icon_button(
            "close-sidebar",
            IconName::PanelLeftClose,
            "Hide sidebar (F9)",
        )
    } else {
        icon_button("open-sidebar", IconName::PanelLeft, "Show sidebar (F9)")
    };
    let toggled = shell.clone();
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(space::TIGHT)
        .child(switch(current, shell, window, cx))
        .child(toggle.on_click(move |_, _, cx| {
            // Fails only while the window closes.
            let _ = toggled.update(cx, Shell::toggle_sidebar);
        }))
}

fn switch(
    current: Logo,
    shell: &WeakEntity<Shell>,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let palette = cx.strata().palette();
    let target = if current == Logo::Geode { 1.0 } else { 0.0 };
    let at = transition("switch", target, motion::slow(), window, cx);
    // What marks the current half moves over to the other one.
    let mark = div()
        .absolute()
        .top(INSET)
        .bottom(INSET)
        .left(INSET + HALF * at)
        .w(HALF)
        .rounded(radius::CONTROL - INSET - LINE)
        .bg(palette.selection.hsla());
    let halves = [
        (Logo::Onyx, "Onyx", "Onyx: browse all files"),
        (Logo::Geode, "Geode", "Geode: work in one folder"),
    ];
    let halves = halves.map(|(which, name, about)| {
        half(which, name, about, which == current, shell, cx).into_any_element()
    });
    div()
        .id("switch")
        .role(Role::RadioGroup)
        .aria_label("Onyx or Geode")
        .relative()
        .flex_none()
        .h(button::BAR)
        .p(INSET)
        .flex()
        .rounded(radius::CONTROL)
        .border(LINE)
        .border_color(palette.hairline.hsla())
        .bg(palette.raised.hsla())
        .child(mark)
        .children(halves)
}

fn half(
    which: Logo,
    name: &'static str,
    about: &'static str,
    is_current: bool,
    shell: &WeakEntity<Shell>,
    cx: &App,
) -> impl IntoElement + use<> {
    let palette = cx.strata().palette();
    let shell = shell.clone();
    let size = px(16.0);
    let icon = if is_current {
        logo(which, size, cx).into_any_element()
    } else {
        Icon::new(which).with_size(size).into_any_element()
    };
    div()
        .id(name)
        .role(Role::RadioButton)
        .aria_label(name)
        .aria_toggled(if is_current {
            Toggled::True
        } else {
            Toggled::False
        })
        .tab_index(0)
        .relative()
        .w(HALF)
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::CONTROL - INSET - LINE)
        .border(LINE)
        .border_color(transparent_black())
        .focus_visible(|half| half.border_color(palette.accent.hsla()))
        .text_color(palette.muted.hsla())
        .hover(|half| half.text_color(palette.text.hsla()))
        .cursor_pointer()
        .tooltip(move |window, cx| {
            // The key leads to the other one.
            let tip = if is_current {
                about.to_owned()
            } else {
                format!("{about} ({KEY})")
            };
            Tooltip::new(tip).build(window, cx)
        })
        .on_click(move |_, window, cx| {
            // Fails only while the window closes.
            let _ = shell.update(cx, |shell, cx| shell.switch_to(which, window, cx));
        })
        .child(icon)
        .test_support()
}
