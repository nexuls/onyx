//! The list of pages, with the search field above it.
//!
//! The list is one stop for the Tab key, and the arrow keys go through the
//! pages, as in the tabs of other apps.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::input::Input;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Role, Window, div, px, transparent_black};
use onyx_ui::tokens::{radius, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::actions::{NextPage, PAGES_CONTEXT, PreviousPage};
use super::page::GROUPS;
use super::{Page, SettingsView};

impl SettingsView {
    /// A column at the left, or in a `narrow` window a row at the top.
    pub(super) fn navigation(&self, narrow: bool, window: &Window, cx: &mut Context<Self>) -> Div {
        let palette = cx.strata().palette();
        let muted = palette.muted.hsla();
        let icon = Icon::new(IconName::Search).with_size(px(14.0));
        let search = Input::new(&self.search)
            .small()
            .prefix(icon.text_color(muted))
            .aria_label("Search the settings");
        let nothing = self.found(cx).is_empty();
        div()
            .flex_none()
            .p(space::SMALL)
            .flex()
            .flex_col()
            .gap(space::SMALL)
            .bg(palette.base.hsla())
            .border_color(palette.hairline.hsla())
            .map(|navigation| {
                if narrow {
                    navigation.border_b_1()
                } else {
                    // Children are not clipped to the round corner of the card.
                    let column = navigation.w(px(208.0)).h_full().border_r_1();
                    column.rounded_bl(radius::CARD - px(1.0))
                }
            })
            .child(search)
            .child(self.pages(narrow, window, cx))
            .when(nothing, |navigation| {
                navigation.child(
                    div()
                        .px(space::SMALL)
                        .text_sm()
                        .text_color(muted)
                        .child("No settings found."),
                )
            })
    }

    fn pages(
        &self,
        narrow: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let muted = cx.strata().palette().muted.hsla();
        let (found, current) = (self.found(cx), self.page(cx));
        // A mouse user knows where they clicked and needs no second mark.
        let outlined = self.navigation.is_focused(window) && window.last_input_was_keyboard();
        let mut items = Vec::new();
        for (title, pages) in GROUPS {
            let pages: Vec<_> = pages.iter().filter(|page| found.contains(page)).collect();
            if pages.is_empty() {
                continue;
            }
            if !narrow {
                let title = div().px(space::SMALL).pt(space::SMALL).child(title);
                let title = title
                    .pb(space::TIGHT)
                    .text_size(text::SMALL)
                    .text_color(muted);
                items.push(title.into_any_element());
            }
            for page in pages {
                let is_current = current == Some(*page);
                let item = Self::page_button(*page, is_current, is_current && outlined, cx);
                items.push(item.into_any_element());
            }
        }
        div()
            .id("pages")
            .role(Role::TabList)
            .aria_label("Pages")
            .key_context(PAGES_CONTEXT)
            .track_focus(&self.navigation)
            .tab_index(0)
            .on_action(cx.listener(|view, _: &PreviousPage, _, cx| view.step(false, cx)))
            .on_action(cx.listener(|view, _: &NextPage, _, cx| view.step(true, cx)))
            .test_support()
            .flex()
            .map(|pages| {
                if narrow {
                    pages.flex_wrap()
                } else {
                    pages.flex_col()
                }
            })
            .gap(px(2.0))
            .children(items)
    }

    fn page_button(
        page: Page,
        current: bool,
        outlined: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let (text, hover) = (palette.text.hsla(), palette.hover.hsla());
        let outline = if outlined {
            palette.accent.hsla()
        } else {
            transparent_black()
        };
        div()
            .id(page.title())
            .role(Role::Tab)
            .aria_label(page.title())
            .aria_selected(current)
            .test_support()
            .flex_none()
            .h(px(28.0))
            .px(space::SMALL - px(1.0))
            .flex()
            .items_center()
            .gap(space::SMALL)
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(outline)
            .cursor_pointer()
            .text_sm()
            .map(|item| {
                if current {
                    item.bg(palette.selection.hsla()).text_color(text)
                } else {
                    item.text_color(palette.muted.hsla())
                        .hover(|item| item.bg(hover).text_color(text))
                }
            })
            .on_click(cx.listener(move |view, _, _, cx| view.choose(page, cx)))
            .child(Icon::new(page.icon()).with_size(px(16.0)))
            .child(page.title())
    }

    fn choose(&mut self, page: Page, cx: &mut Context<Self>) {
        self.chosen = page;
        cx.notify();
    }

    /// Goes to the page before or after, and stays at the ends.
    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let (found, current) = (self.found(cx), self.page(cx));
        let Some(position) = found.iter().position(|page| Some(*page) == current) else {
            return;
        };
        let next = if forward {
            position + 1
        } else {
            position.saturating_sub(1)
        };
        if let Some(page) = found.get(next) {
            self.choose(*page, cx);
        }
    }
}
