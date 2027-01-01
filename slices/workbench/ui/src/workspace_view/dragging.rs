//! What happens while a tab or a border is dragged.

use gpui_kit::{Bounds, Context, DragMoveEvent, EntityId, Pixels, Point, Window, point, px};
use onyx_ui::ActiveStrata as _;
use onyx_ui::tokens::{PaneSizes as _, bar};
use onyx_workbench::{Area, Axis, Landing, PaneId, Share, Spot, strip_position};

use super::{Content, WorkspaceView};
use crate::dragged::{DraggedDivider, DraggedTab};
use crate::tab::FLARE;

/// Dragging a border stops here. Below, a toolbar no longer fits.
const LEAST: [Pixels; 2] = [px(260.0), px(160.0)];

/// A tab in the hand of the user.
pub(super) struct Drag {
    pub(super) view: EntityId,
    /// Where in the tab it was taken.
    pub(super) grab: Pixels,
    pub(super) pointer: Point<Pixels>,
    /// Where it would go now. Nothing if it would stay.
    pub(super) landing: Option<Landing>,
}

impl<V: Content> WorkspaceView<V> {
    /// Brings a tab on screen, and its pane into focus.
    pub(super) fn select(&mut self, spot: Spot, window: &mut Window, cx: &mut Context<Self>) {
        self.change(window, cx, |workspace| {
            workspace.focus(spot.pane);
            workspace.focused_mut().tabs.select(spot.position);
        });
    }

    pub(super) fn drag_tab(
        &mut self,
        event: &DragMoveEvent<DraggedTab>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pointer = event.event.position;
        if let Some(drag) = &mut self.drag {
            drag.pointer = pointer;
        }
        let landing = self.landing();
        if let Some(drag) = &mut self.drag {
            drag.landing = landing;
            let in_strip = matches!(landing, Some(Landing::Strip { .. }));
            self.in_strip.set(in_strip);
            cx.notify();
        }
    }

    /// Where the dragged tab would go from where the pointer is.
    pub(super) fn landing(&self) -> Option<Landing> {
        let drag = self.drag.as_ref()?;
        let pointer = drag.pointer;
        let from = self.workspace.find(|view| view.entity_id() == drag.view)?;
        let mut cards = self.cards.iter();
        let (pane, card) = cards.find(|(_, card)| card.contains(&pointer))?;
        if pointer.y < card.top() + bar::HEADER {
            return self.landing_in_strip(*pane, from, drag);
        }
        let mut content = *card;
        content.origin.y += bar::HEADER;
        content.size.height -= bar::HEADER;
        let (x, y) = (f32::from(pointer.x), f32::from(pointer.y));
        let landing = Landing::on_content(*pane, area(content), x, y);
        self.workspace.would_move(from, landing).then_some(landing)
    }

    fn landing_in_strip(&self, pane: PaneId, from: Spot, drag: &Drag) -> Option<Landing> {
        let strip = *self.strips.get(&pane)?;
        let tabs = self.workspace.pane(pane)?.tabs.count();
        let others = if pane == from.pane { tabs - 1 } else { tabs };
        let width = Self::tab_width(strip, others + 1);
        let left =
            drag.pointer.x - drag.grab.min(width) - strip.left() - FLARE + self.scrolled(pane);
        let position = strip_position(left.into(), width.into(), others);
        Some(Landing::Strip { pane, position })
    }

    pub(super) fn drop_tab(
        &mut self,
        dropped: &DraggedTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let landing = self.drag.take().and_then(|drag| drag.landing);
        // It may have been closed with a key in the meantime.
        let from = self.workspace.find(|view| view.entity_id() == dropped.view);
        if let (Some(from), Some(landing)) = (from, landing) {
            self.change(window, cx, |workspace| workspace.move_tab(from, landing));
        }
        cx.notify();
    }

    pub(super) fn drag_divider(
        &mut self,
        event: &DragMoveEvent<DraggedDivider>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let DraggedDivider(split) = *event.drag(cx);
        let mut dividers = self.workspace.layout().dividers().into_iter();
        let Some(divider) = dividers.find(|divider| divider.split == split) else {
            return;
        };
        let gap = cx.strata().panes.between();
        let middle = point(gap / 2.0, gap / 2.0);
        let pointer = event.event.position - self.bounds.origin + middle;
        let around = divider.around;
        let (at, start, length, whole, least) = match divider.axis {
            Axis::Horizontal => {
                let whole = self.bounds.size.width;
                (pointer.x, around.left, around.width, whole, LEAST[0])
            }
            Axis::Vertical => {
                let whole = self.bounds.size.height;
                (pointer.y, around.top, around.height, whole, LEAST[1])
            }
        };
        let whole = whole + gap;
        let room = whole * length;
        // Where two do not fit, both get the same.
        let least = (least / room).min(0.5);
        let share = (at - whole * start) / room;
        let share = Share::new(share.clamp(least, 1.0 - least));
        self.workspace.set_share(split, share);
        self.resizing = true;
        cx.notify();
    }
}

fn area(bounds: Bounds<Pixels>) -> Area {
    Area {
        left: bounds.left().into(),
        top: bounds.top().into(),
        width: bounds.size.width.into(),
        height: bounds.size.height.into(),
    }
}
