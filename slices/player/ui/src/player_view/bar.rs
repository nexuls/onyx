//! The bar that shows how far the film is, cut into its chapters (PLY-03). It is clicked and
//! dragged, and shows which time and which picture is below the pointer.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Bounds, Context, CursorStyle, Entity, MouseButton, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, Role, SharedString, Window, black, canvas, div, fill, point, px, relative, size,
    white,
};
use onyx_player::Film;
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::PlayerView;
use super::controls::Held;
use crate::time::{clock, is_long};

/// Easy to hit, also above and below the line.
const HEIGHT: Pixels = px(18.0);
const THIN: Pixels = px(3.0);
/// While the pointer is on it.
const THICK: Pixels = px(5.0);
/// Between two chapters.
const GAP: Pixels = px(2.0);
const KNOB: Pixels = px(12.0);

impl PlayerView {
    pub(super) fn bar(&self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let film = self.player().map(|player| player.film().clone());
        let played = self.part_played();
        let is_active = self.is_bar_held() || self.controls.pointed.is_some();
        let accent = cx.strata().palette().accent.hsla();
        let starts = film.as_deref().map_or_else(Vec::new, chapter_starts);
        let (pointed, this) = (self.controls.pointed, cx.entity());
        let line = canvas(
            {
                let this = this.clone();
                move |bounds, _, cx| this.update(cx, |view, _| view.controls.bar = bounds)
            },
            move |bounds, (), window, _| {
                let thickness = if is_active { THICK } else { THIN };
                for (from, to) in parts(&starts) {
                    let mut piece = |from: f32, to: f32, colour| {
                        if to > from {
                            window.paint_quad(fill(within(bounds, from, to, thickness), colour));
                        }
                    };
                    piece(from, to, white().opacity(0.3));
                    // As far as a click would lead.
                    piece(
                        from,
                        to.min(pointed.unwrap_or_default()),
                        white().opacity(0.35),
                    );
                    piece(from, to.min(played), accent);
                }
                if is_active {
                    let middle = point(
                        bounds.left() + bounds.size.width * played,
                        bounds.center().y,
                    );
                    let knob = Bounds::centered_at(middle, size(KNOB, KNOB));
                    window.paint_quad(fill(knob, accent).corner_radii(KNOB / 2.0));
                }
            },
        );
        div()
            .id("film-bar")
            .role(Role::Slider)
            .aria_label("Place in the film")
            .aria_numeric_value(f64::from(played * 100.0).round())
            .aria_min_numeric_value(0.0)
            .aria_max_numeric_value(100.0)
            .test_support()
            .relative()
            .w_full()
            .h(HEIGHT)
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|view, event: &gpui_kit::MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    view.focus(window, cx);
                    view.controls.held = Some(Held::Bar);
                    view.drag_to(event.position, cx);
                }),
            )
            .on_hover(cx.listener(|view, is_over: &bool, _, cx| {
                if !is_over && !view.is_bar_held() {
                    view.controls.pointed = None;
                    cx.notify();
                }
            }))
            .on_mouse_move(cx.listener(|view, event: &MouseMoveEvent, _, cx| {
                let part = part_at(view.controls.bar, event.position);
                view.controls.pointed = Some(part);
                view.want_small(part, cx);
                cx.notify();
            }))
            .child(line.size_full())
            .children(self.is_bar_held().then(|| follow(&this)))
            .children(self.hint(cx))
    }

    fn is_bar_held(&self) -> bool {
        self.controls.held == Some(Held::Bar)
    }

    /// How much was played, from 0 to 1.
    fn part_played(&self) -> f32 {
        let part = self.player().and_then(|player| {
            let all = player.film().duration?;
            Some(player.place().div_duration_f32(all))
        });
        part.unwrap_or_default().clamp(0.0, 1.0)
    }

    /// The film follows the hand, so nobody has to guess what is there.
    fn drag_to(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let part = part_at(self.controls.bar, at);
        self.controls.pointed = Some(part);
        self.want_small(part, cx);
        self.go_to_part(part.into(), cx);
    }

    fn let_go(&mut self, cx: &mut Context<Self>) {
        (self.controls.held, self.controls.pointed) = (None, None);
        cx.notify();
    }

    /// The time below the pointer, and the chapter there.
    fn hint(&self, _: &Context<Self>) -> Option<AnyElement> {
        /// Wide enough for most names of chapters.
        const WIDTH: Pixels = px(192.0);
        let part = self.controls.pointed?;
        let film = self.player()?.film();
        let all = film.duration?;
        let place = all.mul_f32(part);
        let time = SharedString::from(clock(place, is_long(all)));
        let chapter = film.chapter_at(place).and_then(|it| it.title.clone());
        // It stays inside of the film also at both ends.
        let width = self.controls.bar.size.width;
        let left = (width * part - WIDTH / 2.0).min(width - WIDTH).max(px(0.0));
        let bubble = div()
            .id("time-hint")
            .role(Role::Status)
            .aria_label(time.clone())
            .test_support()
            .px(space::SMALL)
            .py(px(3.0))
            .rounded(px(6.0))
            .bg(black().opacity(0.92))
            .text_size(text::SMALL)
            .text_center()
            .max_w_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(2.0))
            .children(self.small_picture(part))
            .children(chapter.map(|it| div().max_w_full().truncate().child(it)))
            .child(time);
        let hint = div()
            .absolute()
            .bottom(HEIGHT + px(2.0))
            .left(left)
            .w(WIDTH)
            .max_w(relative(1.0))
            .flex()
            .justify_center()
            .child(bubble);
        Some(hint.into_any_element())
    }
}

