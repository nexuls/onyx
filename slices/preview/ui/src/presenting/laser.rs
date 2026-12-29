//! The laser: a small red dot in place of the pointer, with a tail that fades.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    BoxShadow, FillOptions, FillRule, Hsla, PathBuilder, PathStyle, Pixels, Point, Role, canvas,
    div, hsla, point, px,
};
use onyx_preview::Spot;

/// How long the tail takes to go away.
const LASTS: Duration = Duration::from_millis(380);
/// The dot across, as a part of the height of the slide. Seen from the last row, and it does
/// not cover a word.
const SIDE: f32 = 0.011;
/// The tail is painted so often, each time a bit shorter, which lets it fade to its end.
const LAYERS: u8 = 6;

/// Where the dot was in the last moments, the oldest first.
#[derive(Default)]
pub(super) struct Trail(VecDeque<(Spot, Instant)>);

impl Trail {
    pub(super) fn push(&mut self, spot: Spot, now: Instant) {
        let is_old = |(_, then): &(Spot, Instant)| now.duration_since(*then) > LASTS;
        while self.0.front().is_some_and(is_old) {
            self.0.pop_front();
        }
        self.0.push_back((spot, now));
    }

    /// The places with what is left of each, from 0 to 1. Empty when the dot rests.
    pub(super) fn left(&self, now: Instant) -> Vec<(Spot, f32)> {
        let left = |(spot, then): &(Spot, Instant)| {
            let age = now.duration_since(*then).as_secs_f32() / LASTS.as_secs_f32();
            (age < 1.0).then_some((*spot, 1.0 - age))
        };
        let left: Vec<_> = self.0.iter().filter_map(left).collect();
        if left.len() > 1 { left } else { Vec::new() }
    }
}

fn red() -> Hsla {
    hsla(0.99, 1.0, 0.55, 1.0)
}

/// How large the dot is on a slide of this height.
fn side(height: Pixels) -> Pixels {
    (height * SIDE).max(px(6.0))
}

/// Named after whose it is.
pub(super) fn dot(name: &'static str, at: Spot, scale: f32, height: Pixels) -> impl IntoElement {
    let side = side(height);
    div()
        .id(name)
        .role(Role::Image)
        .aria_label(name)
        .test_support()
        .absolute()
        .left(px(at.x * scale) - side / 2.0)
        .top(px(at.y * scale) - side / 2.0)
        .size(side)
        .rounded_full()
        .bg(red())
        .shadow(vec![BoxShadow {
            color: red().opacity(0.55),
            offset: point(px(0.0), px(0.0)),
            blur_radius: side,
            spread_radius: side / 8.0,
            inset: false,
        }])
}

pub(super) fn tail(left: Vec<(Spot, f32)>, scale: f32, height: Pixels) -> impl IntoElement {
    let half = side(height) / 2.0;
    canvas(
        |_, _, _| (),
        move |slide, (), window, _| {
            let places: Vec<_> = smooth(&left)
                .into_iter()
                .map(|(spot, left)| {
                    let at = slide.origin + point(px(spot.x * scale), px(spot.y * scale));
                    (at, left)
                })
                .collect();
            for layer in 0..LAYERS {
                let from = f32::from(layer) / f32::from(LAYERS);
                let first = places.partition_point(|(_, left)| *left < from);
                if let Some(path) = ribbon(&places[first..], half) {
                    window.paint_path(path, red().opacity(0.2));
                }
            }
        },
    )
    .absolute()
    .size_full()
}

/// Cuts the corners, which the pointer has where it reports only a few places.
fn smooth(places: &[(Spot, f32)]) -> Vec<(Spot, f32)> {
    let mut all = Vec::with_capacity(places.len() * 2);
    all.extend(places.first());
    for ends in places.windows(2) {
        let [(a, old), (b, new)] = [ends[0], ends[1]];
        all.extend([0.25, 0.75].map(|part: f32| {
            let mix = |a: f32, b: f32| part.mul_add(b - a, a);
            let spot = Spot {
                x: mix(a.x, b.x),
                y: mix(a.y, b.y),
            };
            (spot, mix(old, new))
        }));
    }
    all.extend(places.last());
    all
}

/// An area along the places. It is as wide as the dot where that is, and ends in a point.
fn ribbon(places: &[(Point<Pixels>, f32)], half: Pixels) -> Option<gpui_kit::Path> {
    let (mut there, mut back) = (Vec::new(), Vec::new());
    for ends in places.windows(2) {
        let ((from, _), (to, left)) = (ends[0], ends[1]);
        let way = to - from;
        let length = f32::from(way.x).hypot(f32::from(way.y));
        if length > 0.01 {
            let aside = point(-way.y, way.x) * (f32::from(half) * left / length);
            there.push(to + aside);
            back.push(to - aside);
        }
    }
    let &(start, _) = places.first()?;
    if there.is_empty() {
        return None;
    }
    // Where it crosses itself, there is no hole.
    let fill = FillOptions {
        fill_rule: FillRule::NonZero,
    };
    let mut path = PathBuilder::fill().with_style(PathStyle::Fill(fill));
    path.move_to(start);
    for place in there.into_iter().chain(back.into_iter().rev()) {
        path.line_to(place);
    }
    path.close();
    path.build().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tail_goes_away_when_the_dot_rests() {
        let start = Instant::now();
        let mut trail = Trail::default();
        for step in 0..4_u8 {
            let spot = Spot {
                x: f32::from(step),
                y: 0.0,
            };
            trail.push(spot, start + LASTS / 4 * u32::from(step));
        }
        let left = trail.left(start + LASTS / 4 * 3);
        assert_eq!(left.len(), 4);
        assert!(left.windows(2).all(|it| it[0].1 < it[1].1));
        assert_eq!(trail.left(start + LASTS).len(), 3);
        // One place alone is under the dot.
        assert_eq!(trail.left(start + LASTS / 4 * 6).len(), 0);
    }
}
