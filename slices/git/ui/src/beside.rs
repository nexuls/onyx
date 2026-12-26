//! Puts a list and what is chosen in it beside each other, with an edge that can be moved.
//!
//! All such pages share one width, which is remembered.

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Axis, Context, DragMoveEvent, Entity, Pixels, Stateful, Window, div, px,
};
use onyx_ui::components::ResizeHandle;
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::Repositories;

/// The rest is needed for what is chosen.
const LEFT_BESIDE: Pixels = px(240.0);

/// The edge of the list on its way.
struct DraggedEdge;

impl Render for DraggedEdge {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size(px(0.0))
    }
}

/// `above` stands over the list, and `shown` beside both.
pub(crate) fn beside(
    id: &'static str,
    above: impl IntoElement,
    list: impl IntoElement,
    shown: Option<AnyElement>,
    repositories: &Entity<Repositories>,
    cx: &App,
) -> Stateful<gpui_kit::Div> {
    let palette = cx.strata().palette();
    let width = px(repositories.read(cx).looks().panel());
    let repositories = repositories.clone();
    let panel = div()
        .flex_none()
        .w(width)
        .max_w_1_2()
        .h_full()
        .flex()
        .flex_col()
        .border_r_1()
        .border_color(palette.hairline.hsla())
        .child(above)
        .child(div().flex_1().min_h_0().child(list));
    let edge = ResizeHandle::new("panel-edge", "Resize the list", Axis::Horizontal)
        .flex_none()
        .w(space::SMALL)
        .ml(-space::SMALL)
        .h_full()
        .on_drag(DraggedEdge, |_, _, _, cx| cx.new(|_| DraggedEdge));
    div()
        .id(id)
        .size_full()
        .flex()
        .overflow_hidden()
        .on_drag_move(move |event: &DragMoveEvent<DraggedEdge>, _, cx| {
            let width = event.event.position.x - event.bounds.left();
            let width = width.min(event.bounds.size.width - LEFT_BESIDE);
            repositories.update(cx, |repositories, cx| {
                let looks = repositories.looks().with_panel(width.into());
                repositories.set_looks(looks, cx);
            });
        })
        .child(panel)
        .child(edge)
        .child(div().flex_1().min_w_0().h_full().children(shown))
}
