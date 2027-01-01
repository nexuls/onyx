//! What the frame puts around the panes: in the headers at the top the window
//! buttons, and while the sidebar is closed, the buttons that are otherwise in
//! it. At the bottom the status bars, and in the corner the bell.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, MouseButton, Pixels, SharedString, WeakEntity, Window, div, px};
use onyx_settings::General;
use onyx_ui::components::{Room, WindowControls, WindowEdge};
use onyx_ui::tokens::{PaneSizes as _, space};
use onyx_ui::{ActiveSettings as _, ActiveStrata as _, Logo, with_key};
use onyx_workbench_ui::Chrome;

use super::switcher::{sidebar_button, switch};
use super::{Shell, switcher};
use crate::files::Place;
use crate::settings::OpenSettings;

/// A button and the space around it.
const BUTTON: Pixels = px(36.0);
/// Where macOS draws its own window buttons.
pub(super) const TRAFFIC_LIGHTS: Pixels = px(if cfg!(target_os = "macos") { 72.0 } else { 0.0 });

/// The pieces for the panes, which are made before the shell is ready.
///
/// `place` is what these panes are for.
pub(super) fn chrome(shell: &WeakEntity<Shell>, place: Place) -> Chrome {
    let leading = shell.clone();
    let trailing = shell.clone();
    let (footer, corner) = (shell.clone(), shell.clone());
    Chrome {
        leading: Rc::new(move |window, cx| leading_part(&leading, window, cx).into_any_element()),
        trailing: Rc::new(move |_, cx| trailing_part(&trailing, cx).into_any_element()),
        footer: Rc::new(move |pane, _, cx| {
            if !cx.settings::<General>().status_bars {
                return None;
            }
            let bar = footer.upgrade();
            let bar = bar.and_then(|shell| shell.read(cx).bars.of(&place, pane).cloned());
            Some(div().size_full().children(bar).into_any_element())
        }),
        corner: Rc::new(move |_, cx| {
            let bell = corner.upgrade();
            let bell = bell.map(|shell| shell.read(cx).bars.bell.clone());
            div().flex_none().children(bell).into_any_element()
        }),
    }
}

fn leading_part(
    shell: &WeakEntity<Shell>,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let hidden = hidden(shell, cx);
    let known = shell.upgrade();
    let current = known.map_or(Logo::Onyx, |shell| shell.read(cx).on_screen());
    div()
        .flex_none()
        .flex()
        .items_center()
        .when(hidden > 0.0, |leading| {
            leading
                .child(window_controls(WindowEdge::Left, shell))
                .child(
                    part(hidden, switcher::WIDTH + space::SMALL + TRAFFIC_LIGHTS)
                        .justify_end()
                        .gap(space::TIGHT)
                        .child(switch(current, shell, window, cx))
                        .child(sidebar_button(false, shell, cx)),
                )
        })
}

fn trailing_part(shell: &WeakEntity<Shell>, cx: &App) -> impl IntoElement + use<> {
    let hidden = hidden(shell, cx);
    let controls = window_controls(WindowEdge::Right, shell);
    let shell = shell.clone();
    let tip = with_key("Settings", &OpenSettings, cx);
    let button =
        icon_button("open-settings", IconName::Settings, tip).on_click(move |_, window, cx| {
            let _ = shell.update(cx, |shell, cx| shell.toggle_settings(window, cx));
        });
    div()
        .flex_none()
        .flex()
        .items_center()
        .pr(px(6.0))
        .when(hidden > 0.0, |trailing| {
            trailing.child(part(hidden, BUTTON).child(button))
        })
        .child(controls)
}

/// The window buttons. Closing has to wait for running jobs.
pub(super) fn window_controls(edge: WindowEdge, shell: &WeakEntity<Shell>) -> WindowControls {
    let shell = shell.clone();
    WindowControls::new(edge).on_close(move |window, cx| {
        let _ = shell.update(cx, |shell, cx| shell.close(window, cx));
    })
}

/// How far the sidebar is closed at the moment.
fn hidden(shell: &WeakEntity<Shell>, cx: &App) -> f32 {
    let shell = shell.upgrade();
    shell.map_or(0.0, |shell| 1.0 - shell.read(cx).sidebar_shown)
}

/// Room that opens while the sidebar closes, so that the tabs move along.
fn part(hidden: f32, width: Pixels) -> gpui_kit::Div {
    div()
        .w(width * hidden)
        .opacity(hidden)
        .overflow_hidden()
        .flex()
        .items_center()
        .px(space::TIGHT)
        // A press on a button must not move the window.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

pub(super) fn icon_button(
    id: &'static str,
    icon: IconName,
    tooltip: impl Into<SharedString>,
) -> Button {
    onyx_ui::components::icon_button(id, icon, Room::Bar).tooltip(tooltip)
}

impl Shell {
    /// The sidebar for this frame: how wide it is now, up to the line or gap beside it.
    pub(super) fn sidebar_width(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Pixels {
        use gpui_kit::base::motion::transition;
        use onyx_ui::tokens::motion;

        let target = if self.sidebar.is_open() { 1.0 } else { 0.0 };
        self.sidebar_shown = transition("sidebar", target, motion::slow(), window, cx);
        let beside = cx.strata().panes.beside_sidebar();
        (px(self.sidebar.width()) + beside) * self.sidebar_shown
    }
}
