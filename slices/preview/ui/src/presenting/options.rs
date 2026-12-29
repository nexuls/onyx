//! What can be chosen for the tool in the hand: colours, widths, shapes, and clearing.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::Selectable as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, Role, Toggled, black, div, px};
use onyx_preview::{Hue, Shape, Tool, Width};
use onyx_ui::components::{Available as _, Room, icon_button, word_button};
use onyx_ui::tokens::{button, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::commands::{ClearAllSlides, ClearSlide, RedoDrawing, TALK, UndoDrawing};
use super::drawing::color;
use super::talk_view::TalkView;
use super::toolbox::{group, shape_icon};

impl TalkView {
    /// Nothing for the tools that leave the slide as it is.
    pub(super) fn options(&self, cx: &Context<Self>) -> Option<Div> {
        let tool = self.talk.read(cx).hand.tool;
        let row = div().flex().flex_wrap().items_center().gap(space::TIGHT);
        let row = match tool {
            Tool::Pointer | Tool::Laser => return None,
            Tool::Eraser => row,
            Tool::Shape => row
                .child(self.shapes(cx))
                .child(Self::line(cx))
                .child(self.look(cx)),
            Tool::Pen | Tool::Text => row.child(self.look(cx)),
        };
        let is_drawing = tool != Tool::Eraser;
        Some(
            row.when(is_drawing, |row| row.child(Self::line(cx)))
                .child(self.steps_back(cx)),
        )
    }

    /// Colours and widths.
    fn look(&self, cx: &Context<Self>) -> Div {
        let colors = group().children(Hue::ALL.map(|hue| self.color(hue, cx)));
        let widths = group().children(Width::ALL.map(|width| self.width(width, cx)));
        div()
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .child(colors)
            .child(Self::line(cx))
            .child(widths)
    }

    fn shapes(&self, cx: &Context<Self>) -> Div {
        let now = self.talk.read(cx).desk.shape;
        group().children(Shape::ALL.map(|shape| {
            let words = match shape {
                Shape::Line => "Line",
                Shape::Arrow => "Arrow",
                Shape::Rectangle => "Rectangle",
                Shape::Ellipse => "Ellipse",
            };
            icon_button(words, shape_icon(shape), Room::Bar)
                .accessibility_label(words)
                .tooltip(words)
                .selected(shape == now)
                .on_click(cx.listener(move |view, _, window, cx| {
                    view.take_keys(window, cx);
                    view.talk
                        .update(cx, |talk, cx| talk.arrange(|desk| desk.shape = shape, cx));
                }))
        }))
    }

    fn color(&self, hue: Hue, cx: &Context<Self>) -> AnyElement {
        let words = match hue {
            Hue::Red => "Red",
            Hue::Yellow => "Yellow",
            Hue::Green => "Green",
            Hue::Blue => "Blue",
            Hue::Black => "Black",
            Hue::White => "White",
        };
        let is_chosen = self.talk.read(cx).desk.hue == hue;
        let circle = div()
            .size(px(16.0))
            .rounded_full()
            .border_1()
            // Black and white are seen on any card.
            .border_color(gpui_kit::hsla(0.0, 0.0, 0.5, 0.6))
            .bg(color(hue));
        Self::choice(words, is_chosen, circle, cx)
            .on_click(cx.listener(move |view, _, window, cx| {
                view.take_keys(window, cx);
                view.talk
                    .update(cx, |talk, cx| talk.arrange(|desk| desk.hue = hue, cx));
            }))
            .into_any_element()
    }

    fn width(&self, width: Width, cx: &Context<Self>) -> AnyElement {
        let (words, side) = match width {
            Width::Thin => ("Thin", 4.0),
            Width::Medium => ("Medium", 8.0),
            Width::Thick => ("Thick", 13.0),
        };
        let is_chosen = self.talk.read(cx).desk.width == width;
        let text = cx.strata().palette().text.hsla();
        let dot = div().size(px(side)).rounded_full().bg(text);
        Self::choice(words, is_chosen, dot, cx)
            .on_click(cx.listener(move |view, _, window, cx| {
                view.take_keys(window, cx);
                view.talk
                    .update(cx, |talk, cx| talk.arrange(|desk| desk.width = width, cx));
            }))
            .into_any_element()
    }

    /// One of a few circles. The chosen one has a ring.
    fn choice(
        words: &'static str,
        is_chosen: bool,
        inside: Div,
        cx: &Context<Self>,
    ) -> impl StatefulInteractiveElement + IntoElement + use<> {
        let palette = cx.strata().palette();
        let ring = if is_chosen {
            palette.accent.hsla()
        } else {
            black().opacity(0.0)
        };
        div()
            .id(words)
            .role(Role::RadioButton)
            .aria_label(words)
            .aria_toggled(if is_chosen {
                Toggled::True
            } else {
                Toggled::False
            })
            .test_support()
            .size(button::ROW)
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .border_2()
            .border_color(ring)
            .cursor_pointer()
            .hover(|it| it.bg(palette.hover.hsla()))
            .child(inside)
    }

    fn steps_back(&self, cx: &Context<Self>) -> Div {
        let talk = self.talk.read(cx);
        let slide = talk.slide();
        let has_marks = !talk.ink.on(slide).is_empty();
        // Only the speaker's computer knows the steps.
        let is_guest = talk.role.is_guest();
        group()
            .child(
                self.button(IconName::Undo2, "Undo", &UndoDrawing)
                    .available(is_guest || talk.ink.has_before(slide)),
            )
            .child(
                self.button(IconName::Redo2, "Redo", &RedoDrawing)
                    .available(is_guest || talk.ink.has_after(slide)),
            )
            .child(self.clear("Clear slide", &ClearSlide).available(has_marks))
            .child(
                self.clear("Clear all", &ClearAllSlides)
                    .available(!talk.ink.is_empty()),
            )
    }

    fn clear(
        &self,
        words: &'static str,
        command: &(impl gpui_kit::Action + Clone),
    ) -> gpui_kit::component::button::Button {
        let sent = command.clone();
        let focus = self.focus().clone();
        word_button(words, words, Room::Bar)
            .ghost()
            .tooltip_with_action(words, command, Some(TALK))
            .on_click(move |_, window, cx| {
                window.focus(&focus, cx);
                focus.dispatch_action(&sent, window, cx);
            })
    }
}
