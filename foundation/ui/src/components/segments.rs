//! A choice between a few options that are all visible.

use std::rc::Rc;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    App, ElementId, IntoElement, RenderOnce, Role, SharedString, Toggled, Window, div, px,
    transparent_black,
};

use crate::tokens::{radius, space, text};
use crate::{ActiveStrata as _, ToHsla as _};

/// Runs with the option that was picked.
type Choose<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;

/// Options side by side, one of them chosen.
#[derive(IntoElement)]
pub struct Segments<T: Copy + PartialEq + 'static> {
    label: &'static str,
    chosen: T,
    options: Vec<(T, &'static str)>,
    choose: Choose<T>,
    size: Size,
}

enum Size {
    Usual,
    Small,
}

impl<T: Copy + PartialEq + 'static> Segments<T> {
    /// `label` says what is chosen here. `choose` runs when the user picks.
    pub fn new(
        label: &'static str,
        chosen: T,
        options: impl IntoIterator<Item = (T, &'static str)>,
        choose: impl Fn(T, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            label,
            chosen,
            options: options.into_iter().collect(),
            choose: Rc::new(choose),
            size: Size::Usual,
        }
    }

    /// For narrow places such as the sidebar.
    #[must_use]
    pub const fn small(mut self) -> Self {
        self.size = Size::Small;
        self
    }
}

impl<T: Copy + PartialEq + 'static> RenderOnce for Segments<T> {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = cx.strata().palette();
        let (text, accent) = (palette.text.hsla(), palette.accent.hsla());
        let Self {
            label,
            chosen,
            options,
            choose,
            size,
        } = self;
        let (height, beside) = match size {
            Size::Usual => (px(26.0), px(12.0)),
            Size::Small => (px(24.0), px(8.0)),
        };
        let segment = |(option, title): (T, &'static str)| {
            let (is_chosen, choose) = (option == chosen, Rc::clone(&choose));
            div()
                .id(ElementId::from(title))
                .role(Role::RadioButton)
                .aria_label(SharedString::from(title))
                .aria_toggled(if is_chosen {
                    Toggled::True
                } else {
                    Toggled::False
                })
                .test_support()
                .tab_index(0)
                .h(height)
                .px(beside)
                .flex()
                .items_center()
                .rounded(radius::CONTROL - px(2.0))
                .border_1()
                .border_color(transparent_black())
                .cursor_pointer()
                .map(|segment| {
                    if is_chosen {
                        segment.bg(palette.selection.hsla()).text_color(text)
                    } else {
                        segment
                            .text_color(palette.muted.hsla())
                            .hover(|segment| segment.text_color(text))
                    }
                })
                .focus_visible(|segment| segment.border_color(accent))
                .on_click(move |_, window, cx| choose(option, window, cx))
                .child(title)
        };
        div()
            .id(ElementId::from(label))
            .role(Role::RadioGroup)
            .aria_label(SharedString::from(label))
            .flex()
            .flex_none()
            .p(px(2.0))
            .gap(space::TIGHT / 2.0)
            .rounded(radius::CONTROL)
            .bg(palette.raised.hsla())
            .border_1()
            .border_color(palette.hairline.hsla())
            .map(|group| match size {
                Size::Usual => group.text_sm(),
                Size::Small => group.text_size(text::SMALL),
            })
            .children(options.into_iter().map(segment).collect::<Vec<_>>())
            .test_support()
    }
}
