//! Draws the sidebar with its tabs, and lets its edge be dragged.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Axis, ClickEvent, Context, DragMoveEvent, EntityId, Pixels, Render, Role, Window,
    div, px,
};
use onyx_preview::Panel;
use onyx_properties_ui::overview;
use onyx_ui::components::{PageTab, PageTabs, ResizeHandle};
use onyx_ui::tokens::{motion, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::Aside;
use super::subject::{Subject, Tab};

/// "Permissions" with its icon, and some air.
const ROOM_FOR_WORDS: Pixels = px(116.0);

/// The edge on its way. Nothing follows the pointer but the sidebar itself.
struct DraggedEdge(EntityId);

impl Render for DraggedEdge {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size(px(0.0))
    }
}

impl Render for Aside {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let target = if self.is_shown() { 1.0 } else { 0.0 };
        let way = self.way.to(target, motion::slow(), window, cx);
        // It is there even without a width, because an edge that was pushed far in can
        // still be pulled out again.
        let place = div()
            .relative()
            .h_full()
            .w(self.width * way)
            .overflow_hidden()
            .on_drag_move(
                cx.listener(|aside, event: &DragMoveEvent<DraggedEdge>, window, cx| {
                    // Every folder on screen hears this.
                    if event.drag(cx).0 == cx.entity_id() {
                        let width = event.bounds.right() - event.event.position.x;
                        aside.change(window, cx, |panel| panel.drag_to(width.into()));
                    }
                }),
            );
        place.when(way > 0.0, |place| place.child(self.content(cx)))
    }
}

impl Aside {
    fn tabs(&self, cx: &Context<Self>) -> Option<PageTabs<Tab>> {
        let subject = self.subject.as_ref()?;
        let tabs = subject.tabs();
        // A single one is no choice.
        if tabs.len() < 2 {
            return None;
        }
        let tab = |tab: &Tab| {
            let (title, icon) = match tab {
                Tab::Preview => ("Preview", IconName::Image),
                Tab::Properties(page) => (page.title(), page.icon()),
            };
            PageTab {
                page: *tab,
                title,
                icon,
            }
        };
        let aside = cx.weak_entity();
        let strip = PageTabs::new(
            ("aside-mark", cx.entity_id()),
            subject.front(self.wanted),
            tabs.iter().map(tab).collect(),
            move |tab, window, cx| {
                // Fails only when the folder was closed.
                let _ = aside.update(cx, |aside, cx| aside.turn_to(tab, window, cx));
            },
        );
        let needed: Pixels = tabs.iter().map(|_| ROOM_FOR_WORDS).sum();
        Some(if self.width >= needed {
            strip
        } else {
            strip.only_icons()
        })
    }

    /// The content of the tab in front.
    fn page(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let page = match (self.front()?, &self.subject) {
            (Tab::Preview, _) => div()
                .size_full()
                .p(space::MEDIUM)
                .child(self.glance.clone())
                .into_any_element(),
            (Tab::Properties(_), Some(Subject::Many { kinds, size })) => {
                overview(*kinds, *size, cx).into_any_element()
            }
            (Tab::Properties(_), _) => self.pages.as_ref()?.view.clone().into_any_element(),
        };
        Some(page)
    }

    /// Has its final width while it slides in, so nothing in it is squeezed.
    fn content(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let sheet = palette.sheet.hsla();
        let id = cx.entity_id();
        let edge = ResizeHandle::new("preview-edge", "Resize preview", Axis::Horizontal)
            .absolute()
            .left_0()
            .top_0()
            .bottom_0()
            .w(space::SMALL)
            .on_drag(DraggedEdge(id), move |_, _, _, cx| {
                cx.new(|_| DraggedEdge(id))
            })
            .on_click(cx.listener(|aside, event: &ClickEvent, window, cx| {
                if event.click_count() == 2 {
                    aside.change(window, cx, Panel::reset);
                }
            }));
        div()
            .id("preview")
            .role(Role::Complementary)
            .aria_label("About what is chosen")
            .test_support()
            .absolute()
            .left_0()
            .top_0()
            .bottom_0()
            .w(self.width)
            // The files below have all their room again while it slides out.
            .bg(sheet)
            .border_l_1()
            .border_color(palette.hairline.hsla())
            .child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .children(self.tabs(cx))
                    .child(div().flex_1().min_h_0().children(self.page(cx))),
            )
            .child(edge)
    }
}
