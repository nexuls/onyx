//! [`Moving`]: an area that can be between two others while panes make room.

use gpui_kit::base::motion::Interpolate;
use onyx_workbench::Area;

/// An area between two others.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Moving(pub(crate) Area);

impl Interpolate for Moving {
    fn interpolate(&self, target: &Self, progress: f32) -> Self {
        let (from, to) = (self.0, target.0);
        let between = |from: f32, to: f32| from + (to - from) * progress;
        Self(Area {
            left: between(from.left, to.left),
            top: between(from.top, to.top),
            width: between(from.width, to.width),
            height: between(from.height, to.height),
        })
    }
}
