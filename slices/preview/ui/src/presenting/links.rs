//! The links on a slide, which work during a talk as well.

use std::rc::Rc;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Role, SharedString, div, px};
use onyx_preview::{PageLink, Target, Words};

use super::slide_view::{SlideView, Which};

impl SlideView {
    /// Reads where the links are.
    pub(super) fn read_words(&mut self, slide: usize, cx: &Context<Self>) {
        let is_here = self.words.as_ref().is_some_and(|(page, _)| *page == slide);
        let is_coming = self.reading.as_ref().is_some_and(|(it, _)| *it == slide);
        if self.which == Which::Next || is_here || is_coming {
            return;
        }
        let answer = self.document.words(slide);
        let reading = cx.spawn(async move |view, cx| {
            let words = match answer.recv().await {
                Ok(Ok(words)) => words,
                Ok(Err(_)) | Err(_) => Words::default(),
            };
            let _ = view.update(cx, |view: &mut Self, cx| {
                view.words = Some((slide, Rc::new(words)));
                view.reading = None;
                cx.notify();
            });
        });
        self.reading = Some((slide, reading));
    }

    pub(super) fn links(&self, slide: usize, scale: f32) -> Vec<AnyElement> {
        let words = self.words.as_ref().filter(|(page, _)| *page == slide);
        let links = words.map_or_default(|(_, words)| words.links());
        links
            .iter()
            .enumerate()
            .map(|(number, it)| self.link(number, it, scale))
            .collect()
    }

    fn link(&self, number: usize, link: &PageLink, scale: f32) -> AnyElement {
        let PageLink { area, target } = link.clone();
        let words = SharedString::from(match &target {
            Target::Web(address) => address.clone(),
            Target::Place(place) => format!("Page {}", place.page + 1),
        });
        let talk = self.talk.clone();
        div()
            .id(("link", number))
            .role(Role::Link)
            .aria_label(words)
            .test_support()
            .absolute()
            .left(px(area.left * scale))
            .top(px(area.top * scale))
            .w(px((area.right - area.left) * scale))
            .h(px((area.bottom - area.top) * scale))
            .cursor_pointer()
            .on_click(move |_, _, cx| {
                // Otherwise the next slide would come as well.
                cx.stop_propagation();
                match &target {
                    Target::Web(address) => cx.open_url(address),
                    Target::Place(place) => talk.update(cx, |talk, cx| talk.go_to(place.page, cx)),
                }
            })
            .into_any_element()
    }
}
