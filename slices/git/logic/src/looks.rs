//! [`Looks`]: how git is shown, and its JSON form.

use onyx_fs::Stored;
use serde_json::{Value, json};

use crate::Columns;

/// The version this build writes. Raise it when the meaning of a key changes.
const VERSION: u64 = 1;

/// The choices of the user about how git looks. They hold for all repositories.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Looks {
    /// How the lines of a diff are laid out.
    pub columns: Columns,
    panel: u16,
}

impl Default for Looks {
    fn default() -> Self {
        Self {
            columns: Columns::One,
            panel: 320,
        }
    }
}

impl Looks {
    /// Subjects can still be told apart.
    const LEAST: u16 = 220;
    /// The files need room as well.
    const MOST: u16 = 640;

    /// How wide the list of changes or commits is in a tab, in pixels.
    #[must_use]
    pub fn panel(self) -> f32 {
        f32::from(self.panel)
    }

    /// Follows the pointer that drags the edge of that list.
    #[must_use]
    pub fn with_panel(self, width: f32) -> Self {
        let width = width.round();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "within the limits above"
        )]
        let panel = width.clamp(f32::from(Self::LEAST), f32::from(Self::MOST)) as u16;
        Self { panel, ..self }
    }
}

impl Stored for Looks {
    const FILE_NAME: &'static str = "git.json";
    const TITLE: &'static str = "The settings of git";

    fn parse(text: &str) -> (Self, bool) {
        let json: Value = serde_json::from_str(text).unwrap_or_default();
        let usual = Self::default();
        let columns = match json.get("columns").map(Value::as_str) {
            None => Some(usual.columns),
            Some(Some("one")) => Some(Columns::One),
            Some(Some("two")) => Some(Columns::Two),
            Some(_) => None,
        };
        let panel = match json.get("panel") {
            None => Some(usual.panel),
            Some(panel) => panel.as_u64().and_then(|panel| u16::try_from(panel).ok()),
        };
        let understood = json["version"] == VERSION && columns.is_some() && panel.is_some();
        let looks = Self {
            columns: columns.unwrap_or(usual.columns),
            // One from another version may no longer be allowed.
            panel: panel.unwrap_or(usual.panel).clamp(Self::LEAST, Self::MOST),
        };
        (looks, understood)
    }

    fn to_text(&self) -> String {
        let json = json!({
            "version": VERSION,
            "columns": match self.columns {
                Columns::One => "one",
                Columns::Two => "two",
            },
            "panel": self.panel,
        });
        format!("{json:#}\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_come_back_and_stay_within_limits() {
        for columns in [Columns::One, Columns::Two] {
            for width in [0.0, 333.3, 9000.0] {
                let looks = Looks {
                    columns,
                    ..Looks::default()
                };
                let looks = looks.with_panel(width);
                assert!((200.0..700.0).contains(&looks.panel()));
                assert_eq!(Looks::parse(&looks.to_text()), (looks, true));
            }
        }
        let (looks, understood) = Looks::parse(r#"{"version": 1, "columns": 3, "panel": 300}"#);
        assert_eq!((looks.columns, looks.panel), (Columns::One, 300));
        assert!(!understood);
        assert!(!Looks::parse("").1);
    }
}
