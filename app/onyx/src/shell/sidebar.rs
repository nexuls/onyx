//! The sidebar: the switch between Onyx and Geode, the places or the tree of Geode,
//! and below them the line of [`super::foot`].

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::TitleBar;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Axis, ClickEvent, Context, DragMoveEvent, IntoElement, MouseButton, Pixels, Render,
    Role, StyleRefinement, Window, div, px, transparent_black,
};
use onyx_ui::Logo;
use onyx_ui::components::{ResizeHandle, WindowEdge};
use onyx_ui::tokens::{bar, space};
use onyx_workbench::Sidebar;

use super::chrome::{TRAFFIC_LIGHTS, window_controls};
use super::switcher::{sidebar_button, switch};
use super::{Shell, switcher};

/// The longer of the two names in its head.
const NAME: Pixels = px(52.0);

/// The edge of the sidebar on its way. Nothing follows the pointer but the
/// sidebar itself.
struct DraggedEdge;

impl Render for DraggedEdge {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size(px(0.0))
    }
}

impl Shell {
    /// The sidebar, `shown` pixels of it. It keeps its width while it slides
    /// out, so nothing in it is squeezed. What is in it keeps its distance on the left
    /// only: on the right the gap before the panes does that.
    pub(super) fn sidebar(
        &self,
        shown: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let width = px(self.sidebar.width());
        let inside = div()
            .absolute()
            .top_0()
            .bottom_0()
            .right_0()
            .w(width)
            .py(space::GAP)
            .flex()
            .flex_col()
            .child(self.head(window, cx))
            .child(self.passing_pages(window, cx))
            .child(self.foot.clone());
        div()
            .id("sidebar")
            .role(Role::Navigation)
            .aria_label("Sidebar")
            .test_support()
            .relative()
            .flex_none()
            .h_full()
            .w(shown)
            .overflow_hidden()
            .when(shown > px(0.0), |sidebar| sidebar.child(inside))
    }

    /// The sidebar of the explorer.
    pub(super) fn explorer_sidebar(&self) -> AnyElement {
        // Drawn again only when a place changes, not in each frame of a movement
        // elsewhere.
        let filled = StyleRefinement::default().size_full();
        self.places.clone().cached(filled).into_any_element()
    }

    /// In line with the tabs beside it. It moves the window, as they do.
    fn head(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let current = self.on_screen();
        let around = space::SMALL * 3.0 + TRAFFIC_LIGHTS + switcher::WIDTH;
        // Half a name says nothing.
        let has_room = px(self.sidebar.width()) >= NAME + around;
        let title = match current {
            Logo::Onyx => "Onyx",
            Logo::Geode => "Geode",
        };
        let name = div()
            .flex_1()
            .min_w_0()
            .opacity(self.arrived())
            .children(has_room.then_some(title));
        // A press here must not move the window.
        let button = || div().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        let shell = cx.weak_entity();
        TitleBar::new()
            .window_controls(false)
            .h(bar::HEADER)
            // With the gap below, in line with the icons of the places.
            .pl(space::SMALL + TRAFFIC_LIGHTS)
            .border_b_0()
            .bg(transparent_black())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(space::SMALL)
                    .child(window_controls(WindowEdge::Left, &shell))
                    .child(button().child(switch(current, &shell, window, cx)))
                    .child(name)
                    .child(button().child(sidebar_button(true, &shell, cx))),
            )
    }

    /// The gap beside the sidebar. It can be dragged, also to pull a closed
    /// sidebar out again.
    pub(super) fn sidebar_edge(cx: &mut Context<Self>) -> impl IntoElement + use<> {
        ResizeHandle::new("sidebar-edge", "Resize sidebar", Axis::Horizontal)
            .flex_none()
            .h_full()
            .w(space::GAP)
            .on_drag(DraggedEdge, |_, _, _, cx| cx.new(|_| DraggedEdge))
            .on_click(cx.listener(|shell, event: &ClickEvent, _, cx| {
                if event.click_count() == 2 {
                    shell.change_sidebar(cx, Sidebar::reset);
                }
            }))
    }

    /// Lets the sidebar follow its dragged edge.
    pub(super) fn follow_edge<E: InteractiveElement>(frame: E, cx: &mut Context<Self>) -> E {
        frame.on_drag_move(
            cx.listener(|shell, event: &DragMoveEvent<DraggedEdge>, _, cx| {
                let left = event.event.position.x - event.bounds.left();
                let width = (left - space::GAP / 2.0).into();
                shell.change_sidebar(cx, |sidebar| sidebar.drag_to(width));
            }),
        )
    }
}
