//! Draws the picture where it is looked at, and hears the hand that moves it.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::Selectable as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    Bounds, Context, Corners, CursorStyle, Div, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, PinchEvent, Pixels, Role, ScrollDelta, ScrollEvent, Window, canvas, div, point,
    px, size,
};
use onyx_preview::Sight;
use onyx_ui::components::{Room, icon_button, word_button};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::PictureView;

/// One line of a wheel brings a picture this much nearer. A notch has three.
const LINE: f32 = 0.07;
/// The same for each pixel of a touchpad, with Control held.
const PIXEL: f32 = 0.005;
/// What a button does.
const STEP: f32 = 1.5;

impl Render for PictureView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The window may have moved to another screen.
        self.density = window.scale_factor();
        let cursor = match (self.sight.is_whole(), self.held) {
            (true, _) => CursorStyle::Arrow,
            (false, None) => CursorStyle::OpenHand,
            (false, Some(_)) => CursorStyle::ClosedHand,
        };
        let picture = div()
            .id("picture")
            .role(Role::Image)
            .aria_label("Picture")
            .test_support()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .cursor(cursor)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
            .on_scroll(cx.listener(Self::scroll))
            .on_pinch(cx.listener(|view, event: &PinchEvent, _, cx| {
                let there = view.seen_from_middle(event.position);
                view.look(cx, |sight, frame| {
                    sight.zoom(1.0 + event.delta, there, frame);
                });
                cx.stop_propagation();
            }))
            .child(Self::paint(cx));
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(space::SMALL)
            .child(picture)
            .child(self.bar(cx))
    }
}

impl PictureView {
    /// Draws at the place that this frame gives it, so nothing is one frame late.
    fn paint(cx: &Context<Self>) -> impl IntoElement + use<> {
        let (measured, painted) = (cx.entity(), cx.entity());
        canvas(
            move |bounds, window, cx| {
                measured.update(cx, |view, cx| {
                    if view.bounds != bounds {
                        view.bounds = bounds;
                        // The number below has been drawn already.
                        cx.on_next_frame(window, |_, _, cx| cx.notify());
                    }
                    view.sharpen(cx);
                });
            },
            move |frame, (), window, cx| {
                let view = painted.read(cx);
                let (image, place) = (view.image.clone(), view.place());
                if view.held.is_some() {
                    Self::follow(&painted, window);
                }
                if let Err(error) =
                    window.paint_image(frame, place, Corners::default(), image, 0, false)
                {
                    log::warn!("a picture could not be drawn: {error}");
                }
            },
        )
        .size_full()
    }

    /// Where the picture lies in the window.
    pub(super) fn place(&self) -> Bounds<Pixels> {
        let ((x, y), (width, height)) = self.sight.place(&self.frame());
        let ours = |length: f32| px(length / self.density);
        let middle = self.bounds.center() + point(ours(x), ours(y));
        Bounds::centered_at(middle, size(ours(width), ours(height)))
    }

    /// The hand may leave the frame while it pulls.
    fn follow(this: &gpui_kit::Entity<Self>, window: &mut Window) {
        let pulled = this.downgrade();
        let let_go = this.downgrade();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
            if phase.capture() {
                let _ = pulled.update(cx, |view, cx| view.pull(event, cx));
            }
        });
        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
            if phase.capture() {
                let _ = let_go.update(cx, |view, cx| {
                    view.held = None;
                    cx.notify();
                });
            }
        });
    }

    fn press(&mut self, event: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.click_count == 2 {
            self.held = None;
            let there = self.seen_from_middle(event.position);
            self.look(cx, |sight, frame| sight.toggle(there, frame));
        } else if !self.sight.is_whole() {
            self.held = Some(event.position);
            cx.notify();
        }
    }

    fn pull(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(before) = self.held else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            // It was let go somewhere else.
            self.held = None;
            cx.notify();
            return;
        }
        self.held = Some(event.position);
        self.move_by(event.position - before, cx);
    }

    fn move_by(&mut self, way: gpui_kit::Point<Pixels>, cx: &mut Context<Self>) {
        let density = self.density;
        let way = (f32::from(way.x) * density, f32::from(way.y) * density);
        self.look(cx, |sight, frame| sight.pull(way, frame));
    }

    /// A wheel comes nearer, and two fingers move the picture as they do in a list.
    fn scroll(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let comes_nearer = event.modifiers.control || event.modifiers.platform;
        let by = match event.delta {
            ScrollDelta::Lines(lines) => lines.y * LINE,
            ScrollDelta::Pixels(way) if comes_nearer => f32::from(way.y) * PIXEL,
            ScrollDelta::Pixels(way) => {
                self.move_by(way, cx);
                cx.stop_propagation();
                return;
            }
        };
        let there = self.seen_from_middle(event.position);
        self.look(cx, |sight, frame| sight.zoom(by.exp(), there, frame));
        cx.stop_propagation();
    }

    pub(crate) fn zoom_in(&mut self, cx: &mut Context<Self>) {
        self.look(cx, |sight, frame| sight.zoom(STEP, (0.0, 0.0), frame));
    }

    pub(crate) fn zoom_out(&mut self, cx: &mut Context<Self>) {
        self.look(cx, |sight, frame| sight.zoom(1.0 / STEP, (0.0, 0.0), frame));
    }

    /// One pixel of the picture for each of the screen.
    pub(crate) fn show_real_size(&mut self, cx: &mut Context<Self>) {
        self.look(cx, |sight, frame| sight.zoom_to(1.0, (0.0, 0.0), frame));
    }

    pub(crate) fn show_whole(&mut self, cx: &mut Context<Self>) {
        self.look(cx, |sight, _| *sight = Sight::default());
    }

    /// The size of the picture, and the buttons.
    fn bar(&self, cx: &Context<Self>) -> Div {
        let palette = cx.strata().palette();
        let frame = self.frame();
        let percent = self.sight.scale(&frame) * 100.0;
        let button = |label: &'static str, icon| {
            icon_button(label, icon, Room::Row)
                .accessibility_label(label)
                .tooltip(label)
        };
        let size = format!("{} × {}", self.original.width, self.original.height);
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .text_size(text::SMALL)
            .text_color(palette.muted.hsla())
            .child(div().flex_1().min_w_0().truncate().child(size))
            .child(
                button("Zoom out", IconName::ZoomOut)
                    .on_click(cx.listener(|view, _, _, cx| view.zoom_out(cx))),
            )
            .child(
                word_button("real-size", format!("{percent:.0}%"), Room::Row)
                    .ghost()
                    .min_w(px(48.0))
                    .accessibility_label("Show in its real size")
                    .tooltip("Show in its real size")
                    .on_click(cx.listener(|view, _, _, cx| view.show_real_size(cx))),
            )
            .child(
                button("Zoom in", IconName::ZoomIn)
                    .on_click(cx.listener(|view, _, _, cx| view.zoom_in(cx))),
            )
            .child(
                button("Fit", IconName::Maximize)
                    .selected(self.sight.is_whole())
                    .on_click(cx.listener(|view, _, _, cx| view.show_whole(cx))),
            )
    }
}
