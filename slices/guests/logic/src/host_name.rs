//! [`HostName`]: what the speaker is called in the list that all guests see.

use onyx_fs::Field;
use onyx_talk::{GuestName, NameError};
use serde_json::Value;

/// "Host", unless the speaker has typed something else.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostName(GuestName);

impl HostName {
    const USUAL: &str = "Host";

    /// Reads what was typed. Nothing stands for the usual name, and what is too long ends
    /// earlier, since the speaker sees what has become of it.
    ///
    /// # Panics
    ///
    /// Never, since "Host" is a name.
    #[must_use]
    pub fn typed(text: &str) -> Self {
        let name = GuestName::parse(text).or_else(|error| match error {
            NameError::Empty => GuestName::parse(Self::USUAL),
            NameError::TooLong => {
                let words: Vec<_> = text.split_whitespace().collect();
                let begin = words
                    .join(" ")
                    .chars()
                    .take(GuestName::LONGEST)
                    .collect::<String>();
                GuestName::parse(&begin).or_else(|_| GuestName::parse(Self::USUAL))
            }
        });
        Self(name.expect("a usual name is one"))
    }

    /// The name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// What they typed, or `None` for the usual name.
    #[must_use]
    pub fn chosen(&self) -> Option<&str> {
        Some(self.as_str()).filter(|name| *name != Self::USUAL)
    }
}

impl Default for HostName {
    fn default() -> Self {
        Self::typed("")
    }
}

impl From<HostName> for GuestName {
    fn from(name: HostName) -> Self {
        name.0
    }
}

impl Field for HostName {
    fn read(json: &Value) -> Option<Self> {
        json.as_str().map(Self::typed)
    }

    fn write(&self) -> Value {
        self.as_str().into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whatever_is_typed_gives_a_name() {
        let name = |text| GuestName::from(HostName::typed(text)).to_string();
        assert_eq!(name("  Prof.  Rao "), "Prof. Rao");
        assert_eq!(name(" \u{200b}"), "Host");
        assert_eq!(name(&"a ".repeat(50)).chars().count(), 39);
        assert_eq!(HostName::typed("Host").chosen(), None);
        assert_eq!(HostName::typed("Rao").chosen(), Some("Rao"));
    }
}
