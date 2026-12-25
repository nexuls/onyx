//! Shows how full a volume is, as a bar.
//!
//! The bar turns to the danger colour when little space is left. Put the free space
//! in words beside it, for people who cannot tell the colours apart.

use gpui_kit::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px, relative,
};
use onyx_core::Capacity;

use crate::tokens::Vein;
use crate::{ActiveStrata as _, ToHsla as _};

const HEIGHT: Pixels = px(4.0);
/// From this share on, the volume counts as nearly full.
const NEARLY_FULL_PERCENT: u8 = 90;

/// A bar that fills up with the volume. Programs that read the screen aloud get the
/// numbers from it.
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

        // Round at both ends, so a volume that is nearly empty shows as a dot.
        let least = if percent == 0 { px(0.0) } else { HEIGHT };
        div()
            .id(self.label.clone())
            .role(Role::Meter)
            .aria_label(self.label)
            .aria_value(words)
            .w_full()
            .h(HEIGHT)
            .rounded_full()
            .bg(palette.hairline.hsla())
            .child(
                div()
                    .h_full()
                    .rounded_full()
                    .min_w(least)
                    .w(relative(f32::from(percent) / 100.0))
                    .bg(fill.hsla()),
            )
    }
}
