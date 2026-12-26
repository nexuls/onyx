//! Puts the heading, the list and the diff together.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{Axis, Context, DragMoveEvent, Pixels, Role, Window, div, px};
use onyx_git::Way;
use onyx_ui::components::ResizeHandle;
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::ChangesView;
use crate::actions::{
    CHANGES, NextChange, NextFile, PreviousChange, PreviousFile, ReadAgain, StageLines,
    UnstageLines,
};

/// Most names fit, with some of their folder.
pub(super) const USUAL: Pixels = px(240.0);
/// Narrower, and names can no longer be told apart.
const LEAST: Pixels = px(120.0);
/// The lines need the rest.
const LEFT_FOR_LINES: Pixels = px(200.0);

/// The edge of the list on its way. Nothing follows the pointer but the list.
struct DraggedEdge;

impl Render for DraggedEdge {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size(px(0.0))
    }
}

impl Render for ChangesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.catch_up(cx);
        let palette = cx.strata().palette();
        let list = self.list.as_ref().map(|list| {
            div()
                .relative()
                .flex_none()
                .h_full()
                .w(list.width)
                .pt(space::TIGHT)
                .border_r_1()
                .border_color(palette.hairline.hsla())
                .child(list.files.clone())
        });
        let edge = self.list.as_ref().map(|list| Self::edge(list.width));
        let body = div()
            .flex_1()
            .min_h_0()
            .relative()
            .flex()
            .children(list)
            .child(div().flex_1().min_w_0().h_full().child(self.diff.clone()))
            .children(edge)
            .on_drag_move(
                cx.listener(|view, event: &DragMoveEvent<DraggedEdge>, _, cx| {
                    let width = event.event.position.x - event.bounds.left();
                    let most = (event.bounds.size.width - LEFT_FOR_LINES).max(LEAST);
                    if let Some(list) = &mut view.list {
                        list.width = width.clamp(LEAST, most);
                        cx.notify();
                    }
                }),
            );
        div()
            .id("changes")
            .role(Role::Group)
            .aria_label(self.title())
            .test_support()
            .key_context(CHANGES)
            .on_action(cx.listener(|view, _: &ReadAgain, _, cx| view.refresh(cx)))
            // The list has the keys, but these are about the diff.
            .on_action(cx.listener(|view, _: &PreviousFile, _, cx| {
                view.diff.update(cx, |diff, cx| diff.step_file(false, cx));
            }))
            .on_action(cx.listener(|view, _: &NextFile, _, cx| {
                view.diff.update(cx, |diff, cx| diff.step_file(true, cx));
            }))
            .on_action(cx.listener(|view, _: &PreviousChange, _, cx| {
                view.diff.update(cx, |diff, cx| diff.step_change(false, cx));
            }))
            .on_action(cx.listener(|view, _: &NextChange, _, cx| {
                view.diff.update(cx, |diff, cx| diff.step_change(true, cx));
            }))
            .on_action(cx.listener(|view, _: &StageLines, _, cx| {
                view.diff.update(cx, |diff, cx| diff.stage(Way::Stage, cx));
            }))
            .on_action(cx.listener(|view, _: &UnstageLines, _, cx| {
                view.diff
                    .update(cx, |diff, cx| diff.stage(Way::Unstage, cx));
            }))
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .text_color(palette.text.hsla())
            .child(self.heading(window, cx))
            .child(body)
    }
}

impl ChangesView {
    /// Lies on the border, which itself is too thin to be caught.
    fn edge(at: Pixels) -> impl IntoElement {
        ResizeHandle::new("list-edge", "Resize list", Axis::Horizontal)
            .absolute()
            .top_0()
            .left(at - space::SMALL / 2.0)
            .w(space::SMALL)
            .h_full()
            .on_drag(DraggedEdge, |_, _, _, cx| cx.new(|_| DraggedEdge))
    }
}
