//! [`MenuCommands`]: the rows of every menu.
//!
//! The Kit opens and closes menus and moves through them. Its own rows are tight,
//! with small icons, so what is in a row is drawn here.

use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::{Icon, Side, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Action, Pixels, SharedString, div, px};

use crate::tokens::menu;
use crate::{ActiveStrata as _, Symbol, ToHsla as _};

/// Adds rows to a menu. Each has an icon, since a column with holes is hard to
/// read.
pub trait MenuCommands: Sized {
    /// A row that sends a command. Its key is shown at the end.
    #[must_use]
    fn command(self, label: &'static str, icon: impl Into<Symbol>, command: impl Action) -> Self;

    /// The same for something that cannot be taken back.
    #[must_use]
    fn risky_command(
        self,
        label: &'static str,
        icon: impl Into<Symbol>,
        command: impl Action,
    ) -> Self;

    /// The same for something that is on or off.
    #[must_use]
    fn switch(
        self,
        label: &'static str,
        icon: impl Into<Symbol>,
        on: bool,
        command: impl Action,
    ) -> Self;

    /// Any other row, best made with [`menu_row`].
    #[must_use]
    fn row(self, row: PopupMenuItem) -> Self;
}

impl MenuCommands for PopupMenu {
    fn command(self, label: &'static str, icon: impl Into<Symbol>, command: impl Action) -> Self {
        self.row(menu_row(label, icon).action(Box::new(command)))
    }

    fn risky_command(
        self,
        label: &'static str,
        icon: impl Into<Symbol>,
        command: impl Action,
    ) -> Self {
        self.row(draw(label.into(), icon.into(), true).action(Box::new(command)))
    }

    fn switch(
        self,
        label: &'static str,
        icon: impl Into<Symbol>,
        on: bool,
        command: impl Action,
    ) -> Self {
        let row = menu_row(label, icon).checked(on);
        self.row(row.action(Box::new(command)))
    }

    fn row(self, row: PopupMenuItem) -> Self {
        // The mark of a switch would push all other rows aside on the left.
        self.min_w(menu::NARROWEST)
            .check_side(Side::Right)
            .item(row)
    }
}

/// A row for something that is no command. Give it an `on_click`.
pub fn menu_row(label: impl Into<SharedString>, icon: impl Into<Symbol>) -> PopupMenuItem {
    draw(label.into(), icon.into(), false)
}

fn draw(label: SharedString, icon: Symbol, risky: bool) -> PopupMenuItem {
    /// Between the words and the key at the end.
    const BEFORE_KEY: Pixels = px(20.0);
    let name = label.clone();
    let row = PopupMenuItem::element(move |_, cx| {
        let palette = cx.strata().palette();
        let (text, quiet) = if risky {
            (palette.danger, palette.danger)
        } else {
            (palette.text, palette.muted)
        };
        div()
            .h(menu::ROW)
            .flex_1()
            .min_w_0()
            .pr(BEFORE_KEY)
            .flex()
            .items_center()
            .gap(menu::AFTER_ICON)
            .text_color(text.hsla())
            .child(
                Icon::new(icon)
                    .with_size(menu::ICON)
                    .flex_none()
                    .text_color(quiet.hsla()),
            )
            .child(div().min_w_0().truncate().child(label.clone()))
    });
    row.accessibility_label(name)
}
