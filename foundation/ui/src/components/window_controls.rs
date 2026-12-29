//! The buttons that minimise, maximise and close the window.
//!
//! GPUI Kit draws them only as part of its title bar, as squares that would
//! stick out of a rounded card. These are the same buttons in our shape. macOS
//! draws its own, and so do window managers that decorate windows themselves.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Decorations, MouseButton, Role, Window, WindowButton, WindowButtonLayout,
    WindowControlArea, div, px,
};

use crate::tokens::{button, radius, space};
use crate::{ActiveStrata as _, ToHsla as _};

/// Which end of the window the buttons are for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs, reason = "the names are the documentation")]
pub enum WindowEdge {
    Left,
    Right,
}

/// Where nobody has chosen, as on Windows. GPUI has the same, but only on Linux.
const USUAL: WindowButtonLayout = WindowButtonLayout {
    left: [None; 3],
    right: [
        Some(WindowButton::Minimize),
        Some(WindowButton::Maximize),
        Some(WindowButton::Close),
    ],
};

/// What closing does.
type OnClose = Rc<dyn Fn(&mut Window, &mut App)>;

/// The window buttons that belong at one end. Often none at all.
#[derive(IntoElement)]
pub struct WindowControls {
    edge: WindowEdge,
    on_close: OnClose,
}

impl WindowControls {
    /// The buttons for this end, as the desktop is set up.
    #[must_use]
    pub fn new(edge: WindowEdge) -> Self {
        Self {
            edge,
            on_close: Rc::new(|window, _| window.remove_window()),
        }
    }

    /// Asked instead of closing the window at once. Where the system draws the
    /// button, it asks the window itself.
    #[must_use]
    pub fn on_close(mut self, close: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Rc::new(close);
        self
    }

    fn buttons(&self, window: &Window, cx: &App) -> Vec<WindowButton> {
        if cfg!(target_os = "macos") {
            return Vec::new();
        }
        if cfg!(target_os = "linux")
            && !matches!(window.window_decorations(), Decorations::Client { .. })
        {
            return Vec::new();
        }
        let layout = cx.button_layout().unwrap_or(USUAL);
        let buttons = match self.edge {
            WindowEdge::Left => layout.left,
            WindowEdge::Right => layout.right,
        };
        // Tiling window managers often support neither of these two.
        let supported = window.window_controls();
        let is_supported = |button: &WindowButton| match button {
            WindowButton::Minimize => supported.minimize,
            WindowButton::Maximize => supported.maximize,
            WindowButton::Close => true,
        };
        buttons.into_iter().flatten().filter(is_supported).collect()
    }
}

impl RenderOnce for WindowControls {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let buttons = self.buttons(window, cx);
        div().flex().flex_none().gap(space::TIGHT).children(
            buttons
                .into_iter()
                .map(|kind| control(kind, Rc::clone(&self.on_close), window, cx)),
        )
    }
}

fn control(
    kind: WindowButton,
    on_close: OnClose,
    window: &Window,
    cx: &App,
) -> impl IntoElement + use<> {
    let palette = cx.strata().palette();
    let (icon, label, area) = match kind {
        WindowButton::Minimize => (IconName::Minus, "Minimise", WindowControlArea::Min),
        WindowButton::Maximize if window.is_maximized() => {
            (IconName::Copy, "Restore", WindowControlArea::Max)
        }
        WindowButton::Maximize => (IconName::Square, "Maximise", WindowControlArea::Max),
        WindowButton::Close => (IconName::X, "Close window", WindowControlArea::Close),
    };
    let (over, on_over) = match kind {
        WindowButton::Close => (palette.danger, palette.base),
        WindowButton::Minimize | WindowButton::Maximize => (palette.hover, palette.text),
    };
    div()
        .id(label)
        .role(Role::Button)
        .aria_label(label)
        .size(button::BAR)
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::CONTROL)
        .text_color(palette.muted.hsla())
        .hover(|button| button.bg(over.hsla()).text_color(on_over.hsla()))
        .child(Icon::new(icon).with_size(px(14.0)))
        .map(|button| {
            // Windows acts on the area by itself, and would do it twice.
            if cfg!(target_os = "windows") {
                return button.window_control_area(area);
            }
            button
                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                    // Otherwise the press would start to move the window.
                    window.prevent_default();
                    cx.stop_propagation();
                })
                .on_click(move |_, window, cx| match kind {
                    WindowButton::Minimize => window.minimize_window(),
                    WindowButton::Maximize => window.zoom_window(),
                    WindowButton::Close => on_close(window, cx),
                })
        })
        .test_support()
}
