//! Finds out what is in sight, and puts it together.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::scroll::{ScrollableElement as _, ScrollbarAxis};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Axis, Context, Div, Pixels, Role, SharedString, Window, canvas, div, relative,
};
use onyx_git::Columns;
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _, edge_fade};

use super::heading::{heading, note};
use super::inks::Inks;
use super::metrics::{Heights, Widths};
use super::page::{Page, Sight};
use super::paint::Style;
use super::row::row;
use super::{DiffView, Loading, State};

impl Render for DiffView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let content = match &self.state {
            State::Loading(Loading::Long) => Some("Reading the changes…".into()),
            State::Failed(words) => Some(words.clone()),
            State::Ready(page) if page.files.is_empty() => Some("Nothing has changed.".into()),
            State::Loading(Loading::Quietly) | State::Ready(_) => None,
        };
        let view = div()
            .id("diff")
            .role(Role::Document)
            .aria_label("Changed files")
            .track_focus(&self.focus)
            .test_support()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(palette.sheet.hsla())
            .text_color(palette.text.hsla());
        match content {
            Some(words) => view.child(message(words).text_color(palette.muted.hsla())),
            None => view.children(self.draw_page(window, cx)),
        }
    }
}

fn message(words: SharedString) -> Div {
    let words = div().id("message").role(Role::Status).child(words);
    let place = div().size_full().p(space::LARGE).flex().justify_center();
    place.text_sm().child(words.test_support())
}

impl DiffView {
    fn draw_page(&mut self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let palette = cx.strata().palette();
        let inks = self
            .inks
            .take()
            .filter(|inks| Arc::ptr_eq(&inks.palette, &palette));
        let inks = inks.unwrap_or_else(|| Inks::new(Arc::clone(&palette)));
        self.inks = Some(inks.clone());

        let State::Ready(page) = &self.state else {
            return None;
        };
        let heights = Heights::new(cx);
        let widths = Widths::new(page.digits, window, cx);
        // The first frame does not know its height. Too many rows are no harm.
        let height = self.height.unwrap_or(window.viewport_size().height);
        let all = page.height(&heights);
        // The offset is corrected only after this, for example when a file was folded.
        let most = (all - height).max(Pixels::ZERO);
        let from = (-self.scroll.offset().y).clamp(Pixels::ZERO, most);
        let most_across = self.scroll.max_offset().x.max(Pixels::ZERO);
        let across = (-self.scroll.offset().x).clamp(Pixels::ZERO, most_across);
        let sights = page.sights(from..from + height, &heights);
        let content = self.room(page, &widths, all);
        for sight in &sights {
            if !sight.rows.is_empty() {
                self.color(sight.file, cx);
            }
        }

        let State::Ready(page) = &self.state else {
            return None;
        };
        let style = Rc::new(Style {
            inks,
            widths,
            across,
        });
        let files = sights
            .iter()
            .filter_map(|sight| draw_file(page, sight, sight.top - from, &heights, &style, cx));
        let files: Vec<_> = files.collect();
        let below = most - from;
        let fade = move |_: &_| (Pixels::ZERO, below);
        let page = div()
            .relative()
            .size_full()
            .child(
                div()
                    .id("scroll")
                    .size_full()
                    .overflow_scroll()
                    .track_scroll(&self.scroll)
                    .child(content),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .overflow_hidden()
                    .children(files)
                    .child(edge_fade(Axis::Vertical, palette.sheet.hsla(), fade)),
            )
            .child(self.measure(cx))
            .scrollbar(&self.scroll, ScrollbarAxis::Both);
        Some(page.into_any_element())
    }

    /// Something as large as everything, only to be scrolled.
    #[expect(clippy::cast_precision_loss, reason = "lines are cut long before")]
    fn room(&self, page: &Page, widths: &Widths, height: Pixels) -> Div {
        let code = widths.letter * page.longest as f32 + space::LARGE;
        let room = div().h(height).min_w_full().flex().flex_none();
        match self.columns {
            Columns::One => room.w(widths.before_code(2.0) + code),
            // The right half begins in the middle, however wide the view is.
            Columns::Two => {
                let half = div().flex_none().w(relative(0.5));
                room.child(half)
                    .child(div().flex_none().w(widths.before_code(1.0) + code))
            }
        }
    }

    /// A view that has become higher shows more rows in the next frame.
    fn measure(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (view, known) = (cx.weak_entity(), self.height);
        let measure = move |bounds: gpui_kit::Bounds<Pixels>, _: &mut Window, cx: &mut _| {
            let height = bounds.size.height;
            if known != Some(height) {
                // Fails when the view is gone.
                let _ = view.update(cx, |view: &mut Self, cx| {
                    view.height = Some(height);
                    cx.notify();
                });
            }
        };
        canvas(measure, |_, (), _, _| {}).absolute().inset_0()
    }
}

fn draw_file(
    page: &Page,
    sight: &Sight,
    top: Pixels,
    heights: &Heights,
    style: &Rc<Style>,
    cx: &Context<DiffView>,
) -> Option<AnyElement> {
    let part = page.files.get(sight.file)?;
    let rows = part.lines().into_iter().flat_map(|lines| {
        sight.rows.clone().filter_map(|place| {
            let top = heights.heading + heights.row * place;
            row(lines, place, top, heights.row, style)
        })
    });
    let note = (!part.folded).then(|| note(sight.file, part, cx)).flatten();
    let note = note.map(|note| {
        let place = div().absolute().top(heights.heading).left_0().w_full();
        place.h(heights.note).child(note)
    });
    // Above the rows, since it stays in view while they move.
    let heading = div()
        .absolute()
        .top(sight.heading)
        .left_0()
        .w_full()
        .h(heights.heading)
        .child(heading(sight.file, part, cx));
    let file = div()
        .id(("file", sight.file))
        .absolute()
        .top(top)
        .left_0()
        .w_full()
        .h(sight.height)
        .children(rows)
        .children(note)
        .child(heading);
    Some(file.into_any_element())
}
