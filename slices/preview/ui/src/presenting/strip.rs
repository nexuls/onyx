//! [`StripView`]: small slides in a line, on the left of the slide or below it.

use std::ops::Range;
use std::rc::Rc;

use gpui_kit::base::{
    Scrollbar, TestSupportExt as _, VirtualListScrollHandle, h_virtual_list, v_virtual_list,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Entity, Role, ScrollStrategy, Size, Subscription, Window, div, px, size,
};
use onyx_preview::{Document, Strip};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::Presentation;
use super::drawing::Painted;
use super::thumb::{FRAME, Mood, Shelf, framed, number, paper, ratio, scale};
use super::windows::Part;
use crate::sheets::{Sheets, Wish};

/// The strip on the left.
const WIDTH: f32 = 208.0;
/// The one below.
const HEIGHT: f32 = 136.0;
/// Left of a slide, or below it, for its number.
const NUMBER: f32 = 32.0;
const NUMBER_BELOW: f32 = 22.0;
/// Between two slides.
const GAP: f32 = 6.0;
/// Slides that are kept beside those in sight.
const NEAR: usize = 4;

pub(super) struct StripView {
    talk: Entity<Presentation>,
    part: Part,
    document: Rc<Document>,
    sheets: Sheets,
    painted: Painted,
    scroll: VirtualListScrollHandle,
    ratio: f32,
    density: f32,
    /// What it has scrolled to, and where the strip was then.
    seen: Option<(usize, Strip)>,
    _changed: Subscription,
    _release: Subscription,
}

impl StripView {
    pub(super) fn new(talk: Entity<Presentation>, part: Part, cx: &mut Context<Self>) -> Self {
        let document = Rc::clone(&talk.read(cx).document);
        Self {
            ratio: ratio(&document),
            part,
            document,
            sheets: Sheets::default(),
            painted: Painted::default(),
            scroll: VirtualListScrollHandle::new(),
            density: 1.0,
            seen: None,
            _changed: cx.observe(&talk, |_, _, cx| cx.notify()),
            _release: cx.on_release(|view: &mut Self, cx| view.sheets.clear(cx)),
            talk,
        }
    }

    /// The room for a slide itself.
    fn cell(&self, strip: Strip) -> (f32, f32) {
        match strip {
            Strip::Left | Strip::Hidden => {
                let width = WIDTH - NUMBER - FRAME - 14.0;
                (width, width * self.ratio)
            }
            Strip::Bottom => {
                let height = HEIGHT - NUMBER_BELOW - FRAME - 18.0;
                (height / self.ratio, height)
            }
        }
    }

    fn slides(
        &mut self,
        range: Range<usize>,
        strip: Strip,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        // The list measures its first one alone, which says nothing about what is in sight.
        if range.len() > 1 {
            let near = range.start.saturating_sub(NEAR)..=range.end + NEAR;
            self.sheets.keep(&near, cx);
        }
        range.map(|slide| self.slide(slide, strip, cx)).collect()
    }

    fn slide(&mut self, slide: usize, strip: Strip, cx: &Context<Self>) -> AnyElement {
        let Some(&page) = self.document.contents().pages.get(slide) else {
            return div().into_any_element();
        };
        let (width, height) = self.cell(strip);
        let scale = scale(page, width, height);
        let wish = Wish {
            page: slide,
            scale: scale * self.density,
            seen: None,
        };
        self.sheets
            .draw(&self.document, wish, |view: &mut Self| &mut view.sheets, cx);
        let talk = self.talk.read(cx);
        let is_current = talk.slide() == slide;
        let palette = cx.strata().palette();
        let from = Shelf {
            sheets: &self.sheets,
            painted: &self.painted,
            density: self.density,
        };
        let paper = paper(&from, &talk.ink.on(slide), slide, page, scale);
        let mood = if is_current {
            Mood::Chosen
        } else {
            Mood::Usual
        };
        let framed = framed("strip-slide", slide, paper, mood, &palette).on_click(cx.listener(
            move |view, _, _, cx| {
                view.talk.update(cx, |talk, cx| talk.go_to(slide, cx));
            },
        ));
        let number = number(slide, is_current, &palette);
        let cell = div().size_full().flex().items_center();
        match strip {
            Strip::Left | Strip::Hidden => cell
                .child(
                    div()
                        .w(px(NUMBER))
                        .flex_none()
                        .flex()
                        .justify_center()
                        .child(number),
                )
                .child(framed),
            Strip::Bottom => cell
                .flex_col()
                .justify_center()
                .gap(px(2.0))
                .child(framed)
                .child(number),
        }
        .into_any_element()
    }
}

impl Render for StripView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.density = window.scale_factor();
        let talk = self.talk.read(cx);
        let (current, strip) = (talk.slide(), talk.strip(self.part));
        let document = Rc::clone(&talk.document);
        if !Rc::ptr_eq(&document, &self.document) {
            self.ratio = ratio(&document);
            self.document = document;
            self.sheets.grow_old();
        }
        if self.seen != Some((current, strip)) {
            // The first time it is in the middle, and then only moves as far as needed.
            let is_known = self.seen.is_some_and(|(_, before)| before == strip);
            if !is_known {
                self.scroll = VirtualListScrollHandle::new();
            }
            let way = if is_known {
                ScrollStrategy::Nearest
            } else {
                ScrollStrategy::Center
            };
            self.scroll.scroll_to_item(current, way);
            self.seen = Some((current, strip));
        }
        let (width, height) = self.cell(strip);
        let count = self.document.contents().pages.len();
        let sizes = |one: Size<_>| Rc::new(vec![one; count]);
        let this = cx.entity();
        let palette = cx.strata().palette();
        let view = div()
            .id("strip")
            .role(Role::Group)
            .aria_label("Slides beside")
            .test_support()
            .relative()
            .flex_none()
            .bg(palette.base.hsla())
            .border_color(palette.hairline.hsla());
        match strip {
            Strip::Left | Strip::Hidden => {
                let sizes = sizes(size(px(WIDTH), px(height + FRAME + GAP)));
                let list = v_virtual_list(this, "strip-list", sizes, move |view, range, _, cx| {
                    view.slides(range, strip, cx)
                });
                view.w(px(WIDTH))
                    .h_full()
                    .border_r_1()
                    .py(space::SMALL)
                    .child(list.track_scroll(&self.scroll))
                    .child(Scrollbar::vertical(&self.scroll))
            }
            Strip::Bottom => {
                let sizes = sizes(size(px(width + FRAME + GAP), px(HEIGHT)));
                let list = h_virtual_list(this, "strip-list", sizes, move |view, range, _, cx| {
                    view.slides(range, strip, cx)
                });
                view.h(px(HEIGHT))
                    .w_full()
                    .border_t_1()
                    .px(space::SMALL)
                    .child(list.track_scroll(&self.scroll))
                    .child(Scrollbar::horizontal(&self.scroll))
            }
        }
    }
}
