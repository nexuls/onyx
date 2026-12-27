//! The place of a film in its tab, card or sidebar, also while the film is somewhere else.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::Icon;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Entity, Role, black, div, px};
use onyx_player_ui::{Extent, PlayerView};
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

/// A film, unless it is on the stage or in the corner, since nothing can be drawn in two
/// places.
pub(crate) fn player(view: &Entity<PlayerView>, cx: &App) -> AnyElement {
    match view.read(cx).extent() {
        Extent::Inside => view.clone().into_any_element(),
        Extent::Theatre | Extent::Full => div().size_full().bg(black()).into_any_element(),
        Extent::Small => in_corner(view, cx).into_any_element(),
    }
}

/// Says where the film is, with the way back.
fn in_corner(view: &Entity<PlayerView>, cx: &App) -> impl IntoElement + use<> {
    let palette = cx.strata().palette();
    let words = "Playing in the small player";
    let back = view.clone();
    div()
        .id("in-the-corner")
        .role(Role::Status)
        .aria_label(words)
        .test_support()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(space::SMALL)
        .text_color(palette.muted.hsla())
        .child(Icon::new(IconName::PictureInPicture2).size(px(40.0)))
        .child(words)
        .child(
            word_button("bring-back", "Play it here", Room::Bar).on_click(move |_, _, cx| {
                back.update(cx, |film, cx| film.want(Extent::Inside, cx));
            }),
        )
}
