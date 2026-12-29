//! [`Mark`] and [`Change`]: what is drawn on the slides, as all guests get to see it (TLK-09).
//!
//! All lengths are whole numbers, hundredths of a point. They are short to write, and none of
//! them can be infinite.

use serde::{Deserialize, Serialize};

/// A place on a slide: to the right and down from its upper left corner. It may be beside the
/// slide, since only the host knows how large that is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place(pub i32, pub i32);

/// The colours to draw with. One that a newer Onyx has is shown as red.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs, reason = "the names are the documentation")]
pub enum Tint {
    Yellow,
    Green,
    Blue,
    Black,
    White,
    #[serde(other)]
    Red,
}

/// How thick lines are, and how large words are. The host knows what that is on a slide.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs, reason = "the names are the documentation")]
pub enum Thickness {
    Thin,
    Thick,
    #[serde(other)]
    Medium,
}

/// What is drawn from one place to another. One that a newer Onyx has is shown as a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs, reason = "the names are the documentation")]
pub enum Figure {
    Arrow,
    Rectangle,
    Ellipse,
    #[serde(other)]
    Line,
}

/// One thing on a slide.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum Mark {
    /// A line by hand.
    Stroke {
        /// Where the hand was.
        points: Vec<Place>,
        /// Its colour.
        tint: Tint,
        /// How thick it is.
        width: u32,
    },
    /// Drawn with one pull.
    Shape {
        /// Which one.
        figure: Figure,
        /// Where the pull began.
        from: Place,
        /// Where it has ended.
        to: Place,
        /// Its colour.
        tint: Tint,
        /// How thick its line is.
        width: u32,
    },
    /// One line of words.
    Text {
        /// The upper left corner.
        at: Place,
        /// What it says.
        words: String,
        /// Its colour.
        tint: Tint,
        /// How high a letter is.
        height: u32,
        /// How long the words are.
        length: u32,
    },
}

/// How what is drawn becomes something else. Marks are counted from the lowest one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    /// Nothing is drawn on any slide. All that there is follows after it.
    Blank,
    /// Some marks take the place of others.
    Marks {
        /// Counted from 0.
        slide: u32,
        /// The first one that changes.
        at: u32,
        /// So many are taken away from there.
        gone: u32,
        /// These come instead.
        marks: Vec<Mark>,
    },
    /// A line by hand goes on.
    Grow {
        /// Counted from 0.
        slide: u32,
        /// Which mark it is.
        at: u32,
        /// Where the hand went.
        points: Vec<Place>,
    },
    /// Where the lasers point now.
    Dots {
        /// Counted from 0.
        slide: u32,
        /// That of the speaker.
        speaker: Option<Place>,
        /// That of the guest who has control.
        guest: Option<Place>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_reads_the_same() {
        let at = Place(1250, -3);
        let change = Change::Marks {
            slide: 2,
            at: 0,
            gone: 1,
            marks: vec![Mark::Stroke {
                points: vec![at],
                tint: Tint::Red,
                width: 324,
            }],
        };
        let text = r#"{"marks":{"slide":2,"at":0,"gone":1,"marks":[{"t":"stroke","points":[[1250,-3]],"tint":"red","width":324}]}}"#;
        assert_eq!(serde_json::to_string(&change).unwrap(), text);
    }

    #[test]
    fn what_a_newer_onyx_has_is_still_drawn() {
        let text =
            r#"{"t":"shape","figure":"star","from":[0,0],"to":[1,1],"tint":"pink","width":1}"#;
        let Mark::Shape { figure, tint, .. } = serde_json::from_str(text).unwrap() else {
            unreachable!("it is a shape");
        };
        assert_eq!((figure, tint), (Figure::Line, Tint::Red));
    }
}
