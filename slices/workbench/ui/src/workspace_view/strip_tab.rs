//! One tab in a strip, and what the mouse does with it.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, ClickEvent, Context, MouseButton, MouseDownEvent, Pixels, Role, Window, div, px,
};
use onyx_ui::components::{Room, icon_button};
use onyx_ui::tokens::{radius, space};
use onyx_ui::{ActiveStrata as _, Hover, MenuCommands as _, ToHsla as _, hover_on_base};
use onyx_workbench::Spot;

use super::dragging::Drag;
use super::strip::Item;
use super::{Content, WorkspaceEvent, WorkspaceView};
use crate::dragged::DraggedTab;
use crate::tab::{face, hit_area, lifted, shade, surface};
use crate::{CloseTab, NewTab, SplitDown, SplitRight, TabState};

/// Narrower tabs have no room for a button beside their title.
const ROOM_TO_CLOSE: Pixels = px(72.0);

impl<V: Content> WorkspaceView<V> {
    /// The tab at its place, on its surface if it is on screen.
    pub(super) fn tab(
        &self,
        item: &Item<V>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = cx.strata().palette();
        // Held or left behind, it is not part of the content below.
        let connected = item.current && !item.held && !item.away;
        div()
            .absolute()
            .left(item.left)
            .top_0()
            .h_full()
            .w(item.width)
            .when(item.away, |tab| tab.opacity(0.35))
            .when(connected, |tab| tab.child(surface(item.width, &palette)))
            .child(hit_area(item.width).child(self.words(item, window, cx)))
            .into_any_element()
    }

    /// Icon, title and button, and everything the mouse can do.
    fn words(
        &self,
        item: &Item<V>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<V> {
        let palette = cx.strata().palette();
        let spot = item.spot;
        let id = ("tab", item.view.entity_id());
        let hover = Hover::new(id, window, cx);
        let label = self.label(&item.view, cx);
        let raised = item.current || item.held;
        let focused = self.workspace.focused().id() == spot.pane;
        let text = if raised && focused || item.held {
            palette.text
        } else {
            palette.muted
        };
        let only = self.workspace.count() == 1 && self.workspace.focused().tabs.count() == 1;
        // On the tab on screen the button is always there. On others it comes
        // with the pointer.
        // It takes the place of the dot when the pointer comes.
        let unsaved = label.state == TabState::Unsaved;
        let close = if raised && !unsaved {
            1.0
        } else {
            hover.amount()
        };
        let name = if unsaved {
            format!("{}, not saved", label.title).into()
        } else {
            label.title.clone()
        };
        let has_close = !only && item.width >= ROOM_TO_CLOSE;

        let (this, pressed) = (cx.weak_entity(), item.view.clone());
        let dragged = DraggedTab {
            view: item.view.entity_id(),
            label: label.clone(),
            width: item.width,
            in_strip: Rc::clone(&self.in_strip),
        };
        let tab = div()
            .id(id)
            .role(Role::Tab)
            .aria_label(name)
            .aria_selected(item.current)
            .size_full()
            .pl(space::MEDIUM - space::TIGHT)
            .pr(space::TIGHT)
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .rounded(radius::CONTROL)
            .overflow_hidden()
            .cursor_pointer()
            .text_sm()
            .text_color(text.hsla())
            .when(item.held, |tab| lifted(tab, &palette))
            .when(!raised, |tab| {
                tab.child(shade().bg(hover_on_base(&palette).opacity(hover.amount())))
            })
            .on_hover(hover.listener())
            // At once, so that a tab is on screen while it is dragged. The strip
            // would move the window otherwise.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, event: &MouseDownEvent, window, cx| {
                    view.select(spot, window, cx);
                    if event.click_count == 2 {
                        cx.emit(WorkspaceEvent::PressedTwice(pressed.clone()));
                    }
                    cx.stop_propagation();
                }),
            )
            // The commands of the menu are for the tab on screen.
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |view, _, window, cx| view.select(spot, window, cx)),
            )
            .on_aux_click(cx.listener(move |view, event: &ClickEvent, window, cx| {
                if event.is_middle_click() {
                    view.close(spot, window, cx);
                }
            }))
            .on_drag(dragged, move |dragged, grab, window, cx| {
                // Fails only while the window closes.
                let _ = this.update(cx, |view, cx| {
                    view.in_strip.set(true);
                    view.drag = Some(Drag {
                        view: dragged.view,
                        grab: grab.x,
                        pointer: window.mouse_position(),
                        landing: None,
                    });
                    cx.notify();
                });
                cx.new(|_| dragged.clone())
            });
        Self::with_files(tab, item.view.entity_id(), label.folder.clone(), cx)
            .child(face(&label, palette.muted.hsla()))
            .children(Self::end(spot, unsaved, close, has_close, cx))
            .test_support()
            .context_menu(|menu, _, _| {
                menu.command("New tab", IconName::Plus, NewTab)
                    .separator()
                    .command("Split right", IconName::Columns2, SplitRight)
                    .command("Split down", IconName::Rows2, SplitDown)
                    .separator()
                    .command("Close tab", IconName::X, CloseTab)
            })
    }

    /// The button to close, and the dot of something unsaved in its place.
    fn end(
        spot: Spot,
        unsaved: bool,
        close: f32,
        has_close: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoIterator<Item = AnyElement> + use<V> {
        let dot = unsaved.then(|| {
            div()
                .absolute()
                // In the middle of the button.
                .right(px(12.5))
                .size(px(7.0))
                .rounded_full()
                .bg(cx.strata().palette().accent.hsla())
                .opacity(1.0 - close)
                .into_any_element()
        });
        let button = has_close.then(|| {
            let button = icon_button("close", IconName::X, Room::Row)
                .tooltip("Close tab")
                .on_click(cx.listener(move |view, _, window, cx| {
                    cx.stop_propagation();
                    view.close(spot, window, cx);
                }));
            let button = div()
                .flex_none()
                .opacity(close)
                // The press would bring the tab on screen first.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(button);
            button.into_any_element()
        });
        dot.into_iter().chain(button)
    }
}
