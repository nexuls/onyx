//! [`Settings`]: how talks are shared, and their JSON form.

use onyx_fs::Field;
use serde_json::Value;

use crate::{Address, Direct, HostName, OwnSignals};

onyx_fs::stored! {
    /// The choices of the user about sharing talks.
    pub struct Settings in "guests.json", "The settings of remote control" {
        /// Where host and guests meet. Without it, nothing can be shared.
        meeting: Option<Address> = None, "meeting point";
        /// What the speaker is called in the list of guests.
        name: HostName = HostName::default(), "your name";
        /// Whether guests may connect directly, which tells them our IP address.
        is_direct: bool = true, "connect directly";
        /// Whether guests see what the speaker wrote for each slide.
        shows_notes: bool = true, "show notes";
        /// What guests can tell with one press.
        signals: OwnSignals = OwnSignals::default(), "signals";
    }
}

impl Settings {
    /// Which connections are allowed.
    #[must_use]
    pub const fn direct(&self) -> Direct {
        if self.is_direct {
            Direct::Allowed
        } else {
            Direct::Never
        }
    }
}

impl Field for Address {
    fn read(json: &Value) -> Option<Self> {
        Self::parse(json.as_str()?).ok()
    }

    fn write(&self) -> Value {
        self.to_string().into()
    }
}

#[cfg(test)]
mod tests {
    use onyx_fs::Stored as _;

    use super::*;

    #[test]
    fn an_address_is_kept_and_nonsense_is_not() {
        let settings = Settings {
            meeting: Address::parse("https://talk.example").ok(),
            name: HostName::typed("Asha"),
            ..Settings::default()
        };
        assert_eq!(Settings::parse(&settings.to_text()), (settings, true));
        let (read, _) = Settings::parse(r#"{"meeting point": "http://talk.example"}"#);
        assert_eq!(read, Settings::default());
    }
}
