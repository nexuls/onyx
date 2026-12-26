//! What the frame puts around the panes: in the headers at the top the window
//! buttons, and while the sidebar is closed, the buttons that are otherwise in
//! it. At the bottom the status bars, and in the corner the bell.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, MouseButton, Pixels, WeakEntity, Window, div, px};
use onyx_ui::components::{WindowControls, WindowEdge};
use onyx_ui::tokens::space;
use onyx_workbench_ui::Chrome;

use super::Shell;

/// A button and the space around it.
const BUTTON: Pixels = px(34.0);
/// Where macOS draws its own window buttons.
pub(super) const TRAFFIC_LIGHTS: Pixels = px(if cfg!(target_os = "macos") { 72.0 } else { 0.0 });

const SETTINGS_TIP: &str = if cfg!(target_os = "macos") {
    "Settings (⌘,)"
} else {
    "Settings (Ctrl+,)"
};

/// The pieces for the panes, which are made before the shell is ready.
pub(super) fn chrome(shell: &WeakEntity<Shell>) -> Chrome {
    let leading = shell.clone();
    let trailing = shell.clone();
    let (footer, corner) = (shell.clone(), shell.clone());
    Chrome {
        leading: Rc::new(move |_, cx| leading_part(&leading, cx).into_any_element()),
        trailing: Rc::new(move |_, cx| trailing_part(&trailing, cx).into_any_element()),
        footer: Rc::new(move |pane, _, cx| {
            let bar = footer.upgrade();
            let bar = bar.and_then(|shell| shell.read(cx).bars.of(pane).cloned());
            div().size_full().children(bar).into_any_element()
        }),
        corner: Rc::new(move |_, cx| {
            let bell = corner.upgrade();
            let bell = bell.map(|shell| shell.read(cx).bars.bell.clone());
            div().flex_none().children(bell).into_any_element()
        }),
    }
}

fn leading_part(shell: &WeakEntity<Shell>, cx: &App) -> impl IntoElement + use<> {
    let hidden = hidden(shell, cx);
    let (toggled, shell) = (shell.clone(), shell.clone());
    let button = icon_button("open-sidebar", IconName::PanelLeft, "Show sidebar (F9)").on_click(
        move |_, _, cx| {
            // Fails only while the window closes.
            let _ = toggled.update(cx, Shell::toggle_sidebar);
        },
    );
    div()
        .flex_none()
        .flex()
        .items_center()
        .when(hidden > 0.0, |leading| {
            leading
                .child(window_controls(WindowEdge::Left, &shell))
                .child(
                    part(hidden, BUTTON + TRAFFIC_LIGHTS)
                        .justify_end()
                        .child(button),
                )
        })
}

fn trailing_part(shell: &WeakEntity<Shell>, cx: &App) -> impl IntoElement + use<> {
    let hidden = hidden(shell, cx);
    let controls = window_controls(WindowEdge::Right, shell);
    let shell = shell.clone();
    let button = icon_button("open-settings", IconName::Settings, SETTINGS_TIP).on_click(
        move |_, window, cx| {
            let _ = shell.update(cx, |shell, cx| shell.toggle_settings(window, cx));
        },
    );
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

pub(super) fn icon_button(id: &'static str, icon: IconName, tooltip: &'static str) -> Button {
    Button::new(id).ghost().small().icon(icon).tooltip(tooltip)
}

impl Shell {
    /// The sidebar for this frame: how wide it is now.
    pub(super) fn sidebar_width(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Pixels {
        use gpui_kit::base::motion::transition;
        use onyx_ui::tokens::motion;

        let target = if self.sidebar.is_open() { 1.0 } else { 0.0 };
        self.sidebar_shown = transition("sidebar", target, motion::slow(), window, cx);
        px(self.sidebar.width()) * self.sidebar_shown
    }
}
