//! What the user can turn: [`Speed`], [`Volume`] and [`Loudness`].

/// How fast a film goes, in steps of a quarter from a quarter to twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Speed(u8);

impl Speed {
    /// As it was made.
    pub const NORMAL: Self = Self(4);
    /// The fastest one, also while a key is held.
    pub const TWICE: Self = Self(8);

    /// All of them, the slowest first.
    pub fn all() -> impl Iterator<Item = Self> {
        (1..=8).map(Self)
    }

    /// The one that is nearest to this factor.
    #[must_use]
    pub fn near(factor: f64) -> Self {
        let far = |speed: &Self| (speed.factor() - factor).abs();
        Self::all()
            .min_by(|one, other| far(one).total_cmp(&far(other)))
            .unwrap_or_default()
    }

    /// How many seconds of the film pass in one.
    #[must_use]
    pub fn factor(self) -> f64 {
        f64::from(self.0) / 4.0
    }

    /// A step faster, if there is one.
    #[must_use]
    pub fn faster(self) -> Self {
        Self((self.0 + 1).min(8))
    }

    /// A step slower, if there is one.
    #[must_use]
    pub fn slower(self) -> Self {
        Self((self.0 - 1).max(1))
    }
}

impl Default for Speed {
    fn default() -> Self {
        Self::NORMAL
    }
}

/// How far quiet and loud parts of a film are apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Loudness {
    /// As it was made.
    #[default]
    AsMade,
    /// Closer together, so that nobody has to turn the volume all the time.
    Even,
}

impl Loudness {
    /// The other one.
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::AsMade => Self::Even,
            Self::Even => Self::AsMade,
        }
    }
}

/// How loud it is, in hundredths. No sound at all keeps the loudness for later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Volume {
    hundredths: u8,
    is_muted: bool,
}

impl Volume {
    /// `None` if it is more than a hundred.
    #[must_use]
    pub fn new(hundredths: u8, is_muted: bool) -> Option<Self> {
        (hundredths <= 100).then_some(Self {
            hundredths,
            is_muted,
        })
    }

    /// At this part of the whole way, from 0 to 1. It can be heard again.
    #[must_use]
    pub fn at(part: f32) -> Self {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "it lies between 0 and 100"
        )]
        let hundredths = (part.clamp(0.0, 1.0) * 100.0).round() as u8;
        Self {
            hundredths,
            is_muted: false,
        }
    }

    /// What was chosen, also while nothing is heard.
    #[must_use]
    pub const fn hundredths(self) -> u8 {
        self.hundredths
    }

    /// Whether nothing is heard.
    #[must_use]
    pub const fn is_silent(self) -> bool {
        self.is_muted || self.hundredths == 0
    }

    /// Louder by so many hundredths, or quieter. It can be heard again.
    #[must_use]
    pub fn changed(self, by: i8) -> Self {
        let sum = i16::from(self.hundredths) + i16::from(by);
        Self {
            hundredths: u8::try_from(sum.clamp(0, 100)).unwrap_or_default(),
            is_muted: false,
        }
    }

    /// Off, or on again. What was turned down to nothing comes back a little.
    #[must_use]
    pub fn toggled(self) -> Self {
        if self.is_silent() {
            Self {
                hundredths: self.hundredths.max(5),
                is_muted: false,
            }
        } else {
            Self {
                is_muted: true,
                ..self
            }
        }
    }

    /// What each sample is multiplied with. Ears hear in proportions, so half the way has to
    /// be much less than half.
    #[must_use]
    pub fn level(self) -> f32 {
        if self.is_muted {
            return 0.0;
        }
        (f32::from(self.hundredths) / 100.0).powi(2)
    }
}

impl Default for Volume {
    fn default() -> Self {
        Self {
            hundredths: 100,
            is_muted: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speeds_end_at_a_quarter_and_at_twice() {
        let factors: Vec<_> = Speed::all().map(Speed::factor).collect();
        assert_eq!(factors, [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0]);
        assert_eq!(Speed::TWICE.faster(), Speed::TWICE);
        assert_eq!(Speed(1).slower(), Speed(1));
        assert_eq!(Speed::NORMAL.faster().slower(), Speed::NORMAL);
    }

    #[test]
    fn silence_remembers_how_loud_it_was() {
        let volume = Volume::at(0.6);
        let silent = volume.toggled();
        assert!(silent.is_silent() && silent.level() == 0.0);
        assert_eq!(silent.toggled(), volume);
        assert_eq!(silent.changed(5).hundredths(), 65);
        let nothing = Volume::at(0.0);
        assert!(!nothing.toggled().is_silent());
        assert_eq!(Volume::at(7.0).changed(5).hundredths(), 100);
        assert_eq!(Volume::new(101, false), None);
    }
}
