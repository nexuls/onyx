//! Puts the list and what is chosen in it beside each other.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{Context, FontWeight, Role, Toggled, Window, div, transparent_black};
use onyx_ui::tokens::{bar, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::RepositoryPage;
use crate::Part;
use crate::beside::beside;

impl Render for RepositoryPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let part = self.panel.read(cx).part();
        let shown = self.shown(cx);
        let shown = shown.map(|shown| shown.view.clone().into_any_element());
        beside(
            "repository-page",
            tabs(part, cx),
            self.panel.clone(),
            shown,
            &self.repositories,
            cx,
        )
    }
}

/// The choice between the two, each with a line below while it is in front.
fn tabs(part: Part, cx: &Context<RepositoryPage>) -> impl IntoElement + use<> {
    let palette = cx.strata().palette();
    let tab = |this: Part, title: &'static str| {
        let chosen = this == part;
        let (text, muted, accent) = (
            palette.text.hsla(),
            palette.muted.hsla(),
            palette.accent.hsla(),
        );
        div()
            .id(title)
            .role(Role::RadioButton)
            .aria_label(title)
            .aria_toggled(if chosen {
                Toggled::True
            } else {
                Toggled::False
            })
            .test_support()
            .tab_index(0)
            .flex_1()
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .text_sm()
            .cursor_pointer()
            .border_b_2()
            .border_color(if chosen { accent } else { transparent_black() })
            .focus_visible(|tab| tab.bg(palette.hover.hsla()))
            .map(|tab| {
                if chosen {
                    tab.text_color(text).font_weight(FontWeight::MEDIUM)
                } else {
                    tab.text_color(muted).hover(|tab| tab.text_color(text))
                }
            })
            .on_click(cx.listener(move |page, _, window, cx| page.show(this, window, cx)))
            .child(title)
    };
    div()
        .id("parts")
        .role(Role::RadioGroup)
        .aria_label("Shown at the left")
        .flex_none()
        .h(bar::HEADER)
        .mb(space::SMALL)
        .flex()
        .border_b_1()
        .border_color(palette.hairline.hsla())
        .child(tab(Part::Changes, "Changes"))
        .child(tab(Part::History, "History"))
}
