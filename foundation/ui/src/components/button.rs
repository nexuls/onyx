//! Buttons with room around what is in them.
//!
//! GPUI Kit ties the box of a button to the size of its icon and words. With our small
//! letters that leaves boxes of 19 pixels, with hardly any space inside and hard to hit.
//! These keep the small contents and choose the box by the place where the button is.
//! They also show the hand, which tells what can be pressed.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Disableable as _, Icon, Sizable as _, Size};
use gpui_kit::prelude::*;
use gpui_kit::{ElementId, Pixels, SharedString};

use crate::tokens::{button, space};

/// Where a button is, which decides how much room it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Room {
    /// In a row of a list, a tab or a status bar.
    Row,
    /// In a toolbar, a header or a card.
    Bar,
    /// On its own, or at the end of a dialog.
    Open,
}

impl Room {
    /// The height, and for an icon also the width.
    const fn height(self) -> Pixels {
        match self {
            Self::Row => button::ROW,
            Self::Bar => button::BAR,
            Self::Open => button::OPEN,
        }
    }

    /// Beside the words.
    fn beside(self) -> Pixels {
        match self {
            Self::Row => space::SMALL,
            Self::Bar => space::SMALL + space::TIGHT,
            Self::Open => space::MEDIUM,
        }
    }

    /// What the Kit calls the size of the icon and the words.
    const fn contents(self) -> Size {
        match self {
            Self::Row => Size::XSmall,
            Self::Bar => Size::Small,
            Self::Open => Size::Medium,
        }
    }
}

/// A quiet square with an icon. It needs a tooltip, which is also its name.
pub fn icon_button(id: impl Into<ElementId>, icon: impl Into<Icon>, room: Room) -> Button {
    Button::new(id)
        .ghost()
        .with_size(room.contents())
        .icon(icon.into())
        .size(room.height())
        .cursor_pointer()
}

/// A button with words. It can have an icon as well.
pub fn word_button(id: impl Into<ElementId>, label: impl Into<SharedString>, room: Room) -> Button {
    Button::new(id)
        .with_size(room.contents())
        .label(label)
        .h(room.height())
        .px(room.beside())
        .cursor_pointer()
}

/// Switching a button off, together with the hand.
pub trait Available {
    /// Use this instead of `disabled`, which would leave the hand over a button that
    /// does nothing.
    #[must_use]
    fn available(self, available: bool) -> Self;
}

impl Available for Button {
    fn available(self, available: bool) -> Self {
        let button = self.disabled(!available);
        if available {
            button
        } else {
            button.cursor_default()
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::CursorStyle;

    use super::*;

    #[test]
    fn only_what_can_be_pressed_shows_the_hand() {
        let cursor = |available| {
            let mut button = word_button("a", "A", Room::Bar).available(available);
            button.style().mouse_cursor
        };
        assert_eq!(cursor(true), Some(CursorStyle::PointingHand));
        assert_eq!(cursor(false), Some(CursorStyle::Arrow));
    }
}
