//! The menu of the right mouse button, and of Shift+F10.
//!
//! Most of what can be done with files is not the business of this slice. So it
//! only sees to it that the right files are chosen, and the app fills the menu.

use std::rc::Rc;

use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu};
use gpui_kit::prelude::*;
use gpui_kit::{Context, MouseButton, Window};
use onyx_browse::Click;

use super::BrowseView;
use crate::Means;

/// Fills the menu. The files it is about are chosen by then.
pub(super) type FillMenu = Rc<dyn Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu>;

impl BrowseView {
    /// Decides what the menu offers.
    pub fn set_menu(
        &mut self,
        fill: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
    ) {
        self.menu = Some(Rc::new(fill));
    }

    /// Gives the list its menu.
    pub(super) fn with_menu<E>(&self, list: E, cx: &Context<Self>) -> impl IntoElement + use<E>
    where
        E: InteractiveElement + ParentElement + Styled + IntoElement + 'static,
    {
        let fill = self.menu.clone();
        list.on_mouse_down(
            MouseButton::Right,
            cx.listener(|view, _, window, cx| {
                // An entry below the pointer has taken the press already.
                if !window.default_prevented() {
                    window.focus(&view.focus, cx);
                    view.clear_selection(Means::Mouse, cx);
                }
            }),
        )
        // An empty menu does not open.
        .context_menu(move |menu, window, cx| match &fill {
            Some(fill) => fill(menu, window, cx),
            None => menu,
        })
    }

    /// The menu is about the entry that was pressed, or about all that are
    /// chosen if it is one of them.
    pub(crate) fn press_for_menu(
        &mut self,
        position: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        window.prevent_default();
        self.with_rows(Means::Mouse, cx, |view, rows| {
            let chosen = rows
                .get(position)
                .is_some_and(|row| view.selection.contains(&row.name));
            if !chosen {
                view.selection.click(rows, position, Click::Only);
            }
        });
    }
}
