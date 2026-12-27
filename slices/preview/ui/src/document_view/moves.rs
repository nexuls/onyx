//! Goes through the pages, and shows them larger or smaller.

use std::ops::Range;

use gpui_kit::{Bounds, Context, Pixels, Point, ScrollDelta, ScrollEvent, Size, Window, point, px};
use onyx_preview::{Area, Layout, Nearer, Place, Shelf, Zoom};

use super::DocumentView;

/// One line of a wheel, with Control held. A notch has three.
const LINE: f32 = 0.07;
/// The same for each pixel of a touchpad.
const PIXEL: f32 = 0.005;
/// What an arrow key moves.
const STEP: f32 = 60.0;
/// What stays in sight when a whole screen goes by, to find the line again.
const OVERLAP: f32 = 40.0;

impl DocumentView {
    /// What is in the upper left corner, counted from that of the first page.
    pub(super) fn offset(&self) -> (f32, f32) {
        let offset = self.scroll.offset();
        (-f32::from(offset.x), -f32::from(offset.y))
    }

    fn set_offset(&self, (across, down): (f32, f32)) {
        let (width, height) = self.shelf.size();
        let most = |content: f32, room: Pixels| (content - f32::from(room)).max(0.0);
        let across = across.clamp(0.0, most(width, self.room.width));
        let down = down.clamp(0.0, most(height, self.room.height));
        self.scroll.set_offset(point(px(-across), px(-down)));
    }

    /// The pages in sight.
    pub(super) fn visible(&self) -> Range<usize> {
        let (_, top) = self.offset();
        self.shelf.visible(top, top + f32::from(self.room.height))
    }

    /// The page that the user looks at.
    pub(super) fn current(&self) -> usize {
        let (_, top) = self.offset();
        self.shelf.most_seen(top, top + f32::from(self.room.height))
    }

    /// The same with the one beside it, if there are two.
    pub(super) fn current_pages(&self) -> Range<usize> {
        match self.layout {
            Layout::All => self.current()..self.current() + 1,
            Layout::One | Layout::Two => self.shelf.shown(),
        }
    }

    /// The part of a page that is in sight, in points.
    pub(super) fn seen(&self, page: usize) -> Option<Area> {
        let (left, top) = self.offset();
        let area = self.shelf.page(page);
        let (width, height) = (f32::from(self.room.width), f32::from(self.room.height));
        let scale = self.shelf.scale();
        let seen = Area {
            left: (left.max(area.left) - area.left) / scale,
            top: (top.max(area.top) - area.top) / scale,
            right: ((left + width).min(area.right) - area.left) / scale,
            bottom: ((top + height).min(area.bottom) - area.top) / scale,
        };
        (seen.left < seen.right && seen.top < seen.bottom).then_some(seen)
    }

    /// The view has got another size.
    pub(super) fn fit(&mut self, room: Size<Pixels>, cx: &mut Context<Self>) {
        if self.room != room {
            self.room = room;
            self.arrange(self.zoom, (0.0, 0.0), cx);
        }
    }

    /// The pages in another size, with one of them that has to be there.
    pub(super) fn lay(&self, page: usize, zoom: Zoom) -> Shelf {
        let room = (f32::from(self.room.width), f32::from(self.room.height));
        Shelf::new(&self.contents().pages, (self.layout, page), zoom, room)
    }

    /// Puts the pages down in another size, so that what is at `fixed` in the view stays there.
    fn arrange(&mut self, zoom: Zoom, fixed: (f32, f32), cx: &mut Context<Self>) {
        let next = self.lay(self.current(), zoom);
        let (left, top) = self.offset();
        let there = self.shelf.follow((left + fixed.0, top + fixed.1), &next);
        (self.zoom, self.shelf) = (zoom, next);
        self.set_offset((there.0 - fixed.0, there.1 - fixed.1));
        cx.notify();
    }

    /// Where a place of the window is, seen from the corner of the pages.
    fn within(&self, position: Point<Pixels>) -> (f32, f32) {
        let within = position - self.scroll.bounds().origin;
        (f32::from(within.x), f32::from(within.y))
    }

    /// A place of the window among all pages.
    pub(super) fn among_pages(&self, position: Point<Pixels>) -> (f32, f32) {
        let ((left, top), (across, down)) = (self.offset(), self.within(position));
        (left + across, top + down)
    }

    /// How far a place is above the pages (below 0) or below them.
    pub(super) fn beyond(&self, position: Point<Pixels>) -> f32 {
        let (_, down) = self.within(position);
        down.min(0.0) + (down - f32::from(self.room.height)).max(0.0)
    }

    pub(super) fn scroll_by(&self, way: (f32, f32), cx: &mut Context<Self>) {
        let (left, top) = self.offset();
        self.set_offset((left + way.0, top + way.1));
        cx.notify();
    }

