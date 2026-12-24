//! Shows where a dragged tab would open: beside a pane, or in it.

use gpui_kit::prelude::*;
use gpui_kit::{Bounds, Context, Pixels, Window, px};
use onyx_ui::tokens::{motion, radius};
use onyx_ui::{ActiveStrata as _, ToHsla as _};
use onyx_workbench::{Landing, Side};

use super::stage::placed;
use super::{Content, WorkspaceView};
use onyx_ui::Glide;

/// The preview keeps this distance to the edges of the pane.
const INSET: Pixels = px(6.0);

/// The preview and its motion. It stays a moment after the drag, to fade out.
#[derive(Default)]
pub(super) struct Overlay(Option<Shown>);

struct Shown {
    target: Bounds<Pixels>,
    place: Glide<Bounds<Pixels>>,
    strength: Glide<f32>,
}

impl<V: Content> WorkspaceView<V> {
    /// The preview, relative to the workspace.
    pub(super) fn overlay(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<V>> {
        let target = self.preview();
        let shown = match (&mut self.overlay.0, target) {
            (None, None) => return None,
            (Some(shown), Some(target)) => {
                shown.target = target;
                shown
            }
            (Some(shown), None) => shown,
            // It appears where it belongs, slightly smaller.
            (shown @ None, Some(target)) => shown.insert(Shown {
                target,
                place: Glide::from(target.dilate(px(-16.0)), window, cx),
                strength: Glide::from(0.0, window, cx),
            }),
        };
        let place = shown.place.to(shown.target, motion::normal(), window, cx);
        let strength = if target.is_some() { 1.0 } else { 0.0 };
        let strength = shown.strength.to(strength, motion::fast(), window, cx);
        if target.is_none() && strength <= 0.0 {
            self.overlay.0 = None;
            return None;
        }
        let accent = cx.strata().palette().accent.hsla();
        let preview = placed(place)
            .rounded(radius::PANEL)
            .bg(accent.opacity(0.14 * strength))
            .border_1()
            .border_color(accent.opacity(0.6 * strength));
        Some(preview)
    }

    /// The space a dropped tab would fill.
    fn preview(&self) -> Option<Bounds<Pixels>> {
        let landing = self.drag.as_ref()?.landing?;
        let card = self.cards.iter().find(|(pane, _)| *pane == landing.pane());
        let (_, card) = card?;
        let mut space = Bounds::new(card.origin - self.bounds.origin, card.size);
        match landing {
            // The strip already shows it.
            Landing::Strip { .. } => return None,
            Landing::Pane(_) => {}
            Landing::Edge { side, .. } => {
                let half = space.size.map(|length| length / 2.0);
                match side {
                    Side::Left => space.size.width = half.width,
                    Side::Top => space.size.height = half.height,
                    Side::Right => {
                        space.origin.x += half.width;
                        space.size.width = half.width;
                    }
                    Side::Bottom => {
                        space.origin.y += half.height;
                        space.size.height = half.height;
                    }
                }
            }
        }
        Some(space.dilate(-INSET))
    }
}
