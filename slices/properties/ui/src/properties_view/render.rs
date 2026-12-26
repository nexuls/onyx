//! Draws the frame of the dialog: what it is about, the pages, and the buttons.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{FocusTrapElement as _, Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Axis, Context, FontWeight, Pixels, Role, SharedString, Window, div, px,
};
use onyx_properties::Facts;
use onyx_ui::components::{FileIcon, Room, Segments, icon_button};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _, scroll_fade};

use super::{Page, PropertiesEvent, PropertiesView, State};
use crate::actions::{CONTEXT, Close};
use crate::words;

const ICON: Pixels = px(40.0);

impl Render for PropertiesView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let body = match &self.state {
            // It answers before anyone could read a word about it.
            State::Asked => div().flex_1().into_any_element(),
            State::Unknown(reason) => div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .p(space::LARGE)
                .text_center()
                .text_sm()
                .text_color(palette.muted.hsla())
                .child(reason.clone())
                .into_any_element(),
            State::There(facts) => self.pages(facts, cx),
        };
        let buttons = (self.page == Page::Permissions).then(|| self.permission_buttons(cx));
        div()
            .size_full()
            .flex()
            .flex_col()
            .id("properties")
            .role(Role::Dialog)
            .aria_label("Properties")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|_, _: &Close, _, cx| cx.emit(PropertiesEvent::Closed)))
            .test_support()
            .child(self.header(cx))
            .child(body)
            .children(buttons.flatten())
            // Nothing behind the dialog can be reached with Tab.
            .focus_trap("properties", &self.focus)
    }
}

impl PropertiesView {
    fn header(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let facts = self.facts();
        let icon = facts.map(|facts| match facts.single() {
            Some(item) => {
                let name = SharedString::from(item.entry.name.display().to_string());
                let icon = FileIcon::new(item.entry.category).named(name);
                icon.size(ICON).into_any_element()
            }
            None => Icon::new(IconName::Files)
                .with_size(ICON)
                .text_color(palette.muted.hsla())
                .into_any_element(),
        });
        let name = facts.map_or_default(words::heading);
        let kind = facts.map_or_default(words::kind);
        let close = icon_button("close-properties", IconName::X, Room::Bar)
            .tooltip("Close (Esc)")
            .on_click(cx.listener(|_, _, _, cx| cx.emit(PropertiesEvent::Closed)));
        div()
            .flex_none()
            .p(space::MEDIUM)
            .flex()
            .items_center()
            .gap(space::MEDIUM)
            .child(div().flex_none().size(ICON).children(icon))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_sm()
                            .text_color(palette.muted.hsla())
                            .child(kind),
                    ),
            )
            .child(div().flex_none().self_start().child(close))
    }

    fn pages(&self, facts: &Facts, cx: &Context<Self>) -> AnyElement {
        let surface = cx.strata().palette().sheet.hsla();
        let mut pages = vec![
            (Page::General, "General"),
            (Page::Permissions, "Permissions"),
        ];
        if self.file().is_some() {
            pages.push((Page::Checksums, "Checksums"));
        }
        let view = cx.weak_entity();
        let choice = Segments::new("Page", self.page, pages, move |page, window, cx| {
            // Fails when the dialog was closed.
            let _ = view.update(cx, |view, cx| view.turn_to(page, window, cx));
        });
        let page = match self.page {
            Page::General => self.general(facts, cx).into_any_element(),
            Page::Permissions => self.permissions(facts, cx).into_any_element(),
            Page::Checksums => div().children(self.checksums.clone()).into_any_element(),
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(div().flex_none().flex().px(space::MEDIUM).child(choice))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("property-page")
                            .size_full()
                            .p(space::MEDIUM)
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .child(page),
                    )
                    .child(scroll_fade(&self.scroll, Axis::Vertical, surface))
                    .vertical_scrollbar(&self.scroll),
            )
            .into_any_element()
    }
}
