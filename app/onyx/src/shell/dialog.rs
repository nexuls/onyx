//! The settings, on a card over the dimmed window.
//!
//! The window stays visible behind it, so a theme can be judged by what it does
//! to real files.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Focusable as _, MouseButton, Subscription, Window, div, px};
use onyx_appearance_ui::{AppearanceView, Closed};
use onyx_ui::tokens::{motion, radius, space};
use onyx_ui::{ActiveStrata as _, Glide, ToHsla as _};

use super::Shell;

/// The settings on screen, or on their way out.
pub(super) struct Dialog {
    view: Entity<AppearanceView>,
    leaving: bool,
    strength: Glide<f32>,
    _closed: Subscription,
}

impl Shell {
    pub(crate) fn toggle_appearance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.has_dialog() {
            return self.close_dialog(window, cx);
        }
        let view = cx.new(|cx| AppearanceView::new(self.appearance.clone(), cx));
        window.focus(&view.focus_handle(cx), cx);
        let closed = cx.subscribe_in(&view, window, |shell, _, _: &Closed, window, cx| {
            shell.close_dialog(window, cx);
        });
        self.dialog = Some(Dialog {
            view,
            leaving: false,
            strength: Glide::from(0.0, window, cx),
            _closed: closed,
        });
        cx.notify();
    }

    /// Whether something covers the files. One that fades out no longer does.
    pub(super) fn has_dialog(&self) -> bool {
        self.dialog.as_ref().is_some_and(|dialog| !dialog.leaving)
    }

    pub(super) fn close_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.has_dialog() {
            if let Some(dialog) = &mut self.dialog {
                dialog.leaving = true;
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
            .max_w(px(860.0))
            .max_h(px(680.0))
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
            .p(space::LARGE * 2.0)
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
