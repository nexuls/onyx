//! [`Settings`]: which files get a small picture, and the JSON form of that.

use onyx_fs::Stored;
use serde_json::{Value, json};

/// The version this build writes. Raise it when the meaning of a key changes.
const VERSION: u64 = 1;

/// Where files are read to make a small picture of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reach {
    /// Only what is on drives of this computer. Others would have to send each file.
    #[default]
    LocalDrives,
    /// Also on other computers.
    Everywhere,
}

/// The choices of the user about previews.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Which files get a small picture in place of an icon. `None` for none.
    pub thumbnails: Option<Reach>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            thumbnails: Some(Reach::LocalDrives),
        }
    }
}

const REACHES: [(Option<Reach>, &str); 3] = [
    (Some(Reach::LocalDrives), "local"),
    (Some(Reach::Everywhere), "everywhere"),
    (None, "never"),
];

impl Stored for Settings {
    const FILE_NAME: &'static str = "preview.json";
    const TITLE: &'static str = "The settings of previews";

    fn parse(text: &str) -> (Self, bool) {
        let json: Value = serde_json::from_str(text).unwrap_or_default();
        let usual = Self::default();
        let thumbnails = match json.get("thumbnails") {
            None => Some(usual.thumbnails),
            Some(word) => {
                let known = REACHES.iter().find(|(_, known)| word == known);
                known.map(|(reach, _)| *reach)
            }
        };
        let understood = json["version"] == VERSION && thumbnails.is_some();
        let thumbnails = thumbnails.unwrap_or(usual.thumbnails);
        (Self { thumbnails }, understood)
    }

    fn to_text(&self) -> String {
        let known = REACHES.iter().find(|(reach, _)| *reach == self.thumbnails);
        let json = json!({
            "version": VERSION,
            "thumbnails": known.map(|(_, word)| word),
        });
        format!("{json:#}\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_comes_back() {
        for (thumbnails, _) in REACHES {
            let settings = Settings { thumbnails };
            assert_eq!(Settings::parse(&settings.to_text()), (settings, true));
        }
    }

    #[test]
    fn what_is_not_understood_is_as_usual() {
        for text in [
            "",
            r#"{"version": 1, "thumbnails": "some"}"#,
            r#"{"version": 9}"#,
        ] {
            assert_eq!(Settings::parse(text), (Settings::default(), false));
        }
    }
}
