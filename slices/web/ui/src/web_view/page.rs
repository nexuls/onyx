//! Shows the picture of the page, and tells the engine how large it is seen.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    Bounds, Context, ElementInputHandler, HitboxBehavior, MouseMoveEvent, MouseUpEvent, Pixels,
    Role, Window, canvas, div, img, px,
};
use onyx_theme::Appearance;
use onyx_ui::ActiveStrata as _;
use onyx_web::{Order, Viewport};

use super::WebView;
use crate::WebModel;
use crate::actions::PAGE;
use crate::model::Running;

impl WebView {
    pub(super) fn page(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let scale = window.scale_factor();
        #[allow(clippy::cast_precision_loss, reason = "screens are small enough")]
        let length = |pixels: i32| px(pixels as f32 / scale);
        let picture = self.picture.clone().map(|picture| {
            let size = picture.size(0);
            img(picture)
                .absolute()
                .top_0()
                .left_0()
                .w(length(size.width.0))
                .h(length(size.height.0))
        });
        div()
            .id("page")
            .role(Role::Document)
            .aria_label(self.title())
            .test_support()
            .key_context(PAGE)
            .track_focus(&self.focus)
            .flex_1()
            .min_h_0()
            .relative()
            .overflow_hidden()
            .cursor(self.cursor)
            .on_key_down(cx.listener(Self::key_down))
            .on_key_up(cx.listener(Self::key_up))
            .on_any_mouse_down(cx.listener(Self::mouse_down))
            .on_scroll(cx.listener(|view, event, _, cx| view.scroll(event, cx)))
            .children(picture)
            .child(self.sensor(cx))
    }

    /// Lies over the page, learns where it is, and hears the mouse also beyond its edges.
    fn sensor(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (view, place): (_, Rc<Cell<Bounds<Pixels>>>) = (cx.entity(), Rc::clone(&self.place));
        let (moved, focus) = (view.clone(), self.focus.clone());
        canvas(
            move |area, window, cx| {
                if place.replace(area) != area {
                    // Nothing can ask for another frame while one is drawn.
                    window.defer(cx, move |_, cx| view.update(cx, |_, cx| cx.notify()));
                }
                window.insert_hitbox(area, HitboxBehavior::Normal)
            },
            move |area, hitbox, window, cx| {
                let input = ElementInputHandler::new(area, moved.clone());
                window.handle_input(&focus, input, cx);
                let released = moved.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    let is_ours = hitbox.is_hovered(window) || moved.read(cx).pressed.is_some();
                    if phase.bubble() && is_ours && !cx.has_active_drag() {
                        moved.update(cx, |view, cx| view.mouse_move(event, cx));
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase.bubble() {
                        released.update(cx, |view, cx| view.mouse_up(event, cx));
                    }
                });
            },
        )
        .absolute()
        .size_full()
    }

    /// Brings the engine up to date with what the user sees. Runs before each drawing.
    pub(super) fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.unseen = 0;
        // Only here, so that tabs behind others do not start an engine.
        if !self.is_open && self.target.is_some() {
            self.model.update(cx, WebModel::wake);
        }
        let is_dark = cx.strata().palette().appearance == Appearance::Dark;
        let area = self.place.get().size;
        let model = self.model.read(cx);
        let is_on = matches!(model.running, Running::On(_));
        if !is_on || area.width < px(1.0) || area.height < px(1.0) {
            return;
        }
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "it is at least 0, and no screen is that large"
        )]
        let side = |length: Pixels| (f64::from(f32::from(length)) / self.zoom).round() as u32;
        let view = Viewport {
            width: side(area.width),
            height: side(area.height),
            scale: f64::from(window.scale_factor()) * self.zoom,
            rate: model.rate,
        };
        if self.is_open {
            if self.view != Some(view) {
                self.send(Order::Look(view), cx);
            }
            if self.is_dark != is_dark {
                self.send(Order::Dark(is_dark), cx);
            }
            if !std::mem::replace(&mut self.is_shown, true) {
                self.send(Order::Show(true), cx);
            }
        } else {
            let Some(target) = self.target.clone().filter(|_| self.trouble.is_none()) else {
                return;
            };
            (self.is_open, self.is_shown, self.is_busy) = (true, true, true);
            let order = Order::Open {
                session: self.session,
                view,
                dark: is_dark,
            };
            self.send(order, cx);
            self.send(Order::Visit(target), cx);
        }
        (self.view, self.is_dark) = (Some(view), is_dark);
        let has_keys = self.focus.is_focused(window) && window.is_window_active();
        if std::mem::replace(&mut self.has_keys, has_keys) != has_keys {
            self.send(Order::Focus(has_keys), cx);
        }
    }
}
