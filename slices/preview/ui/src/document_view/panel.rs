//! The panel beside the pages: small pages, or the outline.

use std::ops::Range;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::{TestSupportExt as _, v_virtual_list};
use gpui_kit::component::Selectable as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Role, ScrollStrategy, SharedString, div, px, size, uniform_list, white,
};
use onyx_preview::{Deck, Heading};
use onyx_ui::components::{Room, icon_button};
use onyx_ui::tokens::{RowSizes as _, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::DocumentView;
use crate::sheets::{Wish, picture};

/// How high a small page gets at most, counted in its widths.
const HIGHEST: f32 = 1.6;
/// Below a small page, for its number.
const NUMBER: f32 = 20.0;
/// Around a small page, with the line that marks it.
const FRAME: f32 = 4.0;
/// Between two of them.
const BETWEEN: f32 = 8.0;
/// So many are kept beside those in sight.
const NEAR: usize = 12;
/// How far a heading stands in for each part that it is in.
const DEEPER: f32 = 12.0;

/// What the panel shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Panel {
    Pages,
    Outline,
}

impl DocumentView {
    pub(super) fn toggle_panel(&mut self, cx: &mut Context<Self>) {
        self.panel = match self.panel {
            Some(_) => None,
            // Whoever has written an outline wants it to be used.
            None if self.contents().outline.is_empty() => Some(Panel::Pages),
            None => Some(Panel::Outline),
        };
        // It may be anywhere since.
        self.strip_page = usize::MAX;
        cx.notify();
    }

    /// A part of the view, so that the pages always have most of it.
    fn side_width(&self, panel: Panel) -> f32 {
        let whole = f32::from(self.whole.width);
        match panel {
            Panel::Pages => (whole * 0.26).clamp(72.0, 152.0),
            // Titles need more room than pictures.
            Panel::Outline => (whole * 0.38).clamp(112.0, 220.0),
        }
    }

