//! The frame of the main window: title bar, sidebar, content and status bar.
//!
//! The areas are empty until M1, when the `places`, `workbench` and `browse`
//! slices fill them. The shell decides only where things go.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Selectable as _, Sizable as _, TitleBar};
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Entity, Focusable as _, Pixels, Role, SharedString, Subscription, Window, div, px,
};
use onyx_appearance_ui::{AppearanceModel, AppearanceView, Closed};
use onyx_ui::tokens::{Palette, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

const SIDEBAR_WIDTH: Pixels = px(220.0);
const STATUS_HEIGHT: Pixels = px(28.0);

/// The root view of a window.
pub(crate) struct Shell {
    appearance: Entity<AppearanceModel>,
    page: Page,
    _appearance_changes: Subscription,
}

/// What fills the content area.
enum Page {
    Files,
    Appearance {
        view: Entity<AppearanceView>,
        _closed: Subscription,
    },
}

impl Shell {
    pub(crate) fn new(appearance: Entity<AppearanceModel>, cx: &mut Context<Self>) -> Self {
        Self {
            _appearance_changes: cx.observe(&appearance, |_, _, cx| cx.notify()),
            appearance,
            page: Page::Files,
        }
    }

    pub(crate) fn toggle_appearance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.page = match self.page {
            Page::Appearance { .. } => Page::Files,
            Page::Files => {
                let view = cx.new(|cx| AppearanceView::new(self.appearance.clone(), cx));
                window.focus(&view.focus_handle(cx), cx);
                let closed = cx.subscribe(&view, |shell, _, _: &Closed, cx| {
                    shell.page = Page::Files;
                    cx.notify();
                });
                Page::Appearance {
                    view,
                    _closed: closed,
                }
            }
        };
        cx.notify();
    }

    fn title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let open = matches!(self.page, Page::Appearance { .. });
        let toggle = Button::new("toggle-appearance")
            .ghost()
            .small()
            .icon(IconName::Palette)
            .selected(open)
            .tooltip("Appearance")
            .on_click(cx.listener(|shell, _, window, cx| shell.toggle_appearance(window, cx)));
        TitleBar::new().child(
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_between()
                .pr(space::SMALL)
                .text_sm()
                .child("Onyx")
                .child(toggle),
        )
    }
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let status = self.appearance.read(cx).problems().next();
        let status = status.map_or("Ready".into(), |problem| problem.to_owned().into());
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.base.hsla())
            .text_color(palette.text.hsla())
            .child(self.title_bar(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(sidebar(&palette))
                    .child(content(&self.page, &palette)),
            )
            .child(status_bar(status, &palette))
    }
}

fn sidebar(palette: &Palette) -> impl IntoElement {
    div()
        .id("sidebar")
        .role(Role::Navigation)
        .aria_label("Sidebar")
        .test_support()
        .w(SIDEBAR_WIDTH)
        .flex_none()
        .p(space::SMALL)
        .text_sm()
        .text_color(palette.muted.hsla())
        .child("Places")
}

fn content(page: &Page, palette: &Palette) -> impl IntoElement + use<> {
    let area = div()
        .id("content")
        .role(Role::Main)
        .aria_label("Files")
        .test_support()
        .flex_1()
        .min_w_0()
        .flex()
        .bg(palette.sheet.hsla())
        .border_t_1()
        .border_l_1()
        .border_color(palette.hairline.hsla())
        // Only the corner where the two layers meet is rounded.
        .rounded_tl(onyx_ui::tokens::radius::PANEL);
    match page {
        Page::Files => area
            .items_center()
            .justify_center()
            .text_color(palette.muted.hsla())
            .child("Browsing files arrives in the next milestone."),
        Page::Appearance { view, .. } => area.child(view.clone()),
    }
}

fn status_bar(message: SharedString, palette: &Palette) -> impl IntoElement {
    div()
        .id("status")
        .role(Role::Status)
        .aria_label("Status")
        .test_support()
        .h(STATUS_HEIGHT)
        .flex_none()
        .px(space::MEDIUM)
        .flex()
        .items_center()
        .text_xs()
        .bg(palette.base.hsla())
        .border_t_1()
        .border_color(palette.hairline.hsla())
        .text_color(palette.muted.hsla())
        .child(message)
}

#[cfg(test)]
mod tests;
