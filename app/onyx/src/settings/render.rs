//! Draws the dialog: a title bar, the pages at the left and one of them at the
//! right.

use gpui_kit::assets::IconName;
use gpui_kit::component::FocusTrapElement as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::*;
use gpui_kit::{Axis, Context, ElementId, FontWeight, Pixels, Role, ScrollHandle, Window, div, px};
use onyx_appearance_ui::{icon_page, theme_page};
use onyx_ui::tokens::{Palette, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _, scroll_fade};

use super::actions::{CONTEXT, CloseSettings, SearchSettings};
use super::{Page, SettingsEvent, SettingsView};

/// Narrower windows have no room for a column of pages.
const NARROW: Pixels = px(680.0);

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let narrow = window.viewport_size().width < NARROW;
        let page = self.page(cx);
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
        let close = Button::new("close-settings")
            .ghost()
            .small()
            .icon(IconName::X)
            .tooltip("Close (Esc)")
            .on_click(cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::Closed)));
        div()
            .flex_none()
            .h(px(44.0))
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
        let columns = if narrow { 2 } else { 3 };
        let inside = match page {
            Page::Appearance => theme_page(&self.appearance, columns, cx).into_any_element(),
            Page::Icons => icon_page(&self.appearance, columns, cx).into_any_element(),
            Page::Files => self.files_page(cx).into_any_element(),
            Page::Shortcuts => self.shortcuts_page(cx).into_any_element(),
        };
        let heading = div().text_lg().font_weight(FontWeight::SEMIBOLD);
        let content = div()
            .id(ElementId::from(page.title()))
            .role(Role::TabPanel)
            .aria_label(page.title())
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .child(
                div()
                    .p(space::LARGE)
                    .flex()
                    .flex_col()
                    .gap(space::MEDIUM)
                    .child(heading.child(page.title()))
                    .child(inside),
            );
        div()
            .relative()
            .size_full()
            .child(content)
            .child(scroll_fade(&scroll, Axis::Vertical, surface))
            .vertical_scrollbar(&scroll)
    }
}
