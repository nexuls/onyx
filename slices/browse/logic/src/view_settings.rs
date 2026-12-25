//! [`ViewSettings`]: how folders are shown, and its JSON form.
//!
//! The filter is not part of it, because it belongs to one visit of a folder.

use onyx_fs::Stored;
use serde_json::{Value, json};

use crate::{Column, ColumnWidths, Direction, Order, SortBy};

/// The version this build writes. Raise it when the meaning of a key changes.
const VERSION: u64 = 1;

/// The choices of the user about how folders look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewSettings {
    /// Rows or tiles.
    pub layout: Layout,
    /// Kept while rows are shown, for the way back.
    pub tile_size: TileSize,
    /// The order of the entries.
    pub order: Order,
    /// Whether hidden entries are shown.
    pub show_hidden: bool,
    /// The columns of the list.
    pub columns: ColumnWidths,
}

/// How entries are laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layout {
    /// Rows with details.
    #[default]
    List,
    /// Tiles with large icons.
    Grid,
}

/// How large the tiles of a grid are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TileSize {
    /// Many files at once.
    Small,
    /// A good start.
    #[default]
    Medium,
    /// Names have more room.
    Large,
    /// For pictures.
    Huge,
}

impl TileSize {
    /// The next larger size, if there is one.
    #[must_use]
    pub const fn larger(self) -> Self {
        match self {
            Self::Small => Self::Medium,
            Self::Medium => Self::Large,
            Self::Large | Self::Huge => Self::Huge,
        }
    }

    /// The next smaller size, if there is one.
    #[must_use]
    pub const fn smaller(self) -> Self {
        match self {
            Self::Small | Self::Medium => Self::Small,
            Self::Large => Self::Medium,
            Self::Huge => Self::Large,
        }
    }
}

/// The words of a choice in the file.
type Words<T> = &'static [(T, &'static str)];

const LAYOUTS: Words<Layout> = &[(Layout::List, "list"), (Layout::Grid, "grid")];
const SIZES: Words<TileSize> = &[
    (TileSize::Small, "small"),
    (TileSize::Medium, "medium"),
    (TileSize::Large, "large"),
    (TileSize::Huge, "huge"),
];
const COLUMNS: Words<SortBy> = &[
    (SortBy::Name, "name"),
    (SortBy::Size, "size"),
    (SortBy::Modified, "modified"),
];
const DIRECTIONS: Words<Direction> = &[
    (Direction::Ascending, "ascending"),
    (Direction::Descending, "descending"),
];

impl Stored for ViewSettings {
    const FILE_NAME: &'static str = "browse.json";
    const TITLE: &'static str = "The settings of the file view";

    fn parse(text: &str) -> (Self, bool) {
        let json: Value = serde_json::from_str(text).unwrap_or_default();
        let mut understood = json["version"] == VERSION;
        let usual = Self::default();
        let settings = Self {
            layout: read(&json, "layout", LAYOUTS, usual.layout, &mut understood),
            tile_size: read(&json, "tiles", SIZES, usual.tile_size, &mut understood),
            order: Order {
                by: read(&json, "sort", COLUMNS, usual.order.by, &mut understood),
                direction: read(
                    &json,
                    "direction",
                    DIRECTIONS,
                    usual.order.direction,
                    &mut understood,
                ),
            },
            show_hidden: match json.get("hidden") {
                None => usual.show_hidden,
                Some(value) => value.as_bool().unwrap_or_else(|| {
                    understood = false;
                    usual.show_hidden
                }),
            },
            columns: read_columns(&json, &mut understood),
        };
        (settings, understood)
    }

    fn to_text(&self) -> String {
        let json = json!({
            "version": VERSION,
            "layout": word(LAYOUTS, self.layout),
            "tiles": word(SIZES, self.tile_size),
            "sort": word(COLUMNS, self.order.by),
            "direction": word(DIRECTIONS, self.order.direction),
            "hidden": self.show_hidden,
            "columns": {
                "size": self.columns.get(Column::Size),
                "modified": self.columns.get(Column::Modified),
            },
        });
        format!("{json:#}\n")
    }
}

/// A choice from the file. A missing one is a normal way to ask for the usual.
fn read<T: Copy>(json: &Value, key: &str, words: Words<T>, usual: T, understood: &mut bool) -> T {
    let Some(value) = json.get(key) else {
        return usual;
    };
    let known = words.iter().find(|(_, word)| value.as_str() == Some(word));
    *understood &= known.is_some();
    known.map_or(usual, |(choice, _)| *choice)
}

fn read_columns(json: &Value, understood: &mut bool) -> ColumnWidths {
    let mut widths = ColumnWidths::default();
    for (column, key) in [(Column::Size, "size"), (Column::Modified, "modified")] {
        let Some(value) = json.get("columns").and_then(|columns| columns.get(key)) else {
            continue;
        };
        let width = value.as_u64().and_then(|width| u16::try_from(width).ok());
        *understood &= width.is_some();
        widths = width.map_or(widths, |width| widths.with(column, width));
    }
    widths
}

/// Every choice has a word, which a test makes sure of.
fn word<T: Copy + PartialEq>(words: Words<T>, choice: T) -> Option<&'static str> {
    let found = words.iter().find(|(known, _)| *known == choice);
    found.map(|(_, word)| *word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_survives_a_round_trip() {
        for (layout, _) in LAYOUTS {
            for (tile_size, _) in SIZES {
                for by in [SortBy::Name, SortBy::Size, SortBy::Modified] {
                    for (direction, _) in DIRECTIONS {
                        let settings = ViewSettings {
                            layout: *layout,
                            tile_size: *tile_size,
                            order: Order {
                                by,
                                direction: *direction,
                            },
                            show_hidden: *layout == Layout::Grid,
                            columns: ColumnWidths::default().with(Column::Size, 120),
                        };
                        let text = settings.to_text();
                        assert_eq!(ViewSettings::parse(&text), (settings, true), "{text}");
                    }
                }
            }
        }
    }

    #[test]
    fn one_bad_value_does_not_lose_the_others() {
        let text = r#"{"version": 1, "layout": "grid", "tiles": 9, "hidden": true,
            "columns": {"size": "wide", "modified": 200}}"#;
        let (settings, understood) = ViewSettings::parse(text);
        assert!(!understood);
        assert_eq!(settings.layout, Layout::Grid);
        assert_eq!(settings.tile_size, TileSize::Medium);
        assert!(settings.show_hidden);
        let wanted = ColumnWidths::default().with(Column::Modified, 200);
        assert_eq!(settings.columns, wanted);
    }

    #[test]
    fn broken_and_newer_files_are_noticed() {
        for text in ["", "{", "[]", "{}", r#"{"version": 2}"#] {
            assert_eq!(
                ViewSettings::parse(text),
                (ViewSettings::default(), false),
                "{text:?}"
            );
        }
    }
}
