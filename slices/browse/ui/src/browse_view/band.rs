//! The rubber band: a box drawn with the mouse that selects what it touches
//! (BRW-06).
//!
//! It may start on an entry as well, because rows leave hardly any empty space.
//! Only on a chosen one it may not: dragging those carries the files, which
//! `dropping` does.
//!
//! It is kept in places on the page, not on the screen, so it stays on its
//! entries while the page scrolls below the pointer.

use gpui_kit::prelude::*;
use gpui_kit::{
    App, BorderStyle, Bounds, Context, DragMoveEvent, Modifiers, MouseButton, MouseDownEvent,
    Pixels, Point, Window, canvas, div, point, px, quad,
};
use onyx_browse::{Click, PagePoint, Rows, Selection};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::BrowseView;
use crate::Means;

/// A hand is never quite still while it clicks. Below this it is no band.
pub(super) const LEAST: Pixels = px(6.0);

/// The band being drawn.
pub(super) struct Band {
    /// Where it began, on the page.
    start: PagePoint,
    /// Where the pointer is, in the window.
    pointer: Point<Pixels>,
    /// What was selected before.
    before: Selection,
    click: Click,
    /// What it touched last. `None` until it is large enough to count.
    touched: Option<Vec<usize>>,
}

impl Band {
    /// The entries moved or changed, so what it touches has to be asked again.
    pub(super) fn follow(&mut self, rows: &Rows) {
        self.before.follow(rows);
        if let Some(touched) = &mut self.touched {
            touched.clear();
        }
    }
}

/// What the mouse carries. The view draws the band itself.
struct DraggedBand;

impl Render for DraggedBand {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

impl BrowseView {
    /// Lets a band start anywhere on an element and follow the mouse from there.
    pub(super) fn with_band<E: StatefulInteractiveElement>(
        element: E,
        cx: &mut Context<Self>,
    ) -> E {
        let view = cx.entity();
        element
            .on_drag(DraggedBand, move |_, _, _, cx| {
                view.update(cx, Self::begin_band);
                cx.new(|_| DraggedBand)
            })
            .on_drag_move(
                // Every folder on screen hears this, and only one has a band.
                cx.listener(|view, event: &DragMoveEvent<DraggedBand>, window, cx| {
                    if let Some(band) = &mut view.band {
                        band.pointer = event.event.position;
                        view.stretch_band(cx);
                        view.scroll_at_edge(window, cx);
                    }
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|view, _, _, cx| view.end_band(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|view, _, _, cx| view.end_band(cx)),
            )
    }

    /// A press on the empty space selects nothing, unless it may add to what is
    /// selected.
    pub(crate) fn press(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        self.pressed = event.clone();
        self.strayed = false;
        if self.finish_clicks(event, cx) {
            return;
        }
        let on_entry = self.lattice(cx).at(self.on_page(event.position)).is_some();
        if !on_entry && how(event.modifiers, cx) == Click::Only {
            self.clear_selection(Means::Mouse, cx);
        }
    }

    fn begin_band(&mut self, cx: &mut Context<Self>) {
        self.band = Some(Band {
            // The mouse has moved a little since.
            start: self.on_page(self.pressed.position),
            pointer: self.pressed.position,
            before: self.selection.clone(),
            click: how(self.pressed.modifiers, cx),
            touched: None,
        });
    }

    fn end_band(&mut self, cx: &mut Context<Self>) {
        let Some(band) = self.band.take() else {
            return;
        };
        cx.notify();
        // GPUI sends no click after a drag, however short that was.
        if band.touched.is_none() {
            self.click_where_pressed(cx);
        }
    }

    /// Makes up for a click that GPUI swallowed.
    pub(super) fn click_where_pressed(&mut self, cx: &mut Context<Self>) {
        let place = self.on_page(self.pressed.position);
        if let Some(position) = self.lattice(cx).at(place) {
            let (held, count) = (self.pressed.modifiers, self.pressed.click_count);
            self.click_row(position, held, count, cx);
        }
    }

    /// Selects what the band touches now.
    pub(super) fn stretch_band(&mut self, cx: &mut Context<Self>) {
        if self.picks_one() {
            return;
        }
        let Some(mut band) = self.band.take() else {
            return;
        };
        let end = self.on_page(band.pointer);
        let far = (end.0 - band.start.0).hypot(end.1 - band.start.1);
        if band.touched.is_some() || px(far) >= LEAST {
            let touched = self.lattice(cx).touched(band.start, end);
            // Most movements stay on the same entries.
            if band.touched.as_ref() != Some(&touched) {
                self.with_rows(Means::Mouse, cx, |view, rows| {
                    view.selection
                        .enclose(rows, &band.before, &touched, band.click);
                });
            }
            band.touched = Some(touched);
            cx.notify();
        }
        self.band = Some(band);
    }

    /// Where the band is held, once it is one.
    pub(super) fn band_end(&self) -> Option<Point<Pixels>> {
        let band = self.band.as_ref()?;
        band.touched.as_ref().map(|_| band.pointer)
    }

    /// The box, to lay over the entries.
    pub(crate) fn band(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let band = self.band.as_ref()?;
        band.touched.as_ref()?;
        let origin = self.list_area().origin + self.scroll.0.borrow().base_handle.offset();
        let start = origin + point(px(band.start.0), px(band.start.1));
        let drawn = Bounds::from_corners(start.min(&band.pointer), start.max(&band.pointer));
        let accent = cx.strata().palette().accent.hsla();
        let paint = canvas(
            |_, _, _| {},
            move |area, (), window, _| {
                // It ends where the entries do, however far the pointer is.
                window.paint_quad(quad(
                    drawn.intersect(&area),
                    px(3.0),
                    accent.opacity(0.12),
                    px(1.0),
                    accent,
                    BorderStyle::Solid,
                ));
            },
        );
        Some(paint.absolute().inset_0())
    }
}

/// What a press does with the selection, by the keys held.
pub(super) fn how(held: Modifiers, cx: &App) -> Click {
    if held.shift {
        Click::Range
    } else if held.secondary(cx) {
        Click::Toggle
    } else {
        Click::Only
    }
}
