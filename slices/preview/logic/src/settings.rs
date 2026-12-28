//! [`Settings`]: which files get a small picture, how the preview beside them looks, and
//! the JSON form of both.

use onyx_core::Within;
use onyx_fs::{Field as _, Stored};
use serde_json::{Value, json};

use crate::Panel;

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
    /// The preview beside the files.
    pub panel: Panel,
    /// Whether it appears by itself as soon as something is chosen.
    pub comes_by_itself: bool,
    /// Larger files get no small picture, in megabytes. Nobody wants to wait for them, or
    /// have them read again and again.
    pub largest: Within<1, 4096>,
    /// How much room the pages of office documents may take on the disk, in megabytes. They
    /// take long to make.
    pub documents: Within<0, 8192>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            thumbnails: Some(Reach::LocalDrives),
            panel: Panel::default(),
            comes_by_itself: true,
            largest: Within::nearest(256),
            documents: Within::nearest(512),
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
        let panel = parse_panel(json.get("sidebar"));
        let mut understood = json["version"] == VERSION && thumbnails.is_some() && panel.is_some();
        let (comes_by_itself, largest, documents) = (
            read(
                &json,
                "comes by itself",
                usual.comes_by_itself,
                &mut understood,
            ),
            read(&json, "largest", usual.largest, &mut understood),
            read(&json, "documents", usual.documents, &mut understood),
        );
        let settings = Self {
            thumbnails: thumbnails.unwrap_or(usual.thumbnails),
            panel: panel.unwrap_or(usual.panel),
            comes_by_itself,
            largest,
            documents,
        };
        (settings, understood)
    }

    fn to_text(&self) -> String {
        let known = REACHES.iter().find(|(reach, _)| *reach == self.thumbnails);
        let json = json!({
            "version": VERSION,
            "thumbnails": known.map(|(_, word)| word),
            "sidebar": {
                "width": self.panel.width(),
                "open": self.panel.is_open(),
            },
            "comes by itself": self.comes_by_itself,
            "largest": self.largest.write(),
            "documents": self.documents.write(),
        });
        format!("{json:#}\n")
    }
}

fn read<T: onyx_fs::Field>(json: &Value, key: &str, usual: T, understood: &mut bool) -> T {
    let Some(value) = json.get(key) else {
        return usual;
    };
    let value = T::read(value);
    *understood &= value.is_some();
    value.unwrap_or(usual)
}

/// What is missing is as usual.
fn parse_panel(json: Option<&Value>) -> Option<Panel> {
    let usual = Panel::default();
    let Some(json) = json else {
        return Some(usual);
    };
    let (width, open) = (json.get("width"), json.get("open"));
    let width = width.map_or(Some(usual.width().into()), Value::as_u64)?;
    let open = open.map_or(Some(usual.is_open()), Value::as_bool)?;
    Some(Panel::remembered(width, open))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_comes_back() {
        for (thumbnails, _) in REACHES {
            let mut panel = Panel::default();
            panel.drag_to(300.0);
            panel.close();
            let settings = Settings {
                thumbnails,
                panel,
                comes_by_itself: false,
                largest: Within::nearest(9),
                documents: Within::nearest(0),
            };
            assert_eq!(Settings::parse(&settings.to_text()), (settings, true));
        }
    }

    #[test]
    fn what_is_not_understood_is_as_usual() {
        for text in [
            "",
            r#"{"version": 1, "thumbnails": "some"}"#,
            r#"{"version": 9}"#,
            r#"{"version": 1, "sidebar": {"width": "wide"}}"#,
        ] {
            assert_eq!(Settings::parse(text), (Settings::default(), false));
        }
    }

    #[test]
    fn a_width_from_another_version_is_brought_into_the_limits() {
        let width = |text: &str| {
            let (settings, understood) = Settings::parse(text);
            assert!(understood);
            settings.panel.width()
        };
        assert_eq!(
            width(r#"{"version": 1, "sidebar": {"width": 99999999}}"#),
            Panel::MOST
        );
        // Before there was a sidebar.
        let usual = Panel::default().width();
        assert_eq!(width(r#"{"version": 1}"#), usual);
    }
}
