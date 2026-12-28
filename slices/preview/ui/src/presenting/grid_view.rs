//! [`GridView`]: all slides beside each other, to choose one.

use std::ops::Range;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::{Scrollbar, TestSupportExt as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, Pixels, Role, ScrollStrategy, SharedString, Size,
    Subscription, UniformListScrollHandle, Window, canvas, div, px, uniform_list,
};
use onyx_preview::{Document, Scene, TalkCommand};
use onyx_ui::components::{Room, icon_button};
use onyx_ui::tokens::{bar, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::Presentation;
use super::commands::{LeaveTalk, TALK};
use super::drawing::Painted;
use super::thumb::{FRAME, Mood, Shelf, framed, number, paper, ratio, scale};
use crate::sheets::{Sheets, Wish};

/// So many slides are beside each other in a usual window. Large screens have larger ones,
/// since they are looked at from further away.
const USUAL: f32 = 5.0;
const NARROWEST: f32 = 200.0;
const WIDEST: f32 = 400.0;
/// Between two slides.
const GAP: f32 = 22.0;
/// Below a slide, for its number.
const NUMBER: f32 = 24.0;
/// Lines that are kept above and below those in sight.
const NEAR: usize = 2;

pub(super) struct GridView {
    talk: Entity<Presentation>,
    document: Rc<Document>,
    sheets: Sheets,
    painted: Painted,
    ratio: f32,
    scroll: UniformListScrollHandle,
    room: Size<Pixels>,
    density: f32,
    /// What it has scrolled to.
    seen: Option<(usize, usize)>,
    _changed: Subscription,
    _release: Subscription,
}

impl GridView {
    pub(super) fn new(talk: Entity<Presentation>, cx: &mut Context<Self>) -> Self {
        let document = Rc::clone(&talk.read(cx).document);
        Self {
            ratio: ratio(&document),
            document,
            sheets: Sheets::default(),
            painted: Painted::default(),
            scroll: UniformListScrollHandle::new(),
            room: Size::default(),
            density: 1.0,
            seen: None,
            _changed: cx.observe(&talk, |_, _, cx| cx.notify()),
            _release: cx.on_release(|view: &mut Self, cx| view.sheets.clear(cx)),
            talk,
        }
    }

    /// Whether the slides in sight are drawn.
    pub(super) fn is_settled(&self, cx: &App) -> bool {
        let chosen = self.chosen(cx);
        chosen.is_none_or(|it| self.sheets.is_settled(it)) && self.sheets.is_quiet()
    }

    fn columns(&self) -> usize {
        let room = f32::from(self.room.width);
        let width = (room / USUAL).clamp(NARROWEST, WIDEST);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a small number that is not negative"
        )]
        let columns = (room / width).round() as usize;
        columns.max(2)
    }

    /// Width and height of the room for a slide itself.
    fn cell(&self) -> (f32, f32) {
        #[expect(clippy::cast_precision_loss, reason = "a small number")]
        let columns = self.columns() as f32;
        let width = (f32::from(self.room.width) / columns - FRAME - GAP).max(1.0);
        (width, width * self.ratio)
    }

    fn line(&mut self, line: usize, cx: &mut Context<Self>) -> AnyElement {
        let columns = self.columns();
        let count = self.document.contents().pages.len();
        let slides = line * columns..((line + 1) * columns).min(count);
        let slides: Vec<_> = slides.map(|slide| self.slide(slide, cx)).collect();
        div().flex().children(slides).into_any_element()
    }

    fn slide(&mut self, slide: usize, cx: &Context<Self>) -> AnyElement {
        let (width, height) = self.cell();
        let Some(&size) = self.document.contents().pages.get(slide) else {
            return div().into_any_element();
        };
        let scale = scale(size, width, height);
        let wish = Wish {
            page: slide,
            scale: scale * self.density,
            seen: None,
        };
        self.sheets
            .draw(&self.document, wish, |view: &mut Self| &mut view.sheets, cx);
        let mood = if self.chosen(cx) == Some(slide) {
            Mood::Chosen
        } else {
            Mood::Usual
        };
        let talk = self.talk.read(cx);
        let palette = cx.strata().palette();
        let from = Shelf {
            sheets: &self.sheets,
            painted: &self.painted,
            density: self.density,
        };
        let paper = paper(&from, &talk.ink.on(slide), slide, size, scale);
        let framed = framed("grid-slide", slide, paper, mood, &palette).on_click(cx.listener(
            move |view, _, _, cx| {
                view.talk.update(cx, |talk, cx| talk.go_to(slide, cx));
            },
        ));
        div()
            .w(px(width + FRAME + GAP))
            .h(px(height + FRAME + NUMBER + GAP))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.0))
            .child(
                // One in another format stands in the middle of its place.
                div()
                    .h(px(height + FRAME))
                    .flex()
                    .items_center()
                    .child(framed),
            )
            .child(number(slide, talk.slide() == slide, &palette))
            .into_any_element()
    }

    /// What this is, and how to leave it.
    fn header(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let show = &self.talk.read(cx).show;
        let words = match show.typed() {
            Some(typed) => format!("Go to {typed}, with Enter"),
            None => format!("{} slides", show.count()),
        };
        div()
            .flex_none()
            .h(bar::HEADER)
            .px(px(GAP))
            .mt(space::SMALL)
            .flex()
            .items_center()
            .gap(space::SMALL)
            .child(div().text_size(px(18.0)).child("All slides"))
            .child(
                div()
                    .flex_1()
                    .text_size(text::SMALL)
                    .text_color(palette.muted.hsla())
                    .child(SharedString::from(words)),
            )
            .child(
                icon_button("close-grid", IconName::Close, Room::Bar)
                    .accessibility_label("Back to the slide")
                    .tooltip_with_action("Back to the slide", &LeaveTalk, Some(TALK))
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.talk
                            .update(cx, |talk, cx| talk.obey(TalkCommand::ToggleGrid, cx));
                    })),
            )
    }

    fn chosen(&self, cx: &App) -> Option<usize> {
        match self.talk.read(cx).show.scene() {
            Scene::Grid { chosen } => Some(chosen),
            Scene::Slide | Scene::Empty(_) => None,
        }
    }

    fn lines(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        // The list measures its first line alone, which says nothing about what is in sight.
        if range.len() > 1 {
            let columns = self.columns();
            let first = range.start.saturating_sub(NEAR) * columns;
            self.sheets
                .keep(&(first..=(range.end + NEAR) * columns), cx);
        }
        range.map(|line| self.line(line, cx)).collect()
    }
}