    pub(super) fn side(
        &mut self,
        panel: Panel,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let width = self.side_width(panel);
        let has_outline = !self.contents().outline.is_empty();
        let choice = |it: Panel, icon, words: &'static str| {
            icon_button(words, icon, Room::Row)
                .accessibility_label(words)
                .tooltip(words)
                .selected(it == panel)
                .on_click(cx.listener(move |view, _, _, cx| {
                    (view.panel, view.strip_page) = (Some(it), usize::MAX);
                    cx.notify();
                }))
        };
        let choice = has_outline.then(|| {
            div()
                .flex_none()
                .pt(space::TIGHT)
                .flex()
                .justify_center()
                .gap(space::TIGHT)
                .child(choice(Panel::Outline, IconName::TableOfContents, "Outline"))
                .child(choice(Panel::Pages, IconName::GalleryVertical, "Pages"))
        });
        let content = match panel {
            Panel::Pages => self.strip(width, cx),
            Panel::Outline => self.outline(cx),
        };
        div()
            .id("panel")
            .role(Role::Group)
            .aria_label("Small pages or outline")
            .test_support()
            .flex_none()
            .w(px(width))
            .h_full()
            .flex()
            .flex_col()
            .gap(space::TIGHT)
            .border_r_1()
            .border_color(cx.strata().palette().hairline.hsla())
            .children(choice)
            .child(content)
    }

    /// How large a small page is, and how many pixels it has for each point.
    fn small_size(&self, page: usize) -> (f32, f32, f32) {
        let room = self.side_width(Panel::Pages) - 2.0 * (FRAME + BETWEEN);
        let size = self.contents().pages.get(page);
        let (width, height) = size.map_or((1.0, 1.0), |page| (page.width, page.height));
        let scale = (room / width).min(room * HIGHEST / height);
        (width * scale, height * scale, scale)
    }

    fn strip(&mut self, width: f32, cx: &Context<Self>) -> AnyElement {
        let current = self.current();
        if self.strip_page != current {
            let way = if self.strip_page == usize::MAX {
                ScrollStrategy::Center
            } else {
                ScrollStrategy::Nearest
            };
            self.strip_page = current;
            self.strip_scroll.scroll_to_item(current, way);
        }
        // Each is only as high as its page.
        let sizes = (0..self.count()).map(|page| {
            let (_, height, _) = self.small_size(page);
            size(px(width), px(height + 2.0 * FRAME + NUMBER + BETWEEN))
        });
        let list = v_virtual_list(
            cx.entity(),
            "strip",
            Rc::new(sizes.collect()),
            |view, range, _, cx| view.small_pages(range, cx),
        );
        div()
            .flex_1()
            .min_h_0()
            .pt(px(BETWEEN))
            .child(list.track_scroll(&self.strip_scroll))
            .into_any_element()
    }

    fn small_pages(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        // The list measures its first line alone, which says nothing about what is in sight.
        if range.len() > 1 {
            let near = range.start.saturating_sub(NEAR)..=range.end + NEAR;
            self.strip.keep(&near, cx);
        }
        range.map(|page| self.small_page(page, cx)).collect()
    }

    fn small_page(&mut self, page: usize, cx: &Context<Self>) -> AnyElement {
        let (width, height, scale) = self.small_size(page);
        let wish = Wish {
            page,
            scale: scale * self.density,
            seen: None,
        };
        self.strip.draw(
            &Deck::from(&self.document),
            wish,
            |view: &mut Self| &mut view.strip,
            cx,
        );
        let is_current = self.current_pages().contains(&page);
        let palette = cx.strata().palette();
        let color = if is_current {
            palette.accent
        } else {
            palette.hairline
        };
        let number = SharedString::from((page + 1).to_string());
        let picture = div()
            .relative()
            .w(px(width))
            .h(px(height))
            .bg(white())
            .child(picture(self.strip.drawn(page), scale, self.density));
        div()
            .id(("small-page", page))
            .role(Role::Button)
            .aria_label(SharedString::from(format!("Go to page {number}")))
            .test_support()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .cursor_pointer()
            .on_click(cx.listener(move |view, _, _, cx| view.go_to_page(page, cx)))
            .child(
                div()
                    .p(px(FRAME / 2.0))
                    .border_2()
                    .border_color(color.hsla())
                    .rounded(px(4.0))
                    .child(picture),
            )
            .child(
                div()
                    .h(px(NUMBER))
                    .text_size(text::SMALL)
                    .text_color(
                        if is_current {
                            palette.text
                        } else {
                            palette.muted
                        }
                        .hsla(),
                    )
                    .child(number),
            )
            .into_any_element()
    }

    fn outline(&self, cx: &mut Context<Self>) -> AnyElement {
        uniform_list(
            "outline",
            self.contents().outline.len(),
            cx.processor(|view, range: Range<usize>, _, cx| view.headings(range, cx)),
        )
        .flex_1()
        .min_h_0()
        .w_full()
        .into_any_element()
    }

    fn headings(&self, range: Range<usize>, cx: &Context<Self>) -> Vec<AnyElement> {
        let palette = cx.strata().palette();
        let contents = self.contents();
        // The last one that begins above the lower part of the view.
        let line = self.offset().1 + f32::from(self.room.height) / 3.0;
        let is_before = |heading: &Heading| {
            let place = heading.place;
            place.is_some_and(|place| self.shelf.height_of(place) <= line)
        };
        let here = contents.outline.iter().rposition(is_before);
        let row = |number: usize| {
            let heading = contents.outline.get(number)?;
            let place = heading.place;
            let title = SharedString::from(heading.title.clone());
            let is_here = here == Some(number);
            let muted = palette.muted.hsla();
            let row = div()
                .id(("heading", number))
                .role(Role::Button)
                .aria_label(title.clone())
                .test_support()
                .h(cx.strata().density.row_height())
                .w_full()
                .px(space::SMALL)
                .pl(space::SMALL + px(f32::from(heading.depth) * DEEPER))
                .flex()
                .items_center()
                .gap(space::SMALL)
                .text_size(text::SMALL)
                .text_color(if is_here { palette.text.hsla() } else { muted })
                .when(is_here, |row| row.bg(palette.selection.hsla()))
                .child(div().flex_1().min_w_0().truncate().child(title));
            let row = match place {
                Some(place) => row
                    .cursor_pointer()
                    .hover(|row| row.text_color(palette.text.hsla()))
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.go_to(place, cx);
                    }))
                    .child(
                        div()
                            .flex_none()
                            .text_color(muted)
                            .child((place.page + 1).to_string()),
                    ),
                None => row,
            };
            Some(row.into_any_element())
        };
        range.filter_map(row).collect()
    }
}
