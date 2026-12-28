//! The bar above the slides while they do not fill the screen. The window can be moved with
//! it, for when it came up on the wrong screen and the desktop decides where windows go.

use std::time::Duration;

use gpui_kit::component::TitleBar;
use gpui_kit::prelude::*;
use gpui_kit::{Context, MouseButton, Window, div};
use onyx_ui::components::{WindowControls, WindowEdge};
use onyx_ui::tokens::{bar, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::talk_view::TalkView;

/// So long the desktop may take to give the whole screen. A bar would only flash up.
const SOON: Duration = Duration::from_secs(1);

impl TalkView {
    pub(super) fn title(
        &mut self,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if window.is_fullscreen() {
            self.was_full = true;
            return None;
        }
        let now = cx.background_executor().now();
        if !self.was_full && now.duration_since(self.opened) < SOON {
            return None;
        }
        let palette = cx.strata().palette();
        let name = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_color(palette.muted.hsla())
            .child(self.talk.read(cx).name.clone());
        let controls = div()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .pr(space::TIGHT)
            .child(WindowControls::new(WindowEdge::Right));
        Some(
            TitleBar::new()
                .window_controls(false)
                .h(bar::HEADER)
                .border_color(palette.hairline.hsla())
                .bg(palette.base.hsla())
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(space::SMALL)
                        .child(WindowControls::new(WindowEdge::Left))
                        .child(name)
                        .child(controls),
                ),
        )
    }
}
