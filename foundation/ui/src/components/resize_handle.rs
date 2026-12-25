//! The gap between two areas, which can be dragged to resize them.
//!
//! The handle fills the gap and shows a line only under the pointer. What a drag
//! does is up to the view, which adds `on_drag` as on any other element.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Axis, CursorStyle, Div, ElementId, Interactivity, MouseButton, Role, SharedString,
    Stateful, Window, div, px, relative,
};

use crate::{ActiveStrata as _, Hover, ToHsla as _};

/// A draggable border. Give it a size and a place.
#[derive(IntoElement)]
pub struct ResizeHandle {
    base: Stateful<Div>,
    id: ElementId,
    label: SharedString,
    axis: Axis,
    whole: bool,
}

impl ResizeHandle {
    /// `axis` is the direction in which it moves, and `label` names what it
    /// resizes.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, axis: Axis) -> Self {
        let id = id.into();
        Self {
            base: div().id(id.clone()),
            id,
            label: label.into(),
            axis,
            whole: false,
        }
    }

    /// The line is as long as the handle, for handles that are short themselves.
    #[must_use]
    pub fn whole(mut self) -> Self {
        self.whole = true;
        self
    }
}

impl InteractiveElement for ResizeHandle {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for ResizeHandle {}

impl Styled for ResizeHandle {
    fn style(&mut self) -> &mut gpui_kit::StyleRefinement {
        self.base.style()
    }
}

impl RenderOnce for ResizeHandle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let hover = Hover::new(self.id, window, cx);
        let color = cx.strata().palette().muted.hsla();
        let line = div().rounded_full().bg(color.opacity(0.7 * hover.amount()));
        // Short, so that it reads as a grip and not as another border.
        let line = match self.axis {
            Axis::Horizontal if self.whole => line.w(px(2.0)).h_full(),
            Axis::Vertical if self.whole => line.h(px(2.0)).w_full(),
            Axis::Horizontal => line.w(px(3.0)).h(relative(0.12)).min_h(px(32.0)),
            Axis::Vertical => line.h(px(3.0)).w(relative(0.12)).min_w(px(32.0)),
        };
        self.base
            .role(Role::Splitter)
            .aria_label(self.label)
            .flex()
            .items_center()
            .justify_center()
            .cursor(match self.axis {
                Axis::Horizontal => CursorStyle::ResizeLeftRight,
                Axis::Vertical => CursorStyle::ResizeUpDown,
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_hover(hover.listener())
            .child(line)
            .test_support()
    }
}
