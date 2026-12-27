//! Draws one page: its picture, what is found and chosen on it, and its links.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Bounds, Context, Corners, Hsla, Pixels, Role, SharedString, Window, canvas,
    div, fill, point, px, size, white,
};
use onyx_preview::{Area, PageLink, Target};
use onyx_ui::tokens::text;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::DocumentView;
use super::sheets::Drawn;

/// Paper stays white, so these are never on anything dark.
const CHOSEN: f32 = 0.3;
const FOUND: f32 = 0.35;
const SHOWN: f32 = 0.6;

impl DocumentView {
    pub(super) fn page(&self, page: usize, cx: &Context<Self>) -> impl IntoElement + use<> {
        let scale = self.shelf.scale();
        let area = self.shelf.page(page);
        let pictures = picture(self.pages.drawn(page), scale, self.density);
        let marks = self.marks(page, cx);
        let links: Vec<_> = match self.words(page) {
            Some(words) => {
                let links = words.links().iter().enumerate();
                links
                    .map(|(number, it)| link(page, number, it, scale, cx))
                    .collect()
            }
            None => Vec::new(),
        };
        let failed = self.pages.has_failed(page).then(|| {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(text::SMALL)
                // Dark letters, whatever the theme is.
                .text_color(gpui_kit::black().opacity(0.6))
                .child("This page cannot be shown.")
        });
        div()
            .id(("page", page))
            .role(Role::Image)
            .aria_label(SharedString::from(format!("Page {}", page + 1)))
            .test_support()
            .absolute()
            .left(px(area.left))
            .top(px(area.top))
            .w(px(area.right - area.left))
            .h(px(area.bottom - area.top))
            .bg(white())
            .shadow_sm()
            .child(pictures)
            .child(painted(marks, scale))
            .children(links)
            .children(failed)
    }

    /// What is coloured on a page, in points.
    fn marks(&self, page: usize, cx: &App) -> Vec<(Area, Hsla)> {
        let Some(words) = self.words(page) else {
            return Vec::new();
        };
        let mut marks = Vec::new();
        let color = cx.theme().warning;
        for (letters, is_shown) in self.find.iter().flat_map(|find| find.on(page)) {
            let color = color.opacity(if is_shown { SHOWN } else { FOUND });
            marks.extend(words.lines(letters).into_iter().map(|line| (line, color)));
        }
        if let Some(choice) = self.choice {
            let color = cx.strata().palette().accent.hsla().opacity(CHOSEN);
            let lines = words.lines(choice.on(page, words.len()));
            marks.extend(lines.into_iter().map(|line| (line, color)));
        }
        marks
    }
}

fn painted(marks: Vec<(Area, Hsla)>, scale: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |page, (), window, _| {
            for (area, color) in marks {
                window.paint_quad(fill(on_page(page.origin, area, scale), color));
            }
        },
    )
    .absolute()
    .size_full()
}

/// Draws a page, however old its picture is. `scale` counts our pixels for each point.
pub(super) fn picture(drawn: Vec<Drawn>, scale: f32, density: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |page, (), window, _| {
            // Letters are sharp only if each pixel falls on one of the screen.
            let snap = |length: Pixels| px((f32::from(length) * density).round() / density);
            let origin = point(snap(page.origin.x), snap(page.origin.y));
            for Drawn { image, part, .. } in drawn {
                let place = on_page(origin, of(part), scale);
                let painted = window.paint_image(page, place, Corners::default(), image, 0, false);
                if let Err(error) = painted {
                    log::warn!("a page could not be drawn: {error}");
                }
            }
        },
    )
    .absolute()
    .size_full()
}

/// Where a part of a page is, in points.
#[expect(
    clippy::cast_precision_loss,
    reason = "a page has far fewer pixels than these numbers can tell apart"
)]
fn of(part: onyx_preview::PagePart) -> Area {
    let (left, top) = (part.left as f32, part.top as f32);
    Area {
        left: left / part.scale,
        top: top / part.scale,
        right: (left + f32::from(part.width)) / part.scale,
        bottom: (top + f32::from(part.height)) / part.scale,
    }
}

fn on_page(origin: gpui_kit::Point<Pixels>, area: Area, scale: f32) -> Bounds<Pixels> {
    let corner = origin + point(px(area.left * scale), px(area.top * scale));
    let (width, height) = (area.right - area.left, area.bottom - area.top);
    Bounds::new(corner, size(px(width * scale), px(height * scale)))
}

fn link(
    page: usize,
    number: usize,
    link: &PageLink,
    scale: f32,
    cx: &Context<DocumentView>,
) -> AnyElement {
    let PageLink { area, target } = link.clone();
    let words = SharedString::from(match &target {
        Target::Web(address) => address.clone(),
        Target::Place(place) => format!("Page {}", place.page + 1),
    });
    let follow = cx.listener(
        move |view: &mut DocumentView, _, _: &mut Window, cx| match &target {
            Target::Web(address) => cx.open_url(address),
            Target::Place(place) => view.go_to(*place, cx),
        },
    );
    div()
        .id(SharedString::from(format!("link-{page}-{number}")))
        .role(Role::Link)
        .aria_label(words.clone())
        .test_support()
        .absolute()
        .left(px(area.left * scale))
        .top(px(area.top * scale))
        .w(px((area.right - area.left) * scale))
        .h(px((area.bottom - area.top) * scale))
        .cursor_pointer()
        .tooltip(move |window, cx| Tooltip::new(words.clone()).build(window, cx))
        .on_click(follow)
        .into_any_element()
}
