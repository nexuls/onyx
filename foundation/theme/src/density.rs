//! [`Density`]: how tightly rows are packed.

use std::fmt;
use std::str::FromStr;

/// How tightly rows are packed. What that means in pixels is up to the design
/// system.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Density {
    /// As many rows as possible.
    Compact,
    /// A balance that suits a mouse.
    #[default]
    Regular,
    /// Large targets, for touch or tired eyes.
    Comfortable,
}

impl Density {
    /// Every density, from tight to loose.
    pub const ALL: [Self; 3] = [Self::Compact, Self::Regular, Self::Comfortable];

    /// The name shown to people.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Compact => "Compact",
            Self::Regular => "Regular",
            Self::Comfortable => "Comfortable",
        }
    }
}

/// The word used in settings files.
impl fmt::Display for Density {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Compact => "compact",
            Self::Regular => "regular",
            Self::Comfortable => "comfortable",
        })
    }
}

/// The text names no density.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("not a density")]
pub struct DensityError;

impl FromStr for Density {
    type Err = DensityError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut all = Self::ALL.into_iter();
        all.find(|density| density.to_string() == text)
            .ok_or(DensityError)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_density_survives_a_round_trip() {
        for density in Density::ALL {
            assert_eq!(density.to_string().parse(), Ok(density));
        }
        assert_eq!("Roomy".parse::<Density>(), Err(DensityError));
    }
}
