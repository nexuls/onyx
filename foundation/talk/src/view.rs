//! [`View`] and [`Shown`]: what the audience sees.

use serde::{Deserialize, Serialize};

/// What is on the screen of the audience.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scene {
    /// The slide.
    Slide,
    /// Nothing, for dark rooms.
    Black,
    /// Nothing, for bright ones.
    White,
}

/// A slide that there is, and whether it can be seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Raw")]
pub struct View {
    deck: u32,
    slide: u32,
    count: u32,
    scene: Scene,
}

#[derive(Deserialize)]
struct Raw {
    deck: u32,
    slide: u32,
    count: u32,
    scene: Scene,
}

impl View {
    /// `None` if there is no such slide. `deck` tells the states of a file apart that is
    /// changed during the talk.
    #[must_use]
    pub const fn new(deck: u32, slide: u32, count: u32, scene: Scene) -> Option<Self> {
        if slide >= count {
            return None;
        }
        Some(Self {
            deck,
            slide,
            count,
            scene,
        })
    }

    /// Which state of the file this is.
    #[must_use]
    pub const fn deck(self) -> u32 {
        self.deck
    }

    /// Counted from 0.
    #[must_use]
    pub const fn slide(self) -> u32 {
        self.slide
    }

    /// How many slides there are, at least one.
    #[must_use]
    pub const fn count(self) -> u32 {
        self.count
    }

    /// Whether the slide can be seen.
    #[must_use]
    pub const fn scene(self) -> Scene {
        self.scene
    }
}

impl TryFrom<Raw> for View {
    type Error = &'static str;

    fn try_from(raw: Raw) -> Result<Self, Self::Error> {
        Self::new(raw.deck, raw.slide, raw.count, raw.scene).ok_or("there is no such slide")
    }
}

/// A view that the audience has got to see. Each has a number, also when the same slide comes
/// again, so that a guest can say what they had before their eyes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shown {
    /// Grows with every change.
    pub number: u32,
    /// What it was.
    pub view: View,
}
