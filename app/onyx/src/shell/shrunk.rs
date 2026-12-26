//! [`Shrunk`]: draws something smaller than it is, for a movement.
//!
//! GPUI cannot scale what it draws, except single icons. This makes the box and the
//! words smaller instead. Icons and the heights of rows stay, which nobody sees in
//! something that fades and moves at the same time.

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId,
    Pixels, Window, div, px, relative,
};

/// The words change by steps of this size, because each size of a letter has to be
/// drawn anew.
const STEP: f32 = 0.25;

/// `content` at this scale, in the middle of the room and near its top.
pub(super) fn shrunk(content: AnyElement, scale: f32) -> impl IntoElement {
    let missing = 1.0 - scale;
    div()
        .absolute()
        .left(relative(missing / 2.0))
        // What is in a sidebar begins at the top, and shrinks towards its own middle.
        .top(relative(missing / 5.0))
        .w(relative(scale))
        .h(relative(scale))
        .child(Shrunk { content, scale })
}

struct Shrunk {
    content: AnyElement,
    scale: f32,
}

impl Shrunk {
    fn with_words<T>(
        &mut self,
        window: &mut Window,
        draw: impl FnOnce(&mut AnyElement, &mut Window) -> T,
    ) -> T {
        let size = words(window.rem_size(), self.scale);
        window.with_rem_size(Some(size), |window| draw(&mut self.content, window))
    }
}

/// The size of the words, which is exactly the usual one at the end.
fn words(usual: Pixels, scale: f32) -> Pixels {
    if scale >= 1.0 {
        return usual;
    }
    px((f32::from(usual) * scale / STEP).round() * STEP)
}

impl Element for Shrunk {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let layout = self.with_words(window, |content, window| content.request_layout(window, cx));
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.with_words(window, |content, window| {
            content.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.with_words(window, |content, window| content.paint(window, cx));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_shrink_in_steps_and_end_as_they_were() {
        let usual = px(15.1);
        assert_eq!(words(usual, 1.0), usual);
        assert_eq!(words(px(15.0), 0.9), px(13.5));
        assert_eq!(words(px(15.0), 0.905), px(13.5));
    }
}