    /// Makes sure that a page is among those that are laid out.
    fn turn_to(&mut self, page: usize) {
        if !self.shelf.shown().contains(&page) {
            self.shelf = self.lay(page, self.zoom);
        }
    }

    pub(super) fn go_to(&mut self, place: Place, cx: &mut Context<Self>) {
        self.turn_to(place.page);
        let (left, _) = self.offset();
        self.set_offset((left, self.shelf.height_of(place)));
        cx.notify();
    }

    pub(super) fn go_to_page(&mut self, page: usize, cx: &mut Context<Self>) {
        let page = page.min(self.count().saturating_sub(1));
        self.go_to(Place { page, top: 0.0 }, cx);
    }

    /// Scrolls only if an area of a page is not in sight already.
    pub(super) fn reveal(&mut self, page: usize, area: Area) {
        self.turn_to(page);
        let (left, top) = self.offset();
        let start = self.shelf.place(page, (area.left, area.top));
        let end = self.shelf.place(page, (area.right, area.bottom));
        let near = |from: f32, start: f32, end: f32, room: Pixels| {
            let room = f32::from(room);
            let is_seen = start >= from && end <= from + room;
            if is_seen { from } else { start - room / 3.0 }
        };
        self.set_offset((
            near(left, start.0, end.0, self.room.width),
            near(top, start.1, end.1, self.room.height),
        ));
    }

    fn middle(&self) -> (f32, f32) {
        let middle = Bounds::new(Point::default(), self.room).center();
        (f32::from(middle.x), f32::from(middle.y))
    }

    pub(crate) fn zoom_in(&mut self, cx: &mut Context<Self>) {
        self.arrange(self.shelf.step(Nearer::Yes), self.middle(), cx);
    }

    pub(crate) fn zoom_out(&mut self, cx: &mut Context<Self>) {
        self.arrange(self.shelf.step(Nearer::No), self.middle(), cx);
    }

    pub(crate) fn show_real_size(&mut self, cx: &mut Context<Self>) {
        self.arrange(Zoom::REAL, self.middle(), cx);
    }

    /// Fills the width, then shows a whole page, then goes back to the usual size.
    pub(crate) fn change_fit(&mut self, cx: &mut Context<Self>) {
        let page = self.current();
        let next = self.next_fit();
        self.arrange(next, (0.0, 0.0), cx);
        if next == Zoom::Page {
            self.go_to_page(page, cx);
        }
    }

    pub(super) const fn next_fit(&self) -> Zoom {
        match self.zoom {
            Zoom::Usual | Zoom::Scale(_) => Zoom::Width,
            Zoom::Width => Zoom::Page,
            Zoom::Page => Zoom::Usual,
        }
    }

    pub(super) fn pinch(&mut self, factor: f32, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.arrange(self.shelf.by(factor), self.within(at), cx);
    }

    /// With Control, the wheel zooms. Without it the pages scroll by themselves.
    pub(super) fn wheel(
        &mut self,
        event: &ScrollEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !(event.modifiers.control || event.modifiers.platform) {
            return self.wheel_beyond(event, window, cx);
        }
        let by = match event.delta {
            ScrollDelta::Lines(lines) => lines.y * LINE,
            ScrollDelta::Pixels(way) => f32::from(way.y) * PIXEL,
        };
        self.pinch(by.exp(), event.position, cx);
        cx.stop_propagation();
    }

    pub(super) fn step_down(&mut self, cx: &mut Context<Self>) {
        self.go_by(STEP, cx);
    }

    pub(super) fn step_up(&mut self, cx: &mut Context<Self>) {
        self.go_by(-STEP, cx);
    }

    pub(super) fn screen_down(&mut self, cx: &mut Context<Self>) {
        self.go_by(f32::from(self.room.height) - OVERLAP, cx);
    }

    pub(super) fn screen_up(&mut self, cx: &mut Context<Self>) {
        self.go_by(OVERLAP - f32::from(self.room.height), cx);
    }

    pub(super) fn first_page(&mut self, cx: &mut Context<Self>) {
        self.go_to_page(0, cx);
    }

    pub(super) fn last_page(&mut self, cx: &mut Context<Self>) {
        self.go_to_page(usize::MAX, cx);
    }

    /// Goes sideways first where a page is wider than the view.
    pub(super) fn right(&mut self, cx: &mut Context<Self>) {
        if self.is_wider() {
            self.scroll_by((STEP, 0.0), cx);
        } else {
            self.next_page(cx);
        }
    }

    pub(super) fn left(&mut self, cx: &mut Context<Self>) {
        if self.is_wider() {
            self.scroll_by((-STEP, 0.0), cx);
        } else {
            self.previous_page(cx);
        }
    }

    fn is_wider(&self) -> bool {
        self.shelf.size().0 > f32::from(self.room.width) + 1.0
    }
}
