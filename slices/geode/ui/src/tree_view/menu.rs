//! The menu of the right mouse button. The app fills it, since nearly all in it
//! belongs to other slices.

use std::rc::Rc;

use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu};
use gpui_kit::prelude::*;
use gpui_kit::{Context, MouseButton, Window};
use onyx_core::AbsPath;

use super::TreeView;

/// Fills the menu. What it is about is chosen by then.
pub(super) type FillMenu = Rc<dyn Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu>;

impl TreeView {
    /// Decides what the menu offers.
    pub fn set_menu(
        &mut self,
        fill: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
    ) {
        self.menu = Some(Rc::new(fill));
    }

    /// Gives the tree its menu.
    pub(super) fn with_menu<E>(&self, tree: E, cx: &Context<Self>) -> impl IntoElement + use<E>
    where
        E: InteractiveElement + ParentElement + Styled + IntoElement + 'static,
    {
        let fill = self.menu.clone();
        tree.on_mouse_down(
            MouseButton::Right,
            cx.listener(|view, _, window, cx| {
                // A line below the pointer has taken the press already.
                if !window.default_prevented() {
                    window.focus(&view.focus, cx);
                    view.chosen = None;
                    cx.notify();
                }
            }),
        )
        .context_menu(move |menu, window, cx| match &fill {
            Some(fill) => fill(menu, window, cx),
            None => menu,
        })
    }

    pub(super) fn press_for_menu(
        &mut self,
        path: AbsPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        window.prevent_default();
        self.chosen = Some(path);
        cx.notify();
    }
}
