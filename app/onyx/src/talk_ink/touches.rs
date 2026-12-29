//! What the hand of a guest does, on its way to the speaker's computer and there.

use onyx_guests::talk::{self, Path, Written};
use onyx_preview::Form;
use onyx_preview_ui::{Brush, Touch};

use super::{extent, figure, hue, length, place, shape, spot, thickness, tint, width};

/// What the hand of a guest does, for the speaker's computer. `None` for words that nobody
/// would read to their end.
pub(crate) fn sent_touch(touch: &Touch) -> Option<talk::Touch> {
    Some(match touch {
        Touch::Point(at) => talk::Touch::Point(at.map(place)),
        Touch::Press(brush, at) => talk::Touch::Press {
            brush: match *brush {
                Brush::Pen(hue, width) => talk::Brush::Pen {
                    tint: tint(hue),
                    thickness: thickness(width),
                },
                Brush::Shape(shape, hue, width) => talk::Brush::Shape {
                    figure: figure(shape),
                    tint: tint(hue),
                    thickness: thickness(width),
                },
                Brush::Eraser => talk::Brush::Eraser,
            },
            at: place(*at),
        },
        Touch::Pull(to, form) => talk::Touch::Pull {
            to: Path::try_from(to.iter().copied().map(place).collect::<Vec<_>>()).ok()?,
            even: *form == Form::Even,
        },
        Touch::Lift => talk::Touch::Lift,
        Touch::Write {
            at,
            words,
            hue,
            width,
            length: long,
            instead,
        } => talk::Touch::Write {
            at: place(*at),
            words: match words.trim() {
                "" => None,
                words => {
                    let words: String = words.chars().take(Written::LONGEST).collect();
                    Some(Written::parse(&words)?)
                }
            },
            tint: tint(*hue),
            thickness: thickness(*width),
            length: length(*long),
            instead: instead.map(place),
        },
        Touch::Undo => talk::Touch::Undo,
        Touch::Redo => talk::Touch::Redo,
        Touch::Clear => talk::Touch::Clear,
        Touch::ClearAll => talk::Touch::ClearAll,
    })
}

/// What the hand of a guest does, as the speaker's computer was told.
pub(crate) fn told_touch(touch: &talk::Touch) -> Touch {
    match touch {
        talk::Touch::Point(at) => Touch::Point(at.map(spot)),
        talk::Touch::Press { brush, at } => {
            let brush = match *brush {
                talk::Brush::Pen { tint, thickness } => Brush::Pen(hue(tint), width(thickness)),
                talk::Brush::Shape {
                    figure,
                    tint,
                    thickness,
                } => Brush::Shape(shape(figure), hue(tint), width(thickness)),
                talk::Brush::Eraser => Brush::Eraser,
            };
            Touch::Press(brush, spot(*at))
        }
        talk::Touch::Pull { to, even } => {
            let form = if *even { Form::Even } else { Form::Free };
            Touch::Pull(to.places().iter().copied().map(spot).collect(), form)
        }
        talk::Touch::Lift => Touch::Lift,
        talk::Touch::Write {
            at,
            words,
            tint,
            thickness,
            length,
            instead,
        } => Touch::Write {
            at: spot(*at),
            words: words.as_ref().map_or("", Written::as_str).to_owned(),
            hue: hue(*tint),
            width: width(*thickness),
            length: extent(*length),
            instead: instead.map(spot),
        },
        talk::Touch::Undo => Touch::Undo,
        talk::Touch::Redo => Touch::Redo,
        talk::Touch::Clear => Touch::Clear,
        talk::Touch::ClearAll => Touch::ClearAll,
    }
}

#[cfg(test)]
mod tests {
    use onyx_preview::{Hue, Shape, Spot, Width};

    use super::*;

    #[test]
    fn touches_come_there_as_they_were_done() {
        let at = Spot { x: 12.34, y: 5.0 };
        let write = |words: &str| Touch::Write {
            at,
            words: words.into(),
            hue: Hue::Blue,
            width: Width::Thick,
            length: 44.0,
            instead: Some(at),
        };
        for touch in [
            Touch::Point(Some(at)),
            Touch::Point(None),
            Touch::Press(Brush::Pen(Hue::Red, Width::Thin), at),
            Touch::Press(Brush::Shape(Shape::Ellipse, Hue::Red, Width::Medium), at),
            Touch::Press(Brush::Eraser, at),
            Touch::Pull(vec![at, at], Form::Even),
            Touch::Lift,
            write("Hello"),
            write(""),
            Touch::Undo,
            Touch::Redo,
            Touch::Clear,
            Touch::ClearAll,
        ] {
            assert_eq!(told_touch(&sent_touch(&touch).unwrap()), touch);
        }
        assert!(sent_touch(&write(&"a".repeat(999))).is_some(), "it is cut");
    }
}
