//! Draws the dialog: what it is about, the search, and the apps.

use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{FocusTrapElement as _, Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Axis, Context, FontWeight, Pixels, Role, SharedString, Window, div, img, px,
    uniform_list,
};
use onyx_apps::Fit;
use onyx_ui::tokens::{Palette, radius, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _, scroll_fade};

use super::{Apps, AppsEvent, AppsView};
use crate::actions::{CONTEXT, Close, NextApp, PreviousApp};

const ROW: Pixels = px(36.0);
const ICON: Pixels = px(24.0);

impl Render for AppsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let icon = Icon::new(IconName::Search).with_size(px(14.0));
        let search = Input::new(&self.search)
            .prefix(icon.text_color(palette.muted.hsla()))
            .aria_label("Search for an app");
        let body = match &self.apps {
            // It answers before anyone could read a word about it.
            Apps::Asked => div().flex_1().into_any_element(),
            Apps::Unknown(reason) => message(reason.clone(), &palette),
            Apps::There(list) => match list.count() {
                0 => message("No app was found.".into(), &palette),
                count => self.rows(count, cx),
            },
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .id("apps")
            .role(Role::Dialog)
            .aria_label(self.title())
            .key_context(CONTEXT)
            .on_action(cx.listener(|_, _: &Close, _, cx| cx.emit(AppsEvent::Closed)))
            .on_action(cx.listener(|view, _: &PreviousApp, _, cx| view.step(-1, cx)))
            .on_action(cx.listener(|view, _: &NextApp, _, cx| view.step(1, cx)))
            .test_support()
            .child(self.title_bar(&palette, cx))
            .child(div().flex_none().p(space::SMALL).child(search))
            .child(body)
            // Nothing behind the dialog can be reached with Tab.
            .focus_trap("apps", &self.focus)
    }
}

impl AppsView {
    fn title_bar(&self, palette: &Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let close = Button::new("close-apps")
            .ghost()
            .small()
            .icon(IconName::X)
            .tooltip("Close (Esc)")
            .on_click(cx.listener(|_, _, _, cx| cx.emit(AppsEvent::Closed)));
        let title = div().flex_1().min_w_0().truncate().child(self.title());
        div()
            .flex_none()
            .h(px(40.0))
            .pl(space::MEDIUM)
            .pr(space::SMALL)
            .flex()
            .items_center()
            .gap(space::SMALL)
            .border_b_1()
            .border_color(palette.hairline.hsla())
            .child(title.font_weight(FontWeight::SEMIBOLD))
            .child(close)
    }

    fn rows(&self, count: usize, cx: &mut Context<Self>) -> AnyElement {
        let rows = cx.processor(|view, range, _, cx| view.visible(range, cx));
        let surface = cx.strata().palette().sheet.hsla();
        let scroll = self.scroll.0.borrow().base_handle.clone();
        let rows = uniform_list("app-rows", count, rows).track_scroll(&self.scroll);
        div()
            .id("app-list")
            .role(Role::ListBox)
            .aria_label("Apps")
            .test_support()
            .relative()
            .flex_1()
            .min_h_0()
            .px(space::SMALL)
            .pb(space::SMALL)
            .child(rows.size_full())
            .child(scroll_fade(&scroll, Axis::Vertical, surface))
            .vertical_scrollbar(&scroll)
            .into_any_element()
    }

    fn visible(&self, range: Range<usize>, cx: &Context<Self>) -> Vec<AnyElement> {
        let Some(list) = self.list() else {
            return Vec::new();
        };
        let palette = cx.strata().palette();
        let hover = palette.hover.hsla();
        // The list may have changed since it was measured.
        let visible = range.filter_map(|position| Some((position, list.get(position)?)));
        let row = |(position, (fit, app)): (usize, (Fit, &onyx_apps::App))| {
            let marked = position == list.marked();
            let note = match fit {
                Fit::Usual => Some("Usual app"),
                Fit::Fitting => Some("Fits this type"),
                Fit::Other => None,
            };
            let title = SharedString::from(app.title.clone());
            div()
                .id(SharedString::from(app.id.clone()))
                .role(Role::ListBoxOption)
                .aria_label(title.clone())
                .aria_selected(marked)
                .h(ROW)
                .w_full()
                .px(space::SMALL)
                .flex()
                .items_center()
                .gap(space::MEDIUM)
                .rounded(radius::CONTROL)
                .cursor_pointer()
                .text_sm()
                .map(|row| {
                    if marked {
                        row.bg(palette.selection.hsla())
                    } else {
                        row.hover(|row| row.bg(hover))
                    }
                })
                .on_click(cx.listener(move |view, _, _, cx| view.choose(position, cx)))
                .child(icon(app.icon.as_ref(), &palette))
                .child(div().flex_1().min_w_0().truncate().child(title))
                .children(note.map(|note| {
                    let note = div().flex_none().child(note);
                    note.text_size(text::SMALL).text_color(palette.muted.hsla())
                }))
                .test_support()
                .into_any_element()
        };
        visible.map(row).collect()
    }
}

/// The icon of an app, or a drawing of our own if there is none that works.
fn icon(file: Option<&Arc<Path>>, palette: &Palette) -> AnyElement {
    let color = palette.muted.hsla();
    let ours = move || {
        let icon = Icon::new(IconName::AppWindow).with_size(ICON);
        icon.text_color(color).into_any_element()
    };
    match file {
        Some(file) => img(Arc::clone(file))
            .size(ICON)
            .flex_none()
            .with_fallback(ours)
            .into_any_element(),
        None => ours(),
    }
}

fn message(text: SharedString, palette: &Palette) -> AnyElement {
    div()
        .flex_1()
        .flex()
        .items_center()
        .justify_center()
        .p(space::LARGE)
        .text_center()
        .text_sm()
        .text_color(palette.muted.hsla())
        .child(text)
        .into_any_element()
}
