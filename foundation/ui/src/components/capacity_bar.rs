//! Shows how full a volume is, as a bar and in words.
//!
//! The bar turns to the danger colour when little space is left. The text says
//! the same in numbers, for people who cannot tell the colours apart.

use gpui_kit::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, px, relative,
};
use onyx_core::Capacity;

use crate::tokens::{Vein, space};
use crate::{ActiveStrata as _, ToHsla as _};

/// From this share on, the volume counts as nearly full.
const NEARLY_FULL_PERCENT: u8 = 90;

/// A capacity bar with a line of text below it.
#[derive(IntoElement)]
pub struct CapacityBar {
    label: SharedString,
    capacity: Capacity,
    vein: Vein,
}

impl CapacityBar {
    /// A bar for the named volume, in that volume's vein colour.
    pub fn new(label: impl Into<SharedString>, capacity: Capacity, vein: Vein) -> Self {
        Self {
            label: label.into(),
            capacity,
            vein,
        }
    }
}

impl RenderOnce for CapacityBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = cx.strata().palette();
        let percent = self.capacity.used_percent();
        let fill = if percent >= NEARLY_FULL_PERCENT {
            palette.danger
        } else {
            palette.vein(self.vein)
        };
        let words = format!("{} free of {}", self.capacity.free(), self.capacity.total());

        div()
            .id(self.label.clone())
            .role(Role::Meter)
            .aria_label(self.label)
            .aria_value(words.clone())
            .flex()
            .flex_col()
            .gap(space::TIGHT)
            .child(
                div()
                    .h(px(4.0))
                    .w_full()
                    .rounded_full()
                    .bg(palette.hairline.hsla())
                    .child(
                        div()
                            .h_full()
                            .rounded_full()
                            .w(relative(f32::from(percent) / 100.0))
                            .bg(fill.hsla()),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(palette.muted.hsla())
                    .child(words),
            )
    }
}
