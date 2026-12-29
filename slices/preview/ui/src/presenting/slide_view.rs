//! [`SlideView`]: one slide, as large as there is room, and the next one ready behind it.

use std::rc::Rc;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Bounds, Context, CursorStyle, Entity, FocusHandle, Pixels, Role, SharedString,
    Subscription, Task, Window, canvas, div, point, px, size, white,
};
use onyx_preview::{Area, Deck, PageSize, Tool, Words};

use super::Presentation;
use super::drawing::{Painted, draft, drawing};
use super::laser::{dot, tail};
use super::writing::Writing;
use crate::sheets::{Sheets, Wish, picture};
use crate::turning::Turning;

/// Which slide of the talk this is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Which {
    /// The one that is on. It is clicked, pointed at and drawn on.
    Current,
    Next,
}

pub(super) struct SlideView {
    pub(super) talk: Entity<Presentation>,
    pub(super) which: Which,
    pub(super) deck: Deck,
    sheets: Sheets,
    painted: Painted,
    /// The slide on screen. It stays until the next one is drawn, so that nothing flashes.
    pub(super) shown: usize,
    place: Bounds<Pixels>,
    pub(super) words: Option<(usize, Rc<Words>)>,
    pub(super) reading: Option<(usize, Task<()>)>,
    pub(super) turning: Turning,
    pub(super) writing: Option<Writing>,
    /// The window's own, which has the keys when nobody writes.
    pub(super) focus: FocusHandle,
    _changed: Subscription,
    _release: Subscription,
}

impl SlideView {
    pub(super) fn new(
        talk: Entity<Presentation>,
        which: Which,
        focus: FocusHandle,
        cx: &mut Context<Self>,
    ) -> Self {
        let model = talk.read(cx);
        Self {
            deck: model.deck.clone(),
            shown: model.slide(),
            which,
            sheets: Sheets::default(),
            painted: Painted::default(),
            place: Bounds::default(),
            words: None,
            reading: None,
            turning: Turning::default(),
            writing: None,
            focus,
            _changed: cx.observe(&talk, |_, _, cx| cx.notify()),
            _release: cx.on_release(|view: &mut Self, cx| view.sheets.clear(cx)),
            talk,
        }
    }

    /// The slide that belongs here. There may be none after the last one.
    fn wanted(&self, cx: &App) -> Option<usize> {
        let show = &self.talk.read(cx).show;
        match self.which {
            Which::Current => Some(show.slide()),
            Which::Next => show.next(),
        }
    }

    /// Whether the slide that belongs here is drawn, or cannot be.
    pub(super) fn is_settled(&self, cx: &App) -> bool {
        self.wanted(cx).is_none_or(|it| self.sheets.is_settled(it))
    }

    /// What came of the slide that belongs here: `None` while it is not on screen, and then
    /// whether it could be drawn.
    pub(super) fn result(&self, cx: &App) -> Option<bool> {
        let wanted = self.wanted(cx)?;
        let deck = &self.talk.read(cx).deck;
        let is_there = deck.is_same(&self.deck) && self.sheets.is_settled(wanted);
        is_there.then(|| !self.sheets.has_failed(wanted))
    }

    pub(super) fn size(&self, slide: usize) -> Option<PageSize> {
        self.deck.pages().get(slide).copied()
    }

    /// Our pixels for each point, so that all of a slide can be seen.
    fn scale(&self, size: PageSize) -> f32 {
        let room = self.place.size;
        (f32::from(room.width) / size.width).min(f32::from(room.height) / size.height)
    }

    /// Where the slide on screen is in the window, and its scale.
    pub(super) fn sheet(&self) -> Option<(Bounds<Pixels>, f32)> {
        let page = self.size(self.shown)?;
        let scale = self.scale(page);
        let sheet = size(px(page.width * scale), px(page.height * scale));
        let room = self.place.size;
        let corner = point(
            (room.width - sheet.width) / 2.0,
            (room.height - sheet.height) / 2.0,
        );
        Some((Bounds::new(self.place.origin + corner, sheet), scale))
    }

    fn prepare(&mut self, wanted: usize, density: f32, cx: &Context<Self>) {
        let ahead = [Some(wanted), Some(wanted + 1), wanted.checked_sub(1)];
        for page in ahead.into_iter().flatten() {
            let Some(size) = self.size(page) else {
                continue;
            };
            let wish = Wish {
                page,
                scale: self.scale(size) * density,
                seen: Some(Area {
                    left: 0.0,
                    top: 0.0,
                    right: size.width,
                    bottom: size.height,
                }),
            };
            self.sheets
                .draw(&self.deck, wish, |view: &mut Self| &mut view.sheets, cx);
        }
    }

