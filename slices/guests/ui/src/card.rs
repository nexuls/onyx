//! [`Card`]: somebody in the list of a talk. The speaker and the guests have the same list.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Div, Role, SharedString, div};
use onyx_ui::tokens::{radius, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

/// What a click on a card does, and what that is called.
pub(crate) struct Click {
    pub(crate) name: SharedString,
    pub(crate) act: Box<dyn Fn(&mut App)>,
}

/// What stands on a card.
pub(crate) struct Card {
    /// The speaker has 0, which no guest gets.
    pub(crate) number: usize,
    pub(crate) name: SharedString,
    pub(crate) state: &'static str,
    /// Then the card stands out.
    pub(crate) has_control: bool,
    /// Without it, the card is only looked at.
    pub(crate) click: Option<Click>,
    /// The small button at the end.
    pub(crate) button: Option<AnyElement>,
}

/// Everybody as cards, the speaker first.
pub(crate) fn cards(cards: impl IntoIterator<Item = AnyElement>) -> impl IntoElement {
    div()
        .id("guest-list")
        .role(Role::List)
        .aria_label("Everybody in this presentation")
        .test_support()
        .grid()
        .grid_cols(2)
        .gap(space::SMALL)
        .children(cards)
}

impl Card {
    pub(crate) fn draw(self, cx: &App) -> AnyElement {
        let palette = cx.strata().palette();
        let (border, back) = if self.has_control {
            (palette.accent, palette.selection)
        } else {
            (palette.hairline, palette.raised)
        };
        let label = SharedString::from(format!("{}: {}", self.name, self.state));
        let can_be_changed = self.click.is_some() || self.button.is_some();
        let state = div()
            .truncate()
            .text_size(text::SMALL)
            .when(!self.has_control, |it| it.text_color(palette.muted.hsla()))
            .child(self.state);
        let words = div()
            .id(("hand-control", self.number))
            .flex_1()
            .min_w_0()
            .pl(space::SMALL)
            .py(space::SMALL)
            .rounded_l(radius::CONTROL)
            .text_sm()
            .child(div().truncate().child(self.name))
            .child(state);
        let words = match self.click {
            None => words.into_any_element(),
            Some(Click { name, act }) => {
                let tip = name.clone();
                words
                    .role(Role::Button)
                    .aria_label(name)
                    .test_support()
                    .tab_index(0)
                    .cursor_pointer()
                    .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                    .focus_visible(|it| it.bg(palette.hover.hsla()))
                    .on_click(move |_, _, cx| act(cx))
                    .into_any_element()
            }
        };
        let frame: gpui_kit::Stateful<Div> = div().id(("guest", self.number));
        frame
            .role(Role::ListItem)
            .aria_label(label)
            .test_support()
            .min_w_0()
            .flex()
            .items_center()
            .pr(space::TIGHT)
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(border.hsla())
            .bg(back.hsla())
            .when(can_be_changed && !self.has_control, |it| {
                it.hover(|it| it.border_color(palette.muted.hsla()))
            })
            .child(words)
            .children(self.button)
            .into_any_element()
    }
}
