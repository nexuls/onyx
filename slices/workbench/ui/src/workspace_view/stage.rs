//! Puts the cards, the borders between them and the drop preview in place.

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Axis, Bounds, ClickEvent, Context, Pixels, Window, div, point, px, size,
};
use onyx_ui::components::ResizeHandle;
use onyx_ui::tokens::{motion, space};
use onyx_workbench::{Area, Axis as SplitAxis, Divider, Share};

use super::{Content, WorkspaceView};
use crate::dragged::DraggedDivider;
use crate::glide::Moving;
use onyx_ui::Glide;

impl<V: Content> WorkspaceView<V> {
    /// Everything in the workspace, which fills `bounds`.
    pub(super) fn stage(
        &mut self,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.bounds = bounds;
        let placements = self.workspace.layout().placements();
        let exists = |pane| placements.iter().any(|found| found.pane == pane);
        self.strips.retain(|pane, _| exists(*pane));
        self.strip_motion.retain(|pane, _| exists(*pane));
        self.arrivals.retain(|pane, _| exists(*pane));
        self.areas.retain(|pane, _| exists(*pane));
        // The first panes are just there. Later ones grow out of an edge.
        let first_time = self.areas.is_empty();

        self.cards.clear();
        let mut stage = div().relative().size_full();
        for placement in &placements {
            let (pane, area) = (placement.pane, placement.area);
            let glide = self.areas.entry(pane).or_insert_with(|| {
                let start = match placement.outer {
                    Some(side) if !first_time => area.flat(side),
                    _ => area,
                };
                Glide::from(Moving(start), window, cx)
            });
            let speed = if self.resizing {
                motion::none()
            } else {
                motion::slow()
            };
            let Moving(now) = glide.to(Moving(area), speed, window, cx);
            let card = card(now, bounds.size);
            // Drops go by where the panes will be.
            self.cards
                .push((pane, to_window(self::card(area, bounds.size), bounds)));
            stage = stage.child(placed(card).child(self.pane(*placement, window, cx)));
        }
        for divider in self.workspace.layout().dividers() {
            stage = stage.child(Self::divider(&divider, bounds.size, cx));
        }
        let overlay = self.overlay(window, cx);
        stage.children(overlay).into_any_element()
    }

    fn divider(
        divider: &Divider,
        size: gpui_kit::Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<V> {
        let split = divider.split;
        let (first, _) = divider.around.cut(divider.axis, divider.share);
        let beside = card(first, size);
        let (axis, gap) = match divider.axis {
            SplitAxis::Horizontal => (
                Axis::Horizontal,
                Bounds::new(
                    point(beside.right(), beside.top()),
                    gpui_kit::size(space::GAP, beside.size.height),
                ),
            ),
            SplitAxis::Vertical => (
                Axis::Vertical,
                Bounds::new(
                    point(beside.left(), beside.bottom()),
                    gpui_kit::size(beside.size.width, space::GAP),
                ),
            ),
        };
        let number = usize::try_from(split.number()).unwrap_or(0);
        placed(gap).child(
            ResizeHandle::new(("divider", number), "Resize panes", axis)
                .size_full()
                .on_drag(DraggedDivider(split), |dragged, _, _, cx| {
                    cx.new(|_| *dragged)
                })
                .on_click(cx.listener(move |view, event: &ClickEvent, _, cx| {
                    if event.click_count() == 2 {
                        view.workspace.set_share(split, Share::HALF);
                        cx.notify();
                    }
                })),
        )
    }
}

/// A box at an exact place.
pub(super) fn placed(bounds: Bounds<Pixels>) -> gpui_kit::Div {
    div()
        .absolute()
        .left(bounds.left())
        .top(bounds.top())
        .w(bounds.size.width)
        .h(bounds.size.height)
}

/// Turns fractions into a card that keeps a gap to its neighbours but none to
/// the edges of the workspace.
pub(super) fn card(area: Area, whole: gpui_kit::Size<Pixels>) -> Bounds<Pixels> {
    let (width, height) = (whole.width + space::GAP, whole.height + space::GAP);
    let across = |part: f32, whole: Pixels| (part * whole - space::GAP).max(px(0.0));
    Bounds::new(
        point(area.left * width, area.top * height),
        size(across(area.width, width), across(area.height, height)),
    )
}

pub(super) fn to_window(card: Bounds<Pixels>, workspace: Bounds<Pixels>) -> Bounds<Pixels> {
    Bounds::new(card.origin + workspace.origin, card.size)
}

#[cfg(test)]
mod tests {
    use onyx_workbench::Side;

    use super::*;

    #[test]
    fn cards_touch_the_edges_and_keep_one_gap_between_them() {
        let whole = size(px(808.0), px(400.0));
        let left = card(Area::WHOLE.half(Side::Left), whole);
        let right = card(Area::WHOLE.half(Side::Right), whole);
        assert_eq!(left.left(), px(0.0));
        assert_eq!(right.left() - left.right(), space::GAP);
        assert_eq!(right.right(), whole.width);
        assert_eq!(left.size.height, whole.height);
    }
}
