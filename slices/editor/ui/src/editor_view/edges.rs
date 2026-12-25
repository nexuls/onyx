//! Lets the text fade out where it goes on, and draws the scrollbar above that.
//!
//! The Kit scrolls the text itself and keeps the handle to it. It hands out the
//! position only to whoever draws the scrollbar, so this does both.

use std::rc::Rc;

use gpui_kit::base::input::{EditorScrollbarContext, EditorScrollbarRenderer};
use gpui_kit::base::{Scrollbar, ScrollbarAxis, ScrollbarHandle as _};
use gpui_kit::component::input::EditorState;
use gpui_kit::prelude::*;
use gpui_kit::{Axis, WeakEntity, div, px};
use onyx_ui::{ActiveStrata as _, ToHsla as _, edge_fade};

/// What an editor draws in place of the scrollbar of the Kit.
pub(super) fn renderer(editor: WeakEntity<EditorState>) -> EditorScrollbarRenderer {
    Rc::new(move |place: EditorScrollbarContext, _, cx| {
        let surface = cx.strata().palette().sheet.hsla();
        let most = place.content_size() - place.viewport_bounds().size;
        let offset = place.offset();
        // The place of the text alone. The numbers beside it move up and down with
        // it, but stay where they are when it moves sideways.
        let editor = editor.upgrade();
        let numbers = editor.map_or(px(0.0), |editor| editor.read(cx).line_number_width());
        let lines = edge_fade(Axis::Vertical, surface, move |_| {
            (-offset.y, most.height + offset.y)
        });
        let lines = div().absolute().inset_0().left(-numbers).child(lines);
        let wraps = matches!(place.axis(), ScrollbarAxis::Vertical);
        let sides = (!wraps).then(|| {
            edge_fade(Axis::Horizontal, surface, move |_| {
                (-offset.x, most.width + offset.x)
            })
        });
        let bar = if wraps {
            Scrollbar::vertical(&place)
        } else {
            Scrollbar::new(&place)
        };
        let area = div().relative().size_full().child(lines);
        area.children(sides)
            .child(bar.placement(place.placement()))
            .into_any_element()
    })
}