/// Hears the mouse also outside of the bar, until it is let go.
fn follow(view: &Entity<PlayerView>) -> impl IntoElement + use<> {
    let view = view.clone();
    canvas(
        |_, _, _| (),
        move |_, (), window, _| {
            let moved = view.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase.bubble() {
                    moved.update(cx, |view, cx| view.drag_to(event.position, cx));
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase.bubble() {
                    view.update(cx, PlayerView::let_go);
                }
            });
        },
    )
    .absolute()
}

pub(super) fn part_at(bar: Bounds<Pixels>, at: Point<Pixels>) -> f32 {
    if bar.size.width <= px(0.0) {
        return 0.0;
    }
    ((at.x - bar.left()) / bar.size.width).clamp(0.0, 1.0)
}

/// Where chapters begin, as parts of the whole.
fn chapter_starts(film: &Film) -> Vec<f32> {
    let Some(all) = film.duration else {
        return Vec::new();
    };
    let starts = film
        .chapters
        .iter()
        .map(|it| it.start.div_duration_f32(all));
    starts.collect()
}

/// The pieces between them, from the beginning to the end.
fn parts(starts: &[f32]) -> impl Iterator<Item = (f32, f32)> {
    let inner = starts.iter().copied().filter(|start| *start > 0.0);
    let from = std::iter::once(0.0).chain(inner.clone());
    from.zip(inner.chain([1.0]))
}

/// The box of a piece, a little shorter than it is, so that chapters stand apart.
fn within(bounds: Bounds<Pixels>, from: f32, to: f32, thickness: Pixels) -> Bounds<Pixels> {
    let left = bounds.left() + bounds.size.width * from;
    let gap = if from > 0.0 { GAP } else { px(0.0) };
    let width = (bounds.size.width * (to - from) - gap).max(px(0.0));
    let top = bounds.center().y - thickness / 2.0;
    Bounds::new(point(left + gap, top), size(width, thickness))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chapters_cut_the_bar_into_pieces() {
        let pieces = |starts: &[f32]| parts(starts).collect::<Vec<_>>();
        assert_eq!(pieces(&[]), [(0.0, 1.0)]);
        assert_eq!(pieces(&[0.0, 0.25]), [(0.0, 0.25), (0.25, 1.0)]);
        assert_eq!(pieces(&[0.5]), [(0.0, 0.5), (0.5, 1.0)]);
    }

    #[test]
    fn outside_of_the_bar_are_its_ends() {
        let bar = Bounds::new(point(px(10.0), px(0.0)), size(px(200.0), px(10.0)));
        let at = |x| part_at(bar, point(px(x), px(99.0)));
        assert_eq!((at(0.0), at(60.0), at(900.0)), (0.0, 0.25, 1.0));
        assert_eq!(part_at(Bounds::default(), point(px(3.0), px(3.0))), 0.0);
    }
}
