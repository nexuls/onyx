//! Puts the list and what is chosen in it beside each other.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    Axis, Context, DragMoveEvent, FontWeight, Pixels, Role, Toggled, Window, div, px,
    transparent_black,
};
use onyx_ui::components::ResizeHandle;
use onyx_ui::tokens::{bar, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::RepositoryPage;
use crate::Part;

/// The rest is needed for what is chosen.
const LEFT_BESIDE: Pixels = px(240.0);

/// The edge of the list on its way.
struct DraggedEdge;

impl Render for DraggedEdge {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size(px(0.0))
    }
}

impl Render for RepositoryPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let part = self.panel.read(cx).part();
        let width = px(self.repositories.read(cx).looks().panel());
        let shown = self.shown(part).map(|shown| shown.view.clone());
        let panel = div()
            .flex_none()
            .w(width)
            .max_w_1_2()
            .h_full()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(palette.hairline.hsla())
            .child(tabs(part, cx))
            .child(div().flex_1().min_h_0().child(self.panel.clone()));
        let edge = ResizeHandle::new("panel-edge", "Resize the list", Axis::Horizontal)
            .flex_none()
            .w(space::SMALL)
            .ml(-space::SMALL)
            .h_full()
            .on_drag(DraggedEdge, |_, _, _, cx| cx.new(|_| DraggedEdge));
        div()
            .id("repository-page")
            .size_full()
            .flex()
            .overflow_hidden()
            .on_drag_move(
                cx.listener(|page, event: &DragMoveEvent<DraggedEdge>, _, cx| {
                    let width = event.event.position.x - event.bounds.left();
                    let width = width.min(event.bounds.size.width - LEFT_BESIDE);
                    page.repositories.update(cx, |repositories, cx| {
                        let looks = repositories.looks().with_panel(width.into());
                        repositories.set_looks(looks, cx);
                    });
                }),
            )
            .child(panel)
            .child(edge)
            .child(div().flex_1().min_w_0().h_full().children(shown))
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
