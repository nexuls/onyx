//! [`Bundle`]: all settings in one file, to take them to another computer.

use onyx_fs::Stored;
use serde_json::{Map, Value, json};

/// The version this build writes. Raise it when older versions could not read it.
const VERSION: u64 = 1;

/// The texts of several settings files.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bundle(Map<String, Value>);

/// Why a file holds no settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum BundleError {
    /// It is something else, or damaged.
    #[error("The file holds no settings of Onyx")]
    NoSettings,
    /// This version does not know how to read it.
    #[error("The file comes from a newer version of Onyx")]
    Newer,
}

impl Bundle {
    /// Adds settings.
    pub fn insert<S: Stored>(&mut self, settings: &S) {
        // What is written here can always be read.
        let json = serde_json::from_str(&settings.to_text()).unwrap_or_default();
        self.0.insert(S::FILE_NAME.into(), json);
    }

    /// These settings, if the file has any. What was not understood has its usual value.
    #[must_use]
    pub fn get<S: Stored>(&self) -> Option<S> {
        let json = self.0.get(S::FILE_NAME)?;
        Some(S::parse(&json.to_string()).0)
    }

    /// The text of the file.
    #[must_use]
    pub fn to_text(&self) -> String {
        format!(
            "{:#}\n",
            json!({ "onyx settings": VERSION, "files": self.0 })
        )
    }

    /// Reads the text of such a file.
    ///
    /// # Errors
    ///
    /// Fails if it is no such file, or one that is too new.
    pub fn parse(text: &str) -> Result<Self, BundleError> {
        let mut json: Value = serde_json::from_str(text).map_err(|_| BundleError::NoSettings)?;
        let version = json["onyx settings"].as_u64();
        if version.ok_or(BundleError::NoSettings)? > VERSION {
            return Err(BundleError::Newer);
        }
        if let Value::Object(files) = json["files"].take() {
            Ok(Self(files))
        } else {
            Err(BundleError::NoSettings)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{General, KeyChoices, Start};

    #[test]
    fn settings_arrive_on_another_computer() {
        let general = General {
            start: Start::Home,
            ..General::default()
        };
        let mut bundle = Bundle::default();
        bundle.insert(&general);
        let bundle = Bundle::parse(&bundle.to_text()).unwrap();
        assert_eq!(bundle.get(), Some(general));
        assert_eq!(bundle.get::<KeyChoices>(), None);
    }

    #[test]
    fn other_files_are_refused() {
        for text in ["", "[]", "{}", r#"{"onyx settings": 1}"#] {
            assert_eq!(Bundle::parse(text), Err(BundleError::NoSettings), "{text}");
        }
        let newer = r#"{"onyx settings": 99, "files": {}}"#;
        assert_eq!(Bundle::parse(newer), Err(BundleError::Newer));
    }
}
