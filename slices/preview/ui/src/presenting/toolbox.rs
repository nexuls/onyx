//! The buttons of a talk. They float over the slides, or stand below the slide for the speaker.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::Selectable as _;
use gpui_kit::component::button::Button;
use gpui_kit::prelude::*;
use gpui_kit::{Action, Context, Div, Role, SharedString, div, px};
use onyx_preview::{Scene, Shade, Shape, Strip, Tool};
use onyx_ui::components::{Available as _, Room, icon_button};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::commands::{
    BlackScreen, MoveStrip, NextSlide, PreviousSlide, ShowAllSlides, TALK, TakePointer, TakeShape,
    ToggleEraser, ToggleLaser, TogglePen, ToggleText, WhiteScreen,
};
use super::talk_view::TalkView;

/// Buttons that belong together.
pub(super) fn group() -> Div {
    div().flex().items_center().gap(px(2.0))
}

pub(super) const fn shape_icon(shape: Shape) -> IconName {
    match shape {
        Shape::Line => IconName::Slash,
        Shape::Arrow => IconName::MoveUpRight,
        Shape::Rectangle => IconName::Square,
        Shape::Ellipse => IconName::Circle,
    }
}

impl TalkView {
    /// Between two groups.
    pub(super) fn line(cx: &Context<Self>) -> Div {
        div()
            .flex_none()
            .w(px(1.0))
            .h(px(18.0))
            .mx(space::TIGHT)
            .bg(cx.strata().palette().hairline.hsla())
    }

    /// Back and on, with the number of the slide between.
    pub(super) fn steps(&self, cx: &Context<Self>) -> Div {
        let talk = self.talk.read(cx);
        let show = &talk.show;
        let may_choose = talk.role.may_choose();
        let is_grid = matches!(show.scene(), Scene::Grid { .. });
        let place = SharedString::from(format!("{} / {}", show.slide() + 1, show.count()));
        let back = self
            .button(IconName::ChevronLeft, "Previous slide", &PreviousSlide)
            .available(is_grid || show.slide() > 0);
        let on = self
            .button(IconName::ChevronRight, "Next slide", &NextSlide)
            .available(is_grid || show.next().is_some());
        group()
            .children(may_choose.then_some(back))
            .child(
                div()
                    .id("place")
                    .role(Role::Status)
                    .aria_label(place.clone())
                    .test_support()
                    .min_w(px(52.0))
                    .text_center()
                    .text_size(text::SMALL)
                    .text_color(cx.strata().palette().muted.hsla())
                    .child(place),
            )
            .children(may_choose.then_some(on))
    }

    pub(super) fn tools(&self, cx: &Context<Self>) -> Div {
        let talk = self.talk.read(cx);
        let (now, shape) = (talk.hand.tool, shape_icon(talk.desk.shape));
        let accent = cx.strata().palette().accent.hsla();
        // A ground alone is hardly seen from where a speaker stands.
        let chosen = |button: Button, tool| {
            button
                .selected(now == tool)
                .when(now == tool, |button| button.text_color(accent))
        };
        group()
            .child(chosen(
                self.button(IconName::MousePointer2, "Pointer", &TakePointer),
                Tool::Pointer,
            ))
            .child(chosen(
                self.button(IconName::Target, "Laser", &ToggleLaser),
                Tool::Laser,
            ))
            .child(chosen(
                self.button(IconName::Pen, "Pen", &TogglePen),
                Tool::Pen,
            ))
            .child(chosen(
                self.button(IconName::Eraser, "Eraser", &ToggleEraser),
                Tool::Eraser,
            ))
            .child(chosen(
                self.button(IconName::Type, "Text", &ToggleText),
                Tool::Text,
            ))
            .child(chosen(
                self.button(shape, "Shapes", &TakeShape),
                Tool::Shape,
            ))
    }

    /// Where the other slides are, and what is shown instead of one.
    pub(super) fn views(&self, cx: &Context<Self>) -> Div {
        let talk = self.talk.read(cx);
        let scene = talk.show.scene();
        group()
            .child(
                self.button(IconName::LayoutGrid, "All slides", &ShowAllSlides)
                    .selected(matches!(scene, Scene::Grid { .. })),
            )
            .child(self.strip_button(IconName::PanelLeft, Strip::Left, cx))
            .child(self.strip_button(IconName::PanelBottom, Strip::Bottom, cx))
            .child(
                self.button(IconName::Moon, "Black screen", &BlackScreen)
                    .selected(scene == Scene::Empty(Shade::Black)),
            )
            .child(
                self.button(IconName::Sun, "White screen", &WhiteScreen)
                    .selected(scene == Scene::Empty(Shade::White)),
            )
    }

    fn strip_button(&self, icon: IconName, strip: Strip, cx: &Context<Self>) -> Button {
        let is_there = self.talk.read(cx).strip(self.part) == strip;
        let words = match strip {
            Strip::Left => "Slides on the left",
            Strip::Bottom => "Slides below",
            Strip::Hidden => "No slides beside",
        };
        icon_button(words, icon, Room::Bar)
            .accessibility_label(words)
            .tooltip_with_action(words, &MoveStrip, Some(TALK))
            .selected(is_there)
            .on_click(cx.listener(move |view, _, window, cx| {
                view.take_keys(window, cx);
                let strip = if is_there { Strip::Hidden } else { strip };
                let part = view.part;
                view.talk
                    .update(cx, |talk, cx| talk.put_strip(part, strip, cx));
            }))
    }

    /// A button that does the same as a key.
    pub(super) fn button(
        &self,
        icon: IconName,
        words: &'static str,
        command: &(impl Action + Clone),
    ) -> Button {
        let sent = command.clone();
        let focus = self.focus().clone();
        icon_button(words, icon, Room::Bar)
            .accessibility_label(words)
            .tooltip_with_action(words, command, Some(TALK))
            .on_click(move |_, window, cx| {
                window.focus(&focus, cx);
                focus.dispatch_action(&sent, window, cx);
            })
    }
}
