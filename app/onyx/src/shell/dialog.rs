//! The settings, on a card over the dimmed window.
//!
//! The window stays visible behind it, so a theme can be judged by what it does
//! to real files.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, MouseButton, Subscription, Window, div, px};
use onyx_ui::tokens::{motion, radius, space};
use onyx_ui::{ActiveStrata as _, Glide, ToHsla as _};

use super::Shell;
use crate::settings::{Page, SettingsEvent, SettingsView};

/// The settings on screen, or on their way out.
pub(super) struct Dialog {
    view: Entity<SettingsView>,
    leaving: bool,
    strength: Glide<f32>,
    _events: Subscription,
}

impl Shell {
    pub(super) fn toggle_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.has_dialog() {
            self.close_dialog(window, cx);
        } else {
            self.open_settings(None, window, cx);
        }
    }

    /// Opens the settings at a page, or where they were left.
    pub(super) fn open_settings(
        &mut self,
        page: Option<Page>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.questions.read(cx).asks() {
            return;
        }
        if let Some(dialog) = self.dialog.as_ref().filter(|dialog| !dialog.leaving) {
            dialog.view.update(cx, |view, cx| {
                if let Some(page) = page {
                    view.show(page, window, cx);
                }
                view.focus_search(window, cx);
            });
            return;
        }
        let page = page.unwrap_or(self.settings_page);
        let view = cx.new(|cx| {
            let (appearance, files) = (self.appearance.clone(), self.files.clone());
            SettingsView::new(page, appearance, files, self.memory.clone(), window, cx)
        });
        view.update(cx, |view, cx| view.focus_search(window, cx));
        let events = cx.subscribe_in(&view, window, |shell, _, event, window, cx| match event {
            SettingsEvent::Closed => shell.close_dialog(window, cx),
            SettingsEvent::SidebarToggled => shell.toggle_sidebar(cx),
        });
        self.dialog = Some(Dialog {
            view,
            leaving: false,
            strength: Glide::from(0.0, window, cx),
            _events: events,
        });
        cx.notify();
    }

    /// Gives the keys to the dialog, if there is one.
    pub(super) fn focus_dialog(&self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let dialog = self.dialog.as_ref().filter(|dialog| !dialog.leaving);
        if let Some(dialog) = dialog {
            dialog.view.update(cx, |view, cx| view.focus(window, cx));
        }
        dialog.is_some()
    }

    /// Whether something covers the files. One that fades out no longer does.
    pub(super) fn has_dialog(&self) -> bool {
        self.dialog.as_ref().is_some_and(|dialog| !dialog.leaving)
    }

    pub(super) fn close_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.has_dialog() {
            if let Some(dialog) = &mut self.dialog {
                dialog.leaving = true;
                self.settings_page = dialog.view.read(cx).chosen();
            }
            self.files.update(cx, |files, cx| files.focus(window, cx));
            cx.notify();
        }
    }

    pub(super) fn dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let dialog = self.dialog.as_ref()?;
        let leaving = dialog.leaving;
        let target = if leaving { 0.0 } else { 1.0 };
        let strength = dialog.strength.to(target, motion::normal(), window, cx);
        if leaving && strength <= 0.0 {
            self.dialog = None;
            return None;
        }
        let palette = cx.strata().palette();
        let card = div()
            .relative()
            // Comes up a little while it appears.
            .top(px(12.0) * (1.0 - strength))
            .size_full()
            .max_w(px(800.0))
            .max_h(px(640.0))
            .overflow_hidden()
            .rounded(radius::CARD)
            .border_1()
            .border_color(palette.hairline.hsla())
            .bg(palette.sheet.hsla())
            .shadow_lg()
            // Only a press beside the card closes it.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(dialog.view.clone());
        let shade = div()
            .id("shade")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .p(space::LARGE)
            .bg(gpui_kit::black().opacity(0.4))
            .opacity(strength)
            .when(!leaving, |shade| {
                shade.occlude().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|shell, _, window, cx| shell.close_dialog(window, cx)),
                )
            })
            .child(card);
        Some(shade)
    }
}
