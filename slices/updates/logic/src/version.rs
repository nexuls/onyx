//! [`Version`]: the number of a release, as in its tag and in the names of its files.

use std::fmt;
use std::str::FromStr;

/// `1.2.3`, or `1.2.3-test.4` for the fourth try of what becomes `1.2.3`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    number: [u32; 3],
    /// The finished version is newer than all of its tests, so this order matters.
    stage: Stage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    Test(u32),
    Finished,
}

impl Version {
    /// The version of this program.
    ///
    /// # Panics
    ///
    /// Never: cargo has checked the version, and a test checks that we can read it.
    #[must_use]
    #[allow(clippy::expect_used, reason = "known while compiling")]
    pub fn own() -> Self {
        let own = env!("CARGO_PKG_VERSION").parse();
        own.expect("the version of the workspace is one of ours")
    }

    /// Whether it is only for people who want to test.
    #[must_use]
    pub const fn is_test(self) -> bool {
        matches!(self.stage, Stage::Test(_))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, patch] = self.number;
        write!(f, "{major}.{minor}.{patch}")?;
        match self.stage {
            Stage::Test(number) => write!(f, "-test.{number}"),
            Stage::Finished => Ok(()),
        }
    }
}

/// The text is no version of Onyx.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("this is no version such as 1.2.3 or 1.2.3-test.4")]
pub struct NoVersion;

impl FromStr for Version {
    type Err = NoVersion;

    fn from_str(text: &str) -> Result<Self, NoVersion> {
        let (number, stage) = match text.split_once("-test.") {
            Some((number, nth)) => (number, Stage::Test(nth.parse().map_err(|_| NoVersion)?)),
            None => (text, Stage::Finished),
        };
        let parts: Result<Vec<u32>, _> = number.split('.').map(str::parse).collect();
        let number = parts.map_err(|_| NoVersion)?;
        let number = number.try_into().map_err(|_| NoVersion)?;
        let version = Self { number, stage };
        // It becomes part of addresses, so each has only one spelling: no "+1" and no "01".
        if version.to_string() == text {
            Ok(version)
        } else {
            Err(NoVersion)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_have_an_order() {
        let order = [
            "0.1.0",
            "0.1.1-test.2",
            "0.1.1-test.10",
            "0.1.1",
            "0.2.0-test.1",
            "0.2.0",
            "0.10.0",
            "1.0.0",
        ];
        let versions = order.map(|text| text.parse::<Version>().unwrap());
        assert!(versions.is_sorted());
        assert_eq!(versions.map(|version| version.to_string()), order);
        assert!(versions[1].is_test() && !versions[3].is_test());
    }

    #[test]
    fn anything_else_is_refused() {
        for text in [
            "",
            "1.2",
            "1.2.3.4",
            "v1.2.3",
            "01.2.3",
            "+1.2.3",
            "1.2.3-test",
            "1.2.3-test.",
            "1.2.3-test.01",
            "1.2.3-rc.1",
            "1.2.3/../..",
            "1.2.3 ",
        ] {
            assert_eq!(text.parse::<Version>(), Err(NoVersion), "{text:?}");
        }
    }

    #[test]
    fn our_own_version_can_be_read() {
        assert_eq!(Version::own().to_string(), env!("CARGO_PKG_VERSION"));
    }
}
