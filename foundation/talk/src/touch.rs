//! [`Touch`]: what the hand of a guest does on a slide (TLK-09).
//!
//! A guest never draws. They only tell what the hand does, and the host draws with it, on the
//! slide that the audience sees. What comes of it is told to all guests as a
//! [`Change`](crate::Change).

use serde::{Deserialize, Serialize};

use crate::guest_name::one_line;
use crate::{Figure, Place, Thickness, Tint};

/// Where a hand went since the last time, at most [`Path::MOST`] places.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<Place>", into = "Vec<Place>")]
pub struct Path(Vec<Place>);

impl Path {
    /// More than a quick mouse tells in a moment. The eraser looks at all marks for each.
    pub const MOST: usize = 64;

    /// One place.
    #[must_use]
    pub fn to(place: Place) -> Self {
        Self(vec![place])
    }

    /// Goes on with another part. `false` if it would be too long, and nothing has changed.
    pub fn go_on(&mut self, other: &Self) -> bool {
        let fits = self.0.len() + other.0.len() <= Self::MOST;
        if fits {
            self.0.extend_from_slice(&other.0);
        }
        fits
    }

    /// In their order.
    #[must_use]
    pub fn places(&self) -> &[Place] {
        &self.0
    }
}

impl TryFrom<Vec<Place>> for Path {
    type Error = &'static str;

    fn try_from(places: Vec<Place>) -> Result<Self, Self::Error> {
        if places.len() > Self::MOST {
            return Err("a hand is not that quick");
        }
        Ok(Self(places))
    }
}

impl From<Path> for Vec<Place> {
    fn from(path: Path) -> Self {
        path.0
    }
}

/// What a guest writes on a slide: one line with 1 to 200 letters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Written(String);

impl Written {
    /// In letters.
    pub const LONGEST: usize = 200;

    /// Reads what was typed. `None` if nothing is left, or too much.
    #[must_use]
    pub fn parse(typed: &str) -> Option<Self> {
        one_line(typed, Self::LONGEST).ok().map(Self)
    }

    /// The words.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Written {
    type Error = &'static str;

    fn try_from(typed: String) -> Result<Self, Self::Error> {
        Self::parse(&typed).ok_or("these are no words for a slide")
    }
}

impl From<Written> for String {
    fn from(words: Written) -> Self {
        words.0
    }
}

/// What a pulling hand holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Brush {
    /// Draws by hand.
    Pen {
        /// In this colour.
        tint: Tint,
        /// This thick.
        thickness: Thickness,
    },
    /// Draws from where it began to where it is.
    Shape {
        /// This one.
        figure: Figure,
        /// In this colour.
        tint: Tint,
        /// This thick.
        thickness: Thickness,
    },
    /// Takes away what it touches.
    Eraser,
}

/// What the hand of a guest does on the slide that they see.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Touch {
    /// The laser is there, or on no place any more.
    Point(Option<Place>),
    /// The hand goes down.
    Press {
        /// With this.
        brush: Brush,
        /// Here.
        at: Place,
    },
    /// It goes on while it is down.
    Pull {
        /// Over these places.
        to: Path,
        /// Whether a shape is as even as can be: a square, a circle, or a level line.
        even: bool,
    },
    /// It goes up.
    Lift,
    /// Words are written, or changed.
    Write {
        /// The upper left corner.
        at: Place,
        /// `None` takes away those that were there.
        words: Option<Written>,
        /// Their colour.
        tint: Tint,
        /// How large they are.
        thickness: Thickness,
        /// How long they are where the guest is, which is nearly the same everywhere.
        length: u32,
        /// They take the place of the words that begin there.
        instead: Option<Place>,
    },
    /// Takes back the last step on the slide, whoever did it.
    Undo,
    /// Does it again.
    Redo,
    /// Takes away everything on the slide.
    Clear,
    /// The same on all slides.
    ClearAll,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_writes_and_reads_the_same() {
        let text =
            r#"{"press":{"brush":{"pen":{"tint":"blue","thickness":"thick"}},"at":[1250,-3]}}"#;
        let touch: Touch = serde_json::from_str(text).unwrap();
        let brush = Brush::Pen {
            tint: Tint::Blue,
            thickness: Thickness::Thick,
        };
        let at = Place(1250, -3);
        assert_eq!(touch, Touch::Press { brush, at });
        assert_eq!(serde_json::to_string(&touch).unwrap(), text);
        for (touch, text) in [
            (Touch::Undo, r#""undo""#),
            (Touch::Point(None), r#"{"point":null}"#),
            (Touch::Point(Some(at)), r#"{"point":[1250,-3]}"#),
        ] {
            assert_eq!(serde_json::to_string(&touch).unwrap(), text);
        }
    }

    #[test]
    fn a_guest_cannot_send_too_much_at_once() {
        let many = serde_json::to_string(&vec![Place(0, 0); 65]).unwrap();
        assert!(serde_json::from_str::<Path>(&many).is_err());
        let mut path = Path::to(Place(0, 0));
        assert!((0..63).all(|_| path.go_on(&Path::to(Place(1, 1)))));
        assert!(!path.go_on(&Path::to(Place(1, 1))) && path.places().len() == 64);
        assert_eq!(Written::parse(" \n"), None);
        assert_eq!(Written::parse(&"a".repeat(201)), None);
        assert_eq!(Written::parse("one\ntwo").unwrap().as_str(), "one two");
    }
}