impl Render for GridView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.density = window.scale_factor();
        let document = Rc::clone(&self.talk.read(cx).document);
        if !Rc::ptr_eq(&document, &self.document) {
            self.ratio = ratio(&document);
            self.document = document;
            self.sheets.grow_old();
        }
        let columns = self.columns();
        let chosen = self.chosen(cx);
        if let Some(chosen) = chosen.filter(|it| self.seen != Some((*it, columns))) {
            // The first time it is in the middle, and then only moves as far as needed.
            let way = if self.seen.is_some() {
                ScrollStrategy::Nearest
            } else {
                ScrollStrategy::Center
            };
            self.scroll.scroll_to_item(chosen / columns, way);
            self.seen = (self.room.width > px(0.0)).then_some((chosen, columns));
        }
        let count = self.document.contents().pages.len().div_ceil(columns);
        let this = cx.entity();
        let measure = canvas(
            move |bounds, window, cx| {
                this.update(cx, |view, cx| {
                    if view.room != bounds.size {
                        view.room = bounds.size;
                        let columns = view.columns();
                        view.talk.update(cx, |talk, _| talk.columns = columns);
                        cx.on_next_frame(window, |_, _, cx| cx.notify());
                    }
                });
            },
            |_, (), _, _| {},
        );
        let list = uniform_list(
            "all-slides",
            count,
            cx.processor(|view: &mut Self, range, _, cx| view.lines(range, cx)),
        );
        let palette = cx.strata().palette();
        div()
            .id("grid")
            .role(Role::Group)
            .aria_label("All slides")
            .test_support()
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.base.hsla())
            .text_color(palette.text.hsla())
            .child(self.header(cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .mx(px(GAP / 2.0))
                    .child(measure.absolute().size_full())
                    .when(self.room.width > px(0.0), |grid| {
                        grid.child(list.track_scroll(&self.scroll).pt(space::SMALL).size_full())
                    })
                    .child(Scrollbar::vertical(&self.scroll)),
            )
    }
}
