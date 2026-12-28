//! Finds out what is in sight, and puts it together.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::scroll::{ScrollableElement as _, ScrollbarAxis};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Axis, Context, Div, MouseButton, Pixels, Role, SharedString, Window, canvas, div,
    relative,
};
use onyx_git::{Columns, Looks, Way};
use onyx_ui::components::Loader;
use onyx_ui::tokens::space;
use onyx_ui::{ActiveSettings as _, ActiveStrata as _, ToHsla as _, edge_fade};

use super::file::Lay;
use super::heading::note;
use super::inks::Inks;
use super::metrics::{Heights, Widths};
use super::page::{Page, Sight};
use super::paint::Style;
use super::row::row;
use super::{DiffView, State};
use crate::actions::{
    ChooseDown, ChooseUp, CopyLines, DIFF, FoldFile, LineDown, LineUp, LookLeft, LookRight,
    NextChange, NextFile, OpenFile, PageDown, PageUp, PreviousChange, PreviousFile, StageLines,
    ToEnd, ToStart, Unchoose, UnstageLines,
};

impl Render for DiffView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let content = match &self.state {
            State::Failed(words) => Some(words.clone()),
            State::Ready(page) if page.files.is_empty() => Some("Nothing has changed.".into()),
            State::Loading | State::Ready(_) => None,
        };
        let view = div()
            .id("diff")
            .role(Role::Document)
            .aria_label("Changed files")
            .key_context(DIFF)
            .track_focus(&self.focus)
            .test_support()
            .relative()
            .size_full()
            .overflow_hidden()
            .text_color(palette.text.hsla());
        let view = with_commands(view, cx);
        match content {
            Some(words) => view.child(message(words).text_color(palette.muted.hsla())),
            // The keys belong here also while the loader is there.
            None if matches!(self.state, State::Loading) => {
                view.child(Loader::new("diff-loader").words("Reading the changes…"))
            }
            None => view.children(self.draw_page(window, cx)),
        }
    }
}

fn message(words: SharedString) -> Div {
    // Words of git can be longer than a line.
    let words = div()
        .min_w_0()
        .text_center()
        .id("message")
        .role(Role::Status)
        .aria_label(words.clone())
        .child(words);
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
        let height = self.bounds.map(|bounds| bounds.size.height);
        let height = height.unwrap_or(window.viewport_size().height);
        let all = page.height(&heights);
        let wrap = self.wrap_at(&widths, cx);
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
            wrap,
        });
        let files = sights.iter().filter_map(|sight| {
            self.draw_file(page, sight, sight.top - from, &heights, &style, cx)
        });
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
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|view, event, window, cx| {
                            window.focus(&view.focus, cx);
                            view.start_choosing(event, cx);
                        }),
                    )
                    .on_mouse_move(cx.listener(|view, event, _, cx| {
                        view.go_on_choosing(event, cx);
                    }))
                    .children(files)
                    .child(edge_fade(Axis::Vertical, palette.sheet.hsla(), fade)),
            )
            .child(self.measure(cx))
            .scrollbar(&self.scroll, ScrollbarAxis::Both);
        Some(page.into_any_element())
    }

    /// How wide the code may be, if long lines are broken. When that is another width than
    /// before, the lines are laid out anew after this frame.
    fn wrap_at(&self, widths: &Widths, cx: &mut Context<Self>) -> Option<Pixels> {
        let bounds = self.bounds.filter(|_| cx.settings::<Looks>().wraps)?;
        let (part, numbers) = match self.lay.columns {
            Columns::One => (1.0, 2.0),
            Columns::Two => (0.5, 1.0),
        };
        let room = bounds.size.width * part - widths.before_code(numbers) - space::SMALL;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "at least ten, and far fewer than any limit"
        )]
        let letters = (room / widths.letter).max(10.0) as usize;
        if self.lay.wrap != Some(letters) {
            let lay = Lay {
                wrap: Some(letters),
                ..self.lay
            };
            let view = cx.weak_entity();
            // Fails when the view is gone.
            cx.defer(move |cx| drop(view.update(cx, |view, cx| view.lay_out(lay, cx))));
        }
        self.lay.wrap.map(|letters| widths.letter * letters)
    }

    /// Something as large as everything, only to be scrolled.
    #[expect(clippy::cast_precision_loss, reason = "lines are cut long before")]
    fn room(&self, page: &Page, widths: &Widths, height: Pixels) -> Div {
        let code = match self.lay.wrap {
            Some(_) => Pixels::ZERO,
            None => widths.letter * page.longest as f32 + space::LARGE,
        };
        let room = div().h(height).min_w_full().flex().flex_none();
        match self.lay.columns {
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
        let (view, known) = (cx.weak_entity(), self.bounds);
        let measure = move |bounds: gpui_kit::Bounds<Pixels>, _: &mut Window, cx: &mut _| {
            if known != Some(bounds) {
                // Fails when the view is gone.
                let _ = view.update(cx, |view: &mut Self, cx| {
                    view.bounds = Some(bounds);
                    cx.notify();
                });
            }
        };
        canvas(measure, |_, (), _, _| {}).absolute().inset_0()
    }
}

