//! The frame of the main window: title bar, sidebar, content and status bar.
//!
//! The shell decides only where things go. What fills the areas comes from the
//! slices.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Selectable as _, Sizable as _, TitleBar};
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Entity, Focusable as _, MouseButton, Pixels, Role, SharedString, Subscription, Window,
    div, px,
};
use onyx_appearance_ui::{AppearanceModel, AppearanceView, Closed};
use onyx_places_ui::{PlaceEvent, PlacesView};
use onyx_ui::tokens::{Palette, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};
use onyx_workbench::Tabs;
use onyx_workbench_ui::{CloseTab, NewTab, NextTab, PreviousTab, ReopenTab, SelectTab, TabStrip};

use crate::files::Files;

const SIDEBAR_WIDTH: Pixels = px(220.0);
const STATUS_HEIGHT: Pixels = px(28.0);

/// The root view of a window.
pub(crate) struct Shell {
    appearance: Entity<AppearanceModel>,
    files: Entity<Files>,
    places: Entity<PlacesView>,
    page: Page,
    _place_events: Subscription,
    _appearance_changes: Subscription,
    _file_changes: Subscription,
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
    pub(crate) fn new(
        appearance: Entity<AppearanceModel>,
        files: Entity<Files>,
        places: Entity<PlacesView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let place_events = cx.subscribe_in(&places, window, |shell, _, event, window, cx| {
            shell.with_files(window, cx, |files, window, cx| match event {
                PlaceEvent::Chosen(folder) => files.go_to(folder.clone(), window, cx),
                PlaceEvent::NewTabWanted(folder) => files.open_behind(folder.clone(), window, cx),
            });
        });
        Self {
            _file_changes: cx.observe(&files, |shell, files, cx| {
                let folder = files.read(cx).view().read(cx).folder().clone();
                let places = &shell.places;
                places.update(cx, |places, cx| places.set_folder(&folder, cx));
                cx.notify();
            }),
            _place_events: place_events,
            files,
            places,
            _appearance_changes: cx.observe(&appearance, |_, _, cx| cx.notify()),
            appearance,
            page: Page::Files,
        }
    }

    pub(crate) fn toggle_appearance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.page = match self.page {
            Page::Appearance { .. } => return self.show_files(window, cx),
            Page::Files => {
                let view = cx.new(|cx| AppearanceView::new(self.appearance.clone(), cx));
                window.focus(&view.focus_handle(cx), cx);
                let closed = cx.subscribe_in(&view, window, |shell, _, _: &Closed, window, cx| {
                    shell.show_files(window, cx);
                });
                Page::Appearance {
                    view,
                    _closed: closed,
                }
            }
        };
        cx.notify();
    }

    fn show_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.page = Page::Files;
        self.files.update(cx, |files, cx| files.focus(window, cx));
        cx.notify();
    }

    /// Runs a command for the tabs, and shows them if they were covered.
    fn with_files(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        run: impl FnOnce(&mut Files, &mut Window, &mut Context<Files>),
    ) {
        self.show_files(window, cx);
        self.files.update(cx, |files, cx| run(files, window, cx));
    }

    fn close_tab(&mut self, _: &CloseTab, window: &mut Window, cx: &mut Context<Self>) {
        match self.page {
            // Closes what is on screen, not a tab hidden behind it.
            Page::Appearance { .. } => self.show_files(window, cx),
            Page::Files => self.with_files(window, cx, Files::close_current_tab),
        }
    }

    fn select_tab(&mut self, tab: &SelectTab, window: &mut Window, cx: &mut Context<Self>) {
        let choose = |tabs: &mut Tabs<_>| tabs.select(tab.0.unwrap_or(tabs.count() - 1));
        self.with_files(window, cx, |files, window, cx| {
            files.switch(choose, window, cx);
        });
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
        let files = self.files.read(cx);
        let shell = cx.weak_entity();
        let tabs = TabStrip::new(
            files.titles(cx),
            files.position(),
            move |event, window, cx| {
                // Fails only while the window closes.
                let _ = shell.update(cx, |shell, cx| {
                    shell.with_files(window, cx, |files, window, cx| {
                        files.on_tab_event(event, window, cx);
                    });
                });
            },
        );
        TitleBar::new().child(
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_between()
                .pr(space::SMALL)
                .gap(space::SMALL)
                .child(tabs)
                .child(
                    div()
                        .flex_none()
                        // A press on the button must not move the window.
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(toggle),
                ),
        )
    }
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let status = self.appearance.read(cx).problems().next();
        let status = status.map(|problem| SharedString::from(problem.to_owned()));
        let status = status.unwrap_or_else(|| self.files.read(cx).status(cx));
        div()
            .on_action(cx.listener(Self::close_tab))
            .on_action(cx.listener(Self::select_tab))
            .on_action(cx.listener(|shell, _: &NewTab, window, cx| {
                shell.with_files(window, cx, Files::new_tab);
            }))
            .on_action(cx.listener(|shell, _: &ReopenTab, window, cx| {
                shell.with_files(window, cx, Files::reopen_tab);
            }))
            .on_action(cx.listener(|shell, _: &NextTab, window, cx| {
                shell.with_files(window, cx, |files, window, cx| {
                    files.switch(Tabs::select_next, window, cx);
                });
            }))
            .on_action(cx.listener(|shell, _: &PreviousTab, window, cx| {
                shell.with_files(window, cx, |files, window, cx| {
                    files.switch(Tabs::select_previous, window, cx);
                });
            }))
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
                    .child(sidebar(self.places.clone()))
                    .child(content(&self.page, &self.files, &palette)),
            )
            .child(status_bar(status, &palette))
    }
}

fn sidebar(places: Entity<PlacesView>) -> impl IntoElement {
    div()
        .id("sidebar")
        .role(Role::Navigation)
        .aria_label("Sidebar")
        .test_support()
        .w(SIDEBAR_WIDTH)
        .flex_none()
        .child(places)
}

fn content(page: &Page, files: &Entity<Files>, palette: &Palette) -> impl IntoElement + use<> {
    let area = div()
        .id("content")
        .role(Role::Main)
        .aria_label("Content")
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
        Page::Files => area.child(files.clone()),
        Page::Appearance { view, .. } => area.child(view.clone()),
    }
}

fn status_bar(message: SharedString, palette: &Palette) -> impl IntoElement {
    div()
        .id("status")
        .role(Role::Status)
        .aria_label("Status")
        .aria_value(message.clone())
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
