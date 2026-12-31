//! What the questions on a card have in common.
//!
//! They stand over the dimmed window, where the app puts them. Each says in its title what
//! it is about, and puts the answers at the end.

use crate::tokens::space;
use gpui_kit::prelude::*;
use gpui_kit::{Div, FontWeight, Role, SharedString, Stateful, div};

/// A card with its question. The rest goes below that. Tests find it once it has
/// `test_support`, which would hide what kind of element it is.
#[must_use]
pub fn card(id: &'static str, title: SharedString) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::AlertDialog)
        .aria_label(title.clone())
        .p(space::LARGE)
        .flex()
        .flex_col()
        .gap(space::MEDIUM)
        .text_sm()
        .child(
            div()
                .text_lg()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
}

/// The place for the answers, the harmless one first.
#[must_use]
pub fn answers() -> Div {
    div().flex().flex_wrap().gap(space::SMALL).justify_end()
}
