//! Turns what is drawn in a presentation into what guests are told of it, and back (TLK-09).
//!
//! The `preview` slice draws, and the `guests` slice carries it. Neither knows the other, and
//! each has types of its own: those that are sent count in hundredths of a point.

use onyx_guests::Dots;
use onyx_guests::talk::{self, Place, Thickness, Tint};
use onyx_preview::{Hue, Mark, Pen, Shape, Spot, Width};
use onyx_preview_ui::Lasers;

pub(crate) use self::touches::{sent_touch, told_touch};

mod touches;

/// Longer words would not fit into a message. No slide has room for them either.
const LONGEST: usize = 1000;

#[expect(
    clippy::cast_possible_truncation,
    reason = "what is too large becomes the largest number, which is beside any slide"
)]
fn hundredths(points: f32) -> i32 {
    (points * 100.0).round() as i32
}

fn length(points: f32) -> u32 {
    u32::try_from(hundredths(points)).unwrap_or(0)
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a slide of ten meters is still exact to a hundredth"
)]
fn points(hundredths: i32) -> f32 {
    hundredths as f32 / 100.0
}

fn extent(hundredths: u32) -> f32 {
    points(i32::try_from(hundredths).unwrap_or(i32::MAX))
}

fn place(spot: Spot) -> Place {
    Place(hundredths(spot.x), hundredths(spot.y))
}

fn spot(place: Place) -> Spot {
    Spot {
        x: points(place.0),
        y: points(place.1),
    }
}

const fn tint(hue: Hue) -> Tint {
    match hue {
        Hue::Red => Tint::Red,
        Hue::Yellow => Tint::Yellow,
        Hue::Green => Tint::Green,
        Hue::Blue => Tint::Blue,
        Hue::Black => Tint::Black,
        Hue::White => Tint::White,
    }
}

const fn hue(tint: Tint) -> Hue {
    match tint {
        Tint::Red => Hue::Red,
        Tint::Yellow => Hue::Yellow,
        Tint::Green => Hue::Green,
        Tint::Blue => Hue::Blue,
        Tint::Black => Hue::Black,
        Tint::White => Hue::White,
    }
}

const fn thickness(width: Width) -> Thickness {
    match width {
        Width::Thin => Thickness::Thin,
        Width::Medium => Thickness::Medium,
        Width::Thick => Thickness::Thick,
    }
}

const fn width(thickness: Thickness) -> Width {
    match thickness {
        Thickness::Thin => Width::Thin,
        Thickness::Medium => Width::Medium,
        Thickness::Thick => Width::Thick,
    }
}

const fn figure(shape: Shape) -> talk::Figure {
    match shape {
        Shape::Line => talk::Figure::Line,
        Shape::Arrow => talk::Figure::Arrow,
        Shape::Rectangle => talk::Figure::Rectangle,
        Shape::Ellipse => talk::Figure::Ellipse,
    }
}

const fn shape(figure: talk::Figure) -> Shape {
    match figure {
        talk::Figure::Line => Shape::Line,
        talk::Figure::Arrow => Shape::Arrow,
        talk::Figure::Rectangle => Shape::Rectangle,
        talk::Figure::Ellipse => Shape::Ellipse,
    }
}

/// A mark as guests are told of it.
pub(crate) fn sent_mark(mark: &Mark) -> talk::Mark {
    match mark {
        Mark::Stroke { points, pen } => talk::Mark::Stroke {
            points: points.iter().copied().map(place).collect(),
            tint: tint(pen.hue),
            width: length(pen.width),
        },
        Mark::Shape {
            shape,
            from,
            to,
            pen,
        } => talk::Mark::Shape {
            figure: figure(*shape),
            from: place(*from),
            to: place(*to),
            tint: tint(pen.hue),
            width: length(pen.width),
        },
        Mark::Text {
            at,
            words,
            hue,
            height,
            length: long,
        } => talk::Mark::Text {
            at: place(*at),
            words: words.chars().take(LONGEST).collect(),
            tint: tint(*hue),
            height: length(*height),
            length: length(*long),
        },
    }
}

/// A mark that a guest was told of.
pub(crate) fn told_mark(mark: &talk::Mark) -> Mark {
    let pen = |tint, width| Pen {
        hue: hue(tint),
        width: extent(width),
    };
    match mark {
        talk::Mark::Stroke {
            points,
            tint,
            width,
        } => Mark::Stroke {
            points: points.iter().copied().map(spot).collect(),
            pen: pen(*tint, *width),
        },
        talk::Mark::Shape {
            figure,
            from,
            to,
            tint,
            width,
        } => Mark::Shape {
            shape: shape(*figure),
            from: spot(*from),
            to: spot(*to),
            pen: pen(*tint, *width),
        },
        talk::Mark::Text {
            at,
            words,
            tint,
            height,
            length,
        } => Mark::Text {
            at: spot(*at),
            words: words.clone(),
            hue: hue(*tint),
            height: extent(*height),
            length: extent(*length),
        },
    }
}

/// Where the lasers point, as guests are told.
pub(crate) fn sent_lasers(lasers: Lasers) -> Dots {
    Dots {
        slide: u32::try_from(lasers.slide).unwrap_or(u32::MAX),
        speaker: lasers.speaker.map(place),
        guest: lasers.guest.map(place),
    }
}

/// The same, as a guest was told.
pub(crate) fn told_lasers(dots: Dots) -> Lasers {
    Lasers {
        slide: usize::try_from(dots.slide).unwrap_or(usize::MAX),
        speaker: dots.speaker.map(spot),
        guest: dots.guest.map(spot),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_come_back_as_they_were() {
        let (at, pen) = (
            Spot { x: 12.34, y: 0.0 },
            Pen {
                hue: Hue::Green,
                width: 3.24,
            },
        );
        let points = vec![at, Spot { x: 960.0, y: 1.01 }];
        let (from, to) = (at, points[1]);
        let text = Mark::Text {
            at,
            words: "Größe".into(),
            hue: Hue::White,
            height: 32.4,
            length: 80.0,
        };
        let shapes = Shape::ALL.map(|shape| Mark::Shape {
            shape,
            from,
            to,
            pen,
        });
        let stroke = Mark::Stroke { points, pen };
        for mark in shapes.into_iter().chain([text, stroke]) {
            assert_eq!(told_mark(&sent_mark(&mark)), mark);
        }
        for hue_ in Hue::ALL {
            assert_eq!(hue(tint(hue_)), hue_);
        }
    }

    #[test]
    fn numbers_that_make_no_sense_do_no_harm() {
        assert_eq!(hundredths(f32::NAN), 0);
        assert_eq!(length(-1.0), 0);
        assert!(points(hundredths(f32::INFINITY)).is_finite() && extent(u32::MAX).is_finite());
    }
}
