//! The choice of an accent colour: that of the theme, a few that go with everything, or any.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Entity, IntoElement, RenderOnce, Role, SharedString, Toggled, Window, div, px,
};
use onyx_theme::Color;
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::choices::Choose;

const COLORS: [(u32, &str); 8] = [
    (0x5f_c9a2, "Jade"),
    (0x4c_9fe0, "Blue"),
    (0x8b_84e8, "Violet"),
    (0xd9_7bc0, "Pink"),
    (0xe5_6b6f, "Red"),
    (0xe8_9450, "Orange"),
    (0xd9_b844, "Yellow"),
    (0x8f_9bab, "Grey"),
];

#[derive(IntoElement)]
struct Swatches {
    now: Option<Color>,
    choose: Choose<Option<Color>>,
    hex: Entity<InputState>,
}

pub(super) fn swatches(
    now: Option<Color>,
    choose: &Choose<Option<Color>>,
    hex: &Entity<InputState>,
) -> impl IntoElement + use<> {
    Swatches {
        now,
        choose: Rc::clone(choose),
        hex: hex.clone(),
    }
}

/// A colour that can be chosen.
pub(super) fn swatch(
    name: SharedString,
    color: Color,
    is_chosen: bool,
    cx: &App,
) -> impl StatefulInteractiveElement + IntoElement + use<> {
    let palette = cx.strata().palette();
    let ink = palette.text.hsla();
    div()
        .id(name.clone())
        .role(Role::RadioButton)
        .aria_label(name)
        .aria_toggled(if is_chosen {
            Toggled::True
        } else {
            Toggled::False
        })
        .test_support()
        .tab_index(0)
        .size(px(22.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(color.hsla())
        .border_2()
        .border_color(palette.sheet.hsla())
        .focus_visible(|swatch| swatch.border_color(ink))
        .cursor_pointer()
        // Not only another colour says which one it is.
        .when(is_chosen, |swatch| {
            let tick = Icon::new(IconName::Check).with_size(px(12.0));
            swatch.child(tick.text_color(palette.sheet.hsla()))
        })
}

impl RenderOnce for Swatches {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = COLORS.map(|(hex, name)| {
            let color = Color::hex(hex);
            let choose = Rc::clone(&self.choose);
            swatch(name.into(), color, self.now == Some(color), cx)
                .on_click(move |_, window, cx| choose(Some(color), window, cx))
        });
        div()
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .children(colors)
            .child(
                div()
                    .ml(space::SMALL)
                    .w(px(96.0))
                    .child(Input::new(&self.hex).small().aria_label("Any colour")),
            )
    }
}
