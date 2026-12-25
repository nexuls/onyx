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
    changes: u8,
}

impl Default for Looks {
    fn default() -> Self {
        Self {
            columns: Columns::One,
            changes: 40,
        }
    }
}

impl Looks {
    /// Both parts can still be used.
    const LEAST: u8 = 15;
    const MOST: u8 = 85;

    /// Which part of the height the changes may take, above the history.
    #[must_use]
    pub fn changes(self) -> f32 {
        f32::from(self.changes) / 100.0
    }

    /// Follows the pointer that drags the edge between both.
    #[must_use]
    pub fn with_changes(self, share: f32) -> Self {
        let percent = (share * 100.0).round();
        let percent = percent.clamp(f32::from(Self::LEAST), f32::from(Self::MOST));
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "within the limits above"
        )]
        let changes = percent as u8;
        Self { changes, ..self }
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
        let changes = match json.get("changes") {
            None => Some(usual.changes),
            Some(changes) => changes
                .as_u64()
                .and_then(|changes| u8::try_from(changes).ok()),
        };
        let understood = json["version"] == VERSION && columns.is_some() && changes.is_some();
        let looks = Self {
            columns: columns.unwrap_or(usual.columns),
            // One from another version may no longer be allowed.
            changes: changes
                .unwrap_or(usual.changes)
                .clamp(Self::LEAST, Self::MOST),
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
            "changes": self.changes,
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
            for share in [0.0, 0.333, 9.0] {
                let looks = Looks {
                    columns,
                    ..Looks::default()
                };
                let looks = looks.with_changes(share);
                assert!((0.1..0.9).contains(&looks.changes()));
                assert_eq!(Looks::parse(&looks.to_text()), (looks, true));
            }
        }
        let (looks, understood) = Looks::parse(r#"{"version": 1, "columns": 3, "changes": 50}"#);
        assert_eq!((looks.columns, looks.changes), (Columns::One, 50));
        assert!(!understood);
        assert!(!Looks::parse("").1);
    }
}
