//! The bar above the slides while they do not fill the screen. The window can be moved with
//! it, for when it came up on the wrong screen and the desktop decides where windows go.

use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{Context, Window, div};
use onyx_ui::components::{WindowBar, WindowControls, WindowEdge, grip};
use onyx_ui::tokens::space;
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
        let name = grip()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .text_color(palette.muted.hsla())
            .child(div().truncate().child(self.talk.read(cx).name.clone()));
        Some(
            WindowBar::new()
                .px(space::TIGHT)
                .gap(space::SMALL)
                .border_b_1()
                .border_color(palette.hairline.hsla())
                .bg(palette.base.hsla())
                .child(WindowControls::new(WindowEdge::Left))
                .child(name)
                .child(WindowControls::new(WindowEdge::Right)),
        )
    }
}
