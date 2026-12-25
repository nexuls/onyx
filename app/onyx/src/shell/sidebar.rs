//! The sidebar: the name of the app, the places or the tree of Geode, and the way
//! to the settings.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{Icon, Sizable as _, TitleBar};
use gpui_kit::prelude::*;
use gpui_kit::{
    Axis, ClickEvent, Context, DragMoveEvent, FontWeight, IntoElement, MouseButton, Pixels, Render,
    Role, StyleRefinement, Window, div, px, transparent_black,
};
use onyx_ui::components::{ResizeHandle, WindowEdge};
use onyx_ui::tokens::{bar, motion, radius, space};
use onyx_ui::{ActiveStrata as _, Hover, ToHsla as _, hover_on_base};
use onyx_workbench::Sidebar;

use super::Shell;
use super::chrome::{TRAFFIC_LIGHTS, icon_button, window_controls};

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
    /// out, so nothing in it is squeezed.
    pub(super) fn sidebar(
        &self,
        shown: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let width = px(self.sidebar.width());
        // Drawn again only when a place changes, not in each frame of a movement
        // elsewhere.
        let filled = StyleRefinement::default().size_full();
        let body = match &self.geode {
            Some(geode) => geode.tree.clone().cached(filled).into_any_element(),
            None => self.places.clone().cached(filled).into_any_element(),
        };
        let arrived = self.arrival.to(1.0, motion::normal(), window, cx);
        let inside = div()
            .absolute()
            .top_0()
            .bottom_0()
            .right_0()
            .w(width)
            .py(space::GAP)
            .flex()
            .flex_col()
            .child(self.head(cx))
            .children(self.geode_list(window, cx))
            .child(div().flex_1().min_h_0().opacity(arrived).child(body))
            .child(Self::foot(window, cx));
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

    /// In line with the tabs beside it. It moves the window, as they do.
    fn head(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let title = if self.geode.is_some() {
            "Geode"
        } else {
            "Onyx"
        };
        let name = div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(space::SMALL)
            .child(
                Icon::new(IconName::Gem)
                    .with_size(px(16.0))
                    .text_color(palette.accent.hsla()),
            )
            .child(div().font_weight(FontWeight::MEDIUM).child(title));
        let leave = self.geode.is_some().then(|| {
            icon_button("close-geode", IconName::X, "Back to the explorer")
                .on_click(cx.listener(|shell, _, window, cx| shell.show_explorer(window, cx)))
        });
        let add = self.geode.is_some().then(|| Self::add_geode(cx));
        let hide = icon_button(
            "close-sidebar",
            IconName::PanelLeftClose,
            "Hide sidebar (F9)",
        );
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
                    .child(window_controls(WindowEdge::Left, &cx.weak_entity()))
                    .child(name)
                    .child(
                        div()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .flex()
                            .items_center()
                            .children(add)
                            .child(
                                hide.on_click(
                                    cx.listener(|shell, _, _, cx| shell.toggle_sidebar(cx)),
                                ),
                            )
                            .children(leave),
                    ),
            )
    }

    fn foot(window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let accent = palette.accent.hsla();
        let hover = Hover::new("settings-row", window, cx);
        div().flex_none().px(space::SMALL).child(
            div()
                .id("settings-row")
                .role(Role::Button)
                .aria_label("Settings")
                .tab_index(0)
                .h(px(32.0))
                .px(space::SMALL - px(1.0))
                .border_1()
                .border_color(transparent_black())
                .focus_visible(|row| row.border_color(accent))
                .flex()
                .items_center()
                .gap(space::SMALL)
                .rounded(radius::CONTROL)
                .bg(hover_on_base(&palette).opacity(hover.amount()))
                .text_sm()
                .text_color(palette.muted.hsla())
                .on_hover(hover.listener())
                .on_click(cx.listener(|shell, _, window, cx| shell.toggle_settings(window, cx)))
                .child(Icon::new(IconName::Settings).with_size(px(16.0)))
                .child("Settings")
                .test_support(),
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
