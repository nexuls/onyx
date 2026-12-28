//! A number between two buttons, one for less and one for more.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{App, ElementId, IntoElement, RenderOnce, Role, SharedString, Window, div, px};

use super::button::{Available as _, Room, icon_button};
use crate::tokens::{radius, space};
use crate::{ActiveStrata as _, ToHsla as _};

type Step = Rc<dyn Fn(&mut Window, &mut App)>;

/// One of many values in a row, which are gone through one by one.
#[derive(IntoElement)]
pub struct Stepper {
    label: SharedString,
    value: SharedString,
    less: Option<Step>,
    more: Option<Step>,
}

impl Stepper {
    /// `label` says what the value is about.
    pub fn new(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            less: None,
            more: None,
        }
    }

    /// What the button for less does. Without it there is nothing less.
    #[must_use]
    pub fn less(mut self, step: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.less = Some(Rc::new(step));
        self
    }

    /// The same for more.
    #[must_use]
    pub fn more(mut self, step: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.more = Some(Rc::new(step));
        self
    }
}

impl RenderOnce for Stepper {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = cx.strata().palette();
        let Self {
            label,
            value,
            less,
            more,
        } = self;
        let button = |icon, word: &str, step: Option<Step>| {
            let name = SharedString::from(format!("{label}: {word}"));
            icon_button(ElementId::from(name.clone()), icon, Room::Row)
                .tooltip(name)
                .available(step.is_some())
                .on_click(move |_, window, cx| {
                    if let Some(step) = &step {
                        step(window, cx);
                    }
                })
        };
        div()
            .id(ElementId::from(label.clone()))
            .role(Role::SpinButton)
            .aria_label(label.clone())
            .aria_value(value.clone())
            .flex()
            .flex_none()
            .items_center()
            .p(px(2.0))
            .gap(space::TIGHT / 2.0)
            .rounded(radius::CONTROL)
            .bg(palette.raised.hsla())
            .border_1()
            .border_color(palette.hairline.hsla())
            .text_sm()
            .child(button(IconName::Minus, "less", less))
            // The buttons stay where they are while the value changes.
            .child(div().min_w(px(72.0)).flex().justify_center().child(value))
            .child(button(IconName::Plus, "more", more))
            .test_support()
    }
}
