//! Draws a dialog: the title, the places beside the files, and the bar.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Role, StyleRefinement, Window, div, px};
use onyx_picker_ui::{Accept, CONTEXT, Leave};
use onyx_preview_ui::TogglePreview;
use onyx_ui::components::{WindowBar, WindowControls, WindowEdge, grip};
use onyx_ui::tokens::{PaneSizes as _, Panes, radius, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _, smooth_wheel};

use super::PickerWindow;
use super::beside::Beside;

/// How wide the places are. Nobody works here for long enough to change that.
const PLACES: gpui_kit::Pixels = px(190.0);

impl Render for PickerWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let panes = cx.strata().panes;
        let around = panes.around();
        let line = palette.hairline.hsla();
        let head = WindowBar::new()
            .pl(space::LARGE)
            .child(WindowControls::new(WindowEdge::Left))
            .child(
                grip()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .child(div().truncate().child(self.title.clone())),
            )
            .child(WindowControls::new(WindowEdge::Right));
        let filled = StyleRefinement::default().size_full();
        let places = div()
            .id("sidebar")
            .role(Role::Navigation)
            .aria_label("Sidebar")
            .test_support()
            .flex_none()
            .w(PLACES)
            .h_full()
            .child(self.places.clone().cached(filled));
        let files = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .bg(palette.sheet.hsla())
            .border_color(line)
            .map(|files| match panes {
                Panes::Cards => files.border_1().rounded(radius::CARD),
                Panes::Joined => files.border_l_1().border_t_1().border_b_1(),
            })
            .child(self.files.clone());
        div()
            .id("picker")
            .role(Role::Main)
            .aria_label(self.title.clone())
            .test_support()
            .key_context(CONTEXT)
            .on_action(cx.listener(|picker, _: &TogglePreview, _, cx| {
                picker.beside.update(cx, Beside::toggle);
            }))
            .on_action(cx.listener(|picker, _: &Leave, window, cx| {
                // From a field on the card, such as the one for finding.
                if !picker.stop_peeking(window, cx) {
                    picker.bar.update(cx, |bar, cx| bar.leave(window, cx));
                }
            }))
            .on_action(cx.listener(|picker, _: &Accept, window, cx| {
                // The bar may have a question, which has to be seen.
                picker.stop_peeking(window, cx);
                picker.bar.update(cx, |bar, cx| bar.accept(window, cx));
            }))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.base.hsla())
            .text_color(palette.text.hsla())
            .child(smooth_wheel(window, cx))
            .child(div().flex_none().pr(px(6.0)).child(head))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap(space::GAP)
                    .pr(around)
                    .child(places)
                    .child(files),
            )
            .child(self.bar.clone())
            .children(self.card(cx))
    }
}
