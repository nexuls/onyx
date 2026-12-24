//! A card: one choice of a group, with a picture and a name.
//!
//! Cards of a group act as radio buttons. The chosen one has an accent
//! border and a tick, so it does not depend on colour alone.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Div, ElementId, Pixels, Role, SharedString, Toggled, Window, div, px,
};
use onyx_theme::Palette;
use onyx_ui::ToHsla as _;
use onyx_ui::components::SettingsGroup;
use onyx_ui::tokens::{radius, space};

const BORDER: Pixels = px(2.0);

/// Cards that belong together, `columns` of them beside each other.
pub(crate) fn group(title: &'static str, columns: u16, cards: Vec<AnyElement>) -> SettingsGroup {
    SettingsGroup::new(title).child(
        div()
            .id(title)
            .role(Role::RadioGroup)
            .aria_label(title)
            .mt(space::TIGHT)
            .grid()
            .grid_cols(columns)
            .gap(space::MEDIUM)
            .children(cards),
    )
}

/// One choice. `picture` fills the top of the card.
pub(crate) fn card(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    chosen: bool,
    picture: Div,
    palette: &Palette,
    choose: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let title = title.into();
    let (accent, hairline) = (palette.accent, palette.hairline);
    let (text, muted) = (palette.text, palette.muted);
    let inner = radius::PANEL - BORDER;
    let border = if chosen { accent } else { hairline };
    div()
        .id(id)
        .role(Role::RadioButton)
        .aria_label(title.clone())
        .aria_toggled(if chosen {
            Toggled::True
        } else {
            Toggled::False
        })
        .test_support()
        .tab_index(0)
        .min_w_0()
        .rounded(radius::PANEL)
        .border(BORDER)
        .border_color(border.hsla())
        .cursor_pointer()
        .when(!chosen, |card| {
            card.hover(|card| card.border_color(muted.hsla()))
        })
        // Neither the accent nor grey, so that it also shows on the chosen card.
        .focus_visible(|card| card.border_color(text.hsla()))
        .on_click(move |_, window, cx| choose(window, cx))
        // Children are not clipped to round corners, so they are rounded too.
        .child(picture.rounded_t(inner))
        .child(
            div()
                .h(px(32.0))
                .rounded_b(inner)
                .px(space::SMALL)
                .flex()
                .items_center()
                .gap(space::TIGHT)
                .bg(palette.raised.hsla())
                .border_t_1()
                .border_color(hairline.hsla())
                .text_sm()
                .child(div().flex_1().min_w_0().truncate().child(title))
                .when(chosen, |row| {
                    let tick = Icon::new(IconName::Check).with_size(px(16.0));
                    row.child(tick.text_color(accent.hsla()))
                }),
        )
        .into_any_element()
}