impl DiffView {
    fn draw_file(
        &self,
        page: &Page,
        sight: &Sight,
        top: Pixels,
        heights: &Heights,
        style: &Rc<Style>,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let part = page.files.get(sight.file)?;
        let rows = part.lines().into_iter().flat_map(|lines| {
            sight.rows.clone().filter_map(|place| {
                let top = heights.heading + heights.row * place;
                let chosen = self.chosen.as_ref();
                let chosen = chosen.and_then(|chosen| {
                    let mut rows = lines.rows_of_line(place);
                    rows.find_map(|row| chosen.part_of(&part.file, row))
                });
                row(lines, place, top, heights.row, chosen, style)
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
            .child(self.heading(sight.file, part, cx));
        let file = div()
            .id(("file", sight.file))
            .absolute()
            .top(top)
            .left_0()
            .w_full()
            .h(sight.height)
            .children(rows)
            .children(self.staging(part, sight, heights, cx))
            .children(note)
            .child(heading);
        Some(file.into_any_element())
    }
}

/// Connects the keys.
fn with_commands<E: InteractiveElement>(view: E, cx: &Context<DiffView>) -> E {
    view.on_action(cx.listener(|view, _: &LineUp, _, cx| view.scroll_lines(false, cx)))
        .on_action(cx.listener(|view, _: &LineDown, _, cx| view.scroll_lines(true, cx)))
        .on_action(cx.listener(|view, _: &PageUp, _, cx| view.scroll_page(false, cx)))
        .on_action(cx.listener(|view, _: &PageDown, _, cx| view.scroll_page(true, cx)))
        .on_action(cx.listener(|view, _: &ToStart, _, cx| view.scroll_to_end(false, cx)))
        .on_action(cx.listener(|view, _: &ToEnd, _, cx| view.scroll_to_end(true, cx)))
        .on_action(cx.listener(|view, _: &LookLeft, _, cx| view.scroll_across(false, cx)))
        .on_action(cx.listener(|view, _: &LookRight, _, cx| view.scroll_across(true, cx)))
        .on_action(cx.listener(|view, _: &PreviousFile, _, cx| view.step_file(false, cx)))
        .on_action(cx.listener(|view, _: &NextFile, _, cx| view.step_file(true, cx)))
        .on_action(cx.listener(|view, _: &PreviousChange, _, cx| view.step_change(false, cx)))
        .on_action(cx.listener(|view, _: &NextChange, _, cx| view.step_change(true, cx)))
        .on_action(cx.listener(|view, _: &FoldFile, _, cx| view.toggle_file(cx)))
        .on_action(cx.listener(|view, _: &OpenFile, _, cx| view.open_file(None, cx)))
        .on_action(cx.listener(|view, _: &CopyLines, _, cx| view.copy(cx)))
        .on_action(cx.listener(|view, _: &ChooseUp, _, cx| view.choose_next(false, cx)))
        .on_action(cx.listener(|view, _: &ChooseDown, _, cx| view.choose_next(true, cx)))
        .on_action(cx.listener(|view, _: &StageLines, _, cx| view.stage(Way::Stage, cx)))
        .on_action(cx.listener(|view, _: &UnstageLines, _, cx| view.stage(Way::Unstage, cx)))
        .on_action(cx.listener(|view, _: &Unchoose, _, cx| view.choose_nothing(cx)))
}
