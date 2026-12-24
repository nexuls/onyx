//! The vein: a thin band of colour that marks a place.
//!
//! It has four permitted uses, listed in the design system. Always pair it with
//! a second cue, such as bold text or a label.

use gpui_kit::{App, IntoElement, RenderOnce, Styled as _, Window, div, px};

use crate::tokens::Vein;
use crate::{ActiveStrata as _, ToHsla as _};

/// A vertical band that fills the height of its container.
#[derive(IntoElement)]
pub struct VeinBand {
    vein: Vein,
}

impl VeinBand {
    /// A band in the given colour.
    #[must_use]
    pub fn new(vein: Vein) -> Self {
        Self { vein }
    }
}

impl RenderOnce for VeinBand {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div().w(px(3.0)).h_full().flex_none().rounded_full().bg(cx
            .strata()
            .palette()
            .vein(self.vein)
            .hsla())
    }
}
