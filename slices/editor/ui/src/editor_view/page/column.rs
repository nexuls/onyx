//! Puts the text of a page into a column that is good to read. The whole area scrolls,
//! with the scrollbar at its side, away from the text.

use gpui_kit::base::{ScrollbarHandle as _, TextView};
use gpui_kit::component::text::TextViewState;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, AvailableSpace, Axis, Bounds, Context, Entity, Half as _, Hsla, Pixels,
    ScrollEvent, Window, canvas, div, px,
};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _, edge_fade};

use super::super::EditorView;
use super::Page;

/// Longer lines are hard to read.
const WIDEST: Pixels = px(860.0);

/// The view fills the area and keeps its text in the middle, since the Kit draws the
/// scrollbar at the side of the view. How wide the area is shows only while it is laid out.
pub(super) fn column(
    text: TextView,
    page: &Page,
    cx: &mut Context<EditorView>,
) -> impl IntoElement {
    let (view, marks, editor) = (page.view.clone(), page.marks.clone(), cx.weak_entity());
    let surface = cx.strata().palette().sheet.hsla();
    let (beside, beneath) = (view.clone(), view.clone());
    let area = canvas(
        move |bounds, window, cx| {
            // As much as below the last line of the editor.
            if marks.set_space(bounds.size.height.half()) {
                let list = view.read(cx).list_state().clone();
                let count = list.item_count();
                list.remeasure_items(count.saturating_sub(1)..count);
            }
            let mut area = laid_out(text, view, surface, bounds);
            let room = bounds.size.map(AvailableSpace::Definite);
            area.prepaint_as_root(bounds.origin, room, window, cx);
            // The Kit reads a text as late as here, and tells nobody while it draws.
            if marks.is_new() && !beneath.read(cx).is_parsing() {
                // Fails only when the text was closed.
                cx.defer(move |cx| drop(editor.update(cx, EditorView::note_marks)));
            }
            area
        },
        |_, mut area, window, cx| area.paint(window, cx),
    );
    div()
        .flex_1()
        .min_h_0()
        .on_scroll(move |event, window, cx| scroll_beside(&beside, event, window, cx))
        .child(area.size_full())
}

fn laid_out(
    text: TextView,
    view: Entity<TextViewState>,
    surface: Hsla,
    bounds: Bounds<Pixels>,
) -> AnyElement {
    let side = ((bounds.size.width - WIDEST) / 2.0).max(space::MEDIUM);
    let fade = edge_fade(Axis::Vertical, surface, move |cx| {
        let list = view.read(cx).list_state();
        // Counts down from 0 while the text moves.
        let offset = list.offset().y;
        let most = list.content_size().height - list.viewport_bounds().size.height;
        (-offset, most + offset)
    });
    div()
        .relative()
        .size_full()
        .child(text.px(side).pt(space::SMALL))
        .child(
            div()
                .absolute()
                .inset_0()
                .top(space::SMALL)
                .left(side)
                .right(side)
                .child(fade),
        )
        .into_any_element()
}

/// The list in the Kit hears the wheel only above itself. This is for the sides.
fn scroll_beside(
    view: &Entity<TextViewState>,
    event: &ScrollEvent,
    window: &mut Window,
    cx: &mut App,
) {
    let line = window.line_height();
    view.update(cx, |view, cx| {
        let list = view.list_state();
        if !list.viewport_bounds().contains(&event.position) {
            list.scroll_by(-event.delta.pixel_delta(line).y);
            cx.notify();
        }
    });
}
