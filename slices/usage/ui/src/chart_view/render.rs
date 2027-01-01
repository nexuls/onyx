//! Draws the chart, the way up above it, and a note beside the pointer.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{ClickEvent, Context, Div, FontWeight, Pixels, Role, Window, canvas, div, px};
use onyx_ui::components::{Available as _, Room, icon_button};
use onyx_ui::tokens::{radius, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};
use onyx_usage::NodeKind;

use super::laid::{Accents, Laid};
use super::{ChartView, Chosen, Form, Pointed};
use crate::words;

/// Between the pointer and the note.
const APART: Pixels = px(14.0);

impl Render for ChartView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let (tree, laid) = (Arc::clone(&self.tree), Rc::clone(&self.laid));
        let (top, form) = (self.top, self.form);
        let accents = Accents {
            top,
            chosen: self.chosen,
            pointed: self.pointed.map(|it| it.node),
        };
        let chart = canvas(
            |_, _, _| (),
            move |place, (), window, cx| {
                let mut laid = laid.borrow_mut();
                let laid = match laid.take().filter(|it| it.fits(place)) {
                    Some(fitting) => laid.insert(fitting),
                    None => laid.insert(Laid::new(&tree, top, form, place)),
                };
                laid.paint(&tree, &accents, &palette, window, cx);
            },
        );
        let is_empty = self.tree.children(top).is_empty();
        let area = div()
            .id("usage-chart")
            .role(Role::Image)
            .aria_label(self.summary())
            .test_support()
            .relative()
            .flex_1()
            .min_h_0()
            .when(self.pointed.is_some(), gpui_kit::Styled::cursor_pointer)
            .on_mouse_move(cx.listener(|chart, event, _, cx| chart.hover(event, cx)))
            .on_hover(cx.listener(|chart, is_over, _, cx| {
                if !is_over {
                    chart.leave(cx);
                }
            }))
            .on_click(cx.listener(|chart, event: &ClickEvent, _, cx| {
                chart.press(event.position(), cx);
            }))
            .child(chart.absolute().size_full())
            .when(form == Form::Rings || is_empty, |area| {
                area.child(self.in_the_middle(is_empty, cx))
            })
            .children(self.pointed.and_then(|pointed| self.note(pointed, cx)));
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(space::SMALL)
            .child(self.head(cx))
            .child(area)
    }
}

impl ChartView {
    /// Which folder it is, and the way out of it.
    fn head(&self, cx: &Context<Self>) -> Div {
        let node = self.tree.node(self.top);
        let up = icon_button("usage-up", IconName::ArrowUp, Room::Row)
            .tooltip("Folder around it")
            .available(node.parent.is_some())
            .on_click(cx.listener(|chart, _, _, cx| {
                if let Some(parent) = chart.tree.node(chart.top).parent {
                    cx.emit(Chosen(parent));
                }
            }));
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(space::SMALL)
            .text_sm()
            .child(up)
            .child(div().min_w_0().truncate().child(words::name(node)))
    }

    fn in_the_middle(&self, is_empty: bool, cx: &Context<Self>) -> Div {
        let palette = cx.strata().palette();
        let around = div()
            .absolute()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center();
        if is_empty {
            let words = match self.tree.node(self.top).kind {
                NodeKind::Folder(onyx_usage::Reach::Whole) | NodeKind::File => "Nothing is in here",
                NodeKind::Folder(onyx_usage::Reach::Unreadable) => "This folder cannot be read",
                NodeKind::Folder(onyx_usage::Reach::Elsewhere) => "This is on another drive",
                NodeKind::Rest { .. } => "Small files",
            };
            return around.text_color(palette.muted.hsla()).child(words);
        }
        let node = self.tree.node(self.top);
        around
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(node.size.to_string()),
            )
            .child(
                div()
                    .text_size(text::SMALL)
                    .text_color(palette.muted.hsla())
                    .child(words::items(node.items)),
            )
    }

    /// What the pointer is on.
    fn note(&self, pointed: Pointed, cx: &Context<Self>) -> Option<Div> {
        let palette = cx.strata().palette();
        let place = self.laid.borrow().as_ref()?.place();
        let at = pointed.at - place.origin;
        let node = self.tree.node(pointed.node);
        let line = if self.tree.node(self.top).parent == Some(pointed.node) {
            "Go back to this folder".into()
        } else {
            let share = words::percent(self.tree.share(pointed.node, self.top));
            format!("{}, {share} of this", node.size)
        };
        let card = div()
            .absolute()
            .max_w(px(260.0))
            .px(space::SMALL)
            .py(space::TIGHT)
            .rounded(radius::CONTROL)
            .bg(palette.float.hsla())
            .border_1()
            .border_color(palette.hairline.hsla())
            .shadow_md()
            .text_size(text::SMALL)
            .child(div().truncate().child(words::name(node)))
            .child(div().text_color(palette.muted.hsla()).child(line));
        // Towards the middle there is room in every corner.
        let card = if at.x > place.size.width / 2.0 {
            card.right(place.size.width - at.x + APART)
        } else {
            card.left(at.x + APART)
        };
        Some(if at.y > place.size.height / 2.0 {
            card.bottom(place.size.height - at.y + APART)
        } else {
            card.top(at.y + APART)
        })
    }
}