    /// The slide with everything that lies on it.
    fn slide(&self, window: &Window, cx: &Context<Self>) -> Option<AnyElement> {
        let (sheet, scale) = self.sheet()?;
        let corner = sheet.origin - self.place.origin;
        let failed = self.sheets.has_failed(self.shown).then(|| {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(gpui_kit::black().opacity(0.6))
                .child("This slide cannot be shown.")
        });
        let drawn = self.sheets.drawn(self.shown);
        let slide = div()
            .id("slide")
            .role(Role::Image)
            .aria_label(SharedString::from(format!("Slide {}", self.shown + 1)))
            .test_support()
            .absolute()
            .left(corner.x)
            .top(corner.y)
            .w(sheet.size.width)
            .h(sheet.size.height)
            .overflow_hidden()
            .bg(white())
            // Sets it off from a light window.
            .shadow_sm()
            .child(picture(drawn, scale, window.scale_factor()))
            .children(failed)
            .child(drawing(&self.marks(cx), self.shown, &self.painted, scale));
        let slide = match self.which {
            Which::Next => slide,
            Which::Current => slide.children(self.above(sheet, scale, window, cx)),
        };
        Some(slide.into_any_element())
    }

    /// What the hand does, and where a click leads.
    fn above(
        &self,
        sheet: Bounds<Pixels>,
        scale: f32,
        window: &Window,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        let talk = self.talk.read(cx);
        let (hand, others) = (&talk.hand, &talk.others);
        let height = sheet.size.height;
        let mut above = Vec::new();
        let drafts = [hand, &others.guest].into_iter();
        let drafts = drafts.filter_map(|it| it.draft(self.shown));
        above.extend(drafts.map(|mark| draft(mark, scale)));
        above.extend(self.field(scale, window, cx));
        if !hand.tool.draws() {
            above.extend(self.links(self.shown, scale));
        }
        for (name, laser, at) in talk.lasers(self.shown) {
            let left = laser.trail.left(cx.background_executor().now());
            if !left.is_empty() {
                window.request_animation_frame();
                above.push(tail(left, scale, height).into_any_element());
            }
            above.push(dot(name, at, scale, height).into_any_element());
        }
        if let (Tool::Eraser, Some(at)) = (hand.tool, hand.at) {
            let reach = px(talk.reach(self.shown) * scale);
            let ring = div()
                .absolute()
                .left(px(at.x * scale) - reach)
                .top(px(at.y * scale) - reach)
                .size(reach * 2.0)
                .rounded_full()
                .border_2()
                .border_color(gpui_kit::black().opacity(0.7))
                .bg(white().opacity(0.6));
            above.push(ring.into_any_element());
        }
        above
    }

    /// Remembers how much room there is.
    fn measure(cx: &Context<Self>) -> impl IntoElement + use<> {
        let this = cx.entity();
        canvas(
            move |bounds, window, cx| {
                this.update(cx, |view, cx| {
                    if view.place != bounds {
                        view.place = bounds;
                        cx.on_next_frame(window, |_, _, cx| cx.notify());
                    }
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full()
    }
}

impl Render for SlideView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let deck = self.talk.read(cx).deck.clone();
        if !deck.is_same(&self.deck) {
            self.deck = deck;
            self.sheets.grow_old();
            (self.words, self.reading) = (None, None);
        }
        let cursor = match self.talk.read(cx).hand.tool {
            Tool::Pointer | Tool::Laser | Tool::Eraser => CursorStyle::Arrow,
            Tool::Pen | Tool::Shape => CursorStyle::Crosshair,
            Tool::Text => CursorStyle::IBeam,
        };
        let view = div()
            .id("slide-room")
            .relative()
            .size_full()
            .overflow_hidden()
            .child(Self::measure(cx));
        let room = self.place.size;
        let Some(wanted) = self
            .wanted(cx)
            .filter(|_| room.width > px(0.0) && room.height > px(0.0))
        else {
            return view;
        };
        self.prepare(wanted, window.scale_factor(), cx);
        if self.sheets.is_settled(wanted) || self.sheets.drawn(self.shown).is_empty() {
            self.shown = wanted;
            self.sheets
                .keep(&(wanted.saturating_sub(1)..=wanted + 1), cx);
            self.read_words(wanted, cx);
        }
        let view = view.children(self.slide(window, cx));
        match self.which {
            Which::Current => Self::hear(view.cursor(cursor), cx),
            Which::Next => view,
        }
    }
}
