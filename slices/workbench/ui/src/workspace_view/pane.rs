//! One pane, as a card or from edge to edge: a header with tabs, the view below it, and a
//! line about it.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Role, Window, canvas, div, px};
use onyx_ui::components::WindowBar;
use onyx_ui::tokens::{PaneSizes as _, Panes, bar, motion, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};
use onyx_workbench::{Area, Placement};

use super::{Content, WorkspaceView};
use onyx_ui::Glide;

/// How visible the content of a tab is when it is chosen. Not zero, because a
/// blank moment looks like waiting.
const FAINT: f32 = 0.2;

impl<V: Content> WorkspaceView<V> {
    pub(super) fn pane(
        &mut self,
        placement: Placement,
        enters: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<V> {
        let id = placement.pane;
        let palette = cx.strata().palette();
        let several = self.workspace.count() > 1;
        let focused = self.workspace.focused().id() == id;
        let has_keys = several && focused;
        let (accent, hairline) = (palette.accent.hsla().opacity(0.55), palette.hairline.hsla());
        let panes = cx.strata().panes;
        let view = self.workspace.pane(id).map(|pane| pane.tabs.current());
        let view = view.unwrap_or_else(|| self.current()).clone();

        let shown = view.entity_id();
        let known = self.arrivals.get(&id);
        if known.is_none_or(|(before, _)| *before != shown) {
            let start = match known {
                Some(_) => FAINT,
                // Its content may still be loading, and would pop up.
                None if enters => 0.0,
                None => 1.0,
            };
            let glide = Glide::from(start, window, cx);
            self.arrivals.insert(id, (shown, glide));
        }
        let visible = self.arrivals.get(&id).map(|(_, glide)| glide.clone());
        let visible = visible.map_or(1.0, |glide| glide.to(1.0, motion::normal(), window, cx));

        div()
            .id(("pane", usize::try_from(id.number()).unwrap_or(0)))
            .role(Role::Group)
            .aria_label("Pane")
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .map(|pane| match panes {
                Panes::Cards => pane
                    .rounded(panes.corner())
                    .border_1()
                    .border_color(if has_keys { accent } else { hairline }),
                Panes::Joined => pane.relative(),
            })
            .bg(palette.sheet.hsla())
            // Before the press reaches what is inside, which may want the focus
            // for itself.
            .capture_any_mouse_down(cx.listener(move |view, _, window, cx| {
                if view.workspace.focused().id() != id {
                    view.change(window, cx, |workspace| workspace.focus(id));
                }
            }))
            .child(self.header(placement, window, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .opacity(visible)
                    .child(view),
            )
            .child(self.footer(placement, window, cx))
            // Without a border of its own, it has the accent above its tabs.
            .when(has_keys && panes == Panes::Joined, |pane| {
                let line = div().absolute().top_0().left_0().right_0().h(px(1.0));
                pane.child(line.bg(accent))
            })
            .test_support()
    }

    /// The tabs. The space beside them moves the window, as there is no title
    /// bar.
    fn header(
        &self,
        placement: Placement,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<V> {
        let id = placement.pane;
        let palette = cx.strata().palette();
        let corners = corners(placement.area);
        let leading = corners.top_left.then(|| (self.chrome.leading)(window, cx));
        let trailing = corners
            .top_right
            .then(|| (self.chrome.trailing)(window, cx));
        let this = cx.entity();
        let strip = canvas(
            move |bounds, window, cx| {
                let mut strip = this.update(cx, |view, cx| view.strip(id, bounds, window, cx));
                let size = bounds.size.map(Into::into);
                strip.prepaint_as_root(bounds.origin, size, window, cx);
                strip
            },
            |_, mut strip, window, cx| strip.paint(window, cx),
        );
        div()
            .relative()
            .flex_none()
            .h(bar::HEADER)
            // Children are not cut at round corners, so they have to be round
            // themselves, inside of the border.
            .rounded_t((cx.strata().panes.corner() - px(1.0)).max(px(0.0)))
            .bg(palette.base.hsla())
            .child(
                // The tab on screen covers this line.
                div()
                    .absolute()
                    .bottom_0()
                    .w_full()
                    .h(px(1.0))
                    .bg(palette.hairline.hsla()),
            )
            .child(
                WindowBar::new()
                    .children(leading)
                    .child(strip.flex_1().min_w_0().h_full())
                    .children(trailing),
            )
    }

    /// A line below the view. It also keeps the view away from the round corners,
    /// where children are not cut.
    fn footer(
        &self,
        placement: Placement,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<V> {
        let Some(about) = (self.chrome.footer)(placement.pane, window, cx) else {
            return div().flex_none().h(cx.strata().panes.corner());
        };
        let last = corners(placement.area).bottom_right;
        let corner = last.then(|| (self.chrome.corner)(window, cx));
        div()
            .flex_none()
            .h(bar::FOOTER)
            .px(space::SMALL)
            .flex()
            .items_center()
            .gap(space::SMALL)
            .border_t_1()
            .border_color(cx.strata().palette().hairline.hsla())
            .child(div().flex_1().min_w_0().h_full().child(about))
            .children(corner)
    }
}

/// Which corners of the window a pane is at.
#[derive(Debug, PartialEq, Eq)]
struct Corners {
    top_left: bool,
    top_right: bool,
    bottom_right: bool,
}

fn corners(area: Area) -> Corners {
    // Shares add up to one only within the precision of the numbers.
    const NEAR: f32 = 0.001;
    let top = area.top < NEAR;
    let right = area.left + area.width > 1.0 - NEAR;
    let bottom = area.top + area.height > 1.0 - NEAR;
    Corners {
        top_left: top && area.left < NEAR,
        top_right: top && right,
        bottom_right: bottom && right,
    }
}

#[cfg(test)]
mod tests {
    use onyx_workbench::{Axis, Share, Side};

    use super::*;

    #[test]
    fn exactly_one_pane_holds_each_corner() {
        let at = |area| {
            let corners = corners(area);
            (corners.top_left, corners.top_right, corners.bottom_right)
        };
        assert_eq!(at(Area::WHOLE), (true, true, true));
        let (left, right) = Area::WHOLE.cut(Axis::Horizontal, Share::new(0.3));
        let (upper, lower) = right.cut(Axis::Vertical, Share::new(0.7));
        assert_eq!(at(left), (true, false, false));
        assert_eq!(at(upper), (false, true, false));
        assert_eq!(at(lower), (false, false, true));
        assert_eq!(at(Area::WHOLE.half(Side::Bottom)), (false, false, true));
    }
}
