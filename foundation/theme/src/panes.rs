//! [`Panes`]: how the parts of the window lie beside each other.

use std::fmt;
use std::str::FromStr;

/// What is between the panes, and around them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Panes {
    /// Each is a card of its own, with round corners and a gap around it.
    #[default]
    Cards,
    /// They fill the window to its edges, with a thin line between them.
    Joined,
}

impl Panes {
    /// Every way.
    pub const ALL: [Self; 2] = [Self::Cards, Self::Joined];

    /// The name shown to people.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Cards => "Cards",
            Self::Joined => "Edge to edge",
        }
    }
}

/// The word used in settings files.
impl fmt::Display for Panes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Cards => "cards",
            Self::Joined => "joined",
        })
    }
}

/// The text names no way to lay out panes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("not a layout of panes")]
pub struct PanesError;

impl FromStr for Panes {
    type Err = PanesError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut all = Self::ALL.into_iter();
        all.find(|panes| panes.to_string() == text)
            .ok_or(PanesError)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_survives_a_round_trip() {
        for panes in Panes::ALL {
            assert_eq!(panes.to_string().parse(), Ok(panes));
        }
        assert_eq!("tiles".parse::<Panes>(), Err(PanesError));
    }
}
