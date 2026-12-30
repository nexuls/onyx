//! [`WindowBar`]: a row with buttons or tabs at the top of a window, which also moves it.
//!
//! Windows asks which part of the window is below the mouse, and the first answer counts.
//! The title bar of GPUI Kit says "title" for everything in it. That hid the window buttons,
//! which Windows has to know as such. Other buttons still heard of a press, but unless they
//! stopped it, as the tabs do and "New tab" did not, Windows began to move the window and
//! kept the release. Here only a [`grip`] is a title, so no button has to think of that.
//! Elsewhere the bar of the Kit is right: it moves the window only by its own handlers.

use gpui_kit::StyleRefinement;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::TitleBar;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Window, WindowControlArea, div, px, transparent_black};

use crate::tokens::bar;

/// A row at the top of a window, without a colour and a line of its own. What is empty in it
/// has to be a [`grip`].
#[derive(IntoElement, Default)]
pub struct WindowBar {
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl WindowBar {
    /// An empty bar.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl Styled for WindowBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for WindowBar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for WindowBar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let mut row = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .children(self.children);
        row.style().gap = self.style.gap.clone();
        if cfg!(target_os = "windows") {
            let mut whole = div().w_full().h(bar::HEADER).flex().items_center();
            whole.style().refine(&self.style);
            return whole.child(row).into_any_element();
        }
        #[allow(clippy::disallowed_methods, reason = "never on Windows")]
        let mut whole = TitleBar::new()
            .window_controls(false)
            .h(bar::HEADER)
            .pl(px(0.0))
            .border_b_0()
            .bg(transparent_black());
        whole.style().refine(&self.style);
        whole.child(row).into_any_element()
    }
}

/// An empty part of a [`WindowBar`], by which the window is moved. Nothing that can be
/// pressed may lie in it or over it. It has no size of its own.
#[must_use]
pub fn grip() -> impl IntoElement + ParentElement + Styled {
    div()
        .id(GRIP)
        .window_control_area(WindowControlArea::Drag)
        .test_support()
}

/// How tests find the grips.
pub const GRIP: &str = "window-grip";
