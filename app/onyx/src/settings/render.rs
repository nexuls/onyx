//! Draws the dialog: a title bar, the pages at the left and one of them at the
//! right.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::FocusTrapElement as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::*;
use gpui_kit::{Axis, Context, ElementId, FontWeight, Pixels, Role, ScrollHandle, Window, div, px};
use onyx_appearance_ui::{icon_page, theme_page};
use onyx_ui::components::{Room, icon_button, word_button};
use onyx_ui::tokens::{Palette, button, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _, scroll_fade};

use super::actions::{CONTEXT, CloseSettings, SearchSettings};
use super::setting::{Reset, Section, resets};
use super::{Page, Said, SettingsEvent, SettingsView};

/// Narrower windows have no room for a column of pages.
const NARROW: Pixels = px(680.0);

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let narrow = window.viewport_size().width < NARROW;
        let page = self.page(&self.found(cx));
        let content = page.map(|page| self.content(page, narrow, window, cx));
        let body = div()
            .flex_1()
            .min_h_0()
            .flex()
            .when(narrow, Styled::flex_col)
            .child(self.navigation(narrow, window, cx))
            .child(div().flex_1().min_w_0().min_h_0().children(content));
        div()
            .size_full()
            .flex()
            .flex_col()
            .id("settings")
            .role(Role::Dialog)
            .aria_label("Settings")
            .key_context(CONTEXT)
            .on_action(cx.listener(|_, _: &CloseSettings, _, cx| cx.emit(SettingsEvent::Closed)))
            .on_action(cx.listener(|view, _: &SearchSettings, window, cx| {
                view.focus_search(window, cx);
            }))
            .child(Self::title_bar(&palette, cx))
            .child(body)
            // Nothing behind the dialog can be reached with Tab.
            .focus_trap("settings", &self.focus)
    }
}

impl SettingsView {
    fn title_bar(palette: &Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let close = icon_button("close-settings", IconName::X, Room::Bar)
            .tooltip("Close (Esc)")
            .on_click(cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::Closed)));
        div()
            .flex_none()
            .h(px(40.0))
            .pl(space::MEDIUM)
            .pr(space::SMALL)
            .flex()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(palette.hairline.hsla())
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Settings"))
            .child(close)
    }

    /// The page with its heading. It scrolls on its own, and each page starts at
    /// its top, because the scroll position belongs to the name.
    fn content(
        &self,
        page: Page,
        narrow: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let surface = cx.strata().palette().sheet.hsla();
        let scroll = window.use_keyed_state(page.title(), cx, |_, _| ScrollHandle::new());
        let scroll = scroll.read(cx).clone();
        let columns = if narrow { 2 } else { 4 };
        let query = self.query(cx);
        let sections = self.sections(page, &query, cx);
        let resets = if page == Page::Shortcuts {
            Self::shortcut_resets(cx)
        } else {
            resets(&sections)
        };
        let is_whole = page.is_about(&query);
        let cards = match page {
            Page::Appearance if is_whole => {
                Some(theme_page(&self.appearance, columns, cx).into_any_element())
            }
            Page::Icons => Some(icon_page(&self.appearance, columns, cx).into_any_element()),
            Page::Shortcuts => Some(self.shortcuts_page(&scroll, cx).into_any_element()),
            Page::General
            | Page::Appearance
            | Page::Sidebar
            | Page::Files
            | Page::Operations
            | Page::Apps
            | Page::Preview
            | Page::Editor
            | Page::Terminal
            | Page::Player
            | Page::Git
            | Page::Browser
            | Page::Advanced => None,
        };
        let content = div()
            .id(ElementId::from(page.title()))
            .role(Role::TabPanel)
            .aria_label(page.title())
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .child(
                div()
                    // Longer lines would tear a name and its control apart.
                    .max_w(px(840.0))
                    .p(space::LARGE)
                    .flex()
                    .flex_col()
                    .gap(space::LARGE)
                    .child(Self::heading(page, resets))
                    .children(self.said(cx))
                    .children(sections.into_iter().map(Section::draw))
                    .children(cards),
            );
        div()
            .relative()
            .size_full()
            .child(content)
            // Not up to the sides, where it would cover the round corners of the card.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(space::LARGE)
                    .right(space::LARGE)
                    .child(scroll_fade(&scroll, Axis::Vertical, surface)),
            )
            .vertical_scrollbar(&scroll)
    }

    /// The name of the page, and beside it the way back if something was changed.
    fn heading(page: Page, resets: Vec<Reset>) -> impl IntoElement + use<> {
        let title = div().text_lg().font_weight(FontWeight::SEMIBOLD);
        div()
            // As high with the button as without.
            .h(button::BAR)
            .flex()
            .items_center()
            .justify_between()
            .child(title.child(page.title()))
            .when(!resets.is_empty(), |heading| {
                let button = word_button("reset-page", "Reset page", Room::Bar);
                heading.child(button.on_click(move |_, window, cx| {
                    for reset in &resets {
                        reset(window, cx);
                    }
                }))
            })
    }

    fn said(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let palette = cx.strata().palette();
        let (text, color) = match self.said.as_ref()? {
            Said::Done(text) => (text, palette.muted),
            Said::Problem(text) => (text, palette.danger),
        };
        let line = div().id("said").role(Role::Status).aria_label(text.clone());
        let line = line.text_sm().text_color(color.hsla()).child(text.clone());
        Some(line.test_support())
    }
}
