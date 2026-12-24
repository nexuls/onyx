//! Colours named in GTK style sheets.
//!
//! GTK themes are CSS. Reading all of it would need a GTK style engine, but the
//! colours have agreed names: `@define-color view_bg_color #fff;` in older
//! themes, `--view-bg-color: #fff;` in newer ones. We read those definitions,
//! follow references between them, and ignore the rest.
//!
//! Transparency is ignored. Themes use it to soften text, and [`derive`] picks
//! softer text by itself.
//!
//! [`derive`]: crate::Palette::derive

use std::collections::HashMap;

use crate::{Color, SystemColors};

mod adwaita;
mod statements;

pub use adwaita::adwaita;
use statements::statements;

/// How many references may follow each other. Real themes use two or three;
/// the limit stops themes that refer to themselves.
const MAX_DEPTH: u8 = 8;

/// Reads the colours, or returns `None` when the main ones are missing.
///
/// Later definitions replace earlier ones, as in GTK. To apply a user's
/// `gtk.css` over a theme, append its text.
#[must_use]
pub fn parse(css: &str) -> Option<SystemColors> {
    let colors = Definitions::parse(css);
    // The first names are libadwaita's, the others are from GTK 3.
    let window = colors.first(&["window_bg_color", "theme_bg_color", "bg_color"]);
    let view = colors.first(&["view_bg_color", "theme_base_color", "base_color"]);
    Some(SystemColors {
        window: window.or(view)?,
        view: view.or(window)?,
        text: colors.first(&[
            "view_fg_color",
            "theme_text_color",
            "window_fg_color",
            "theme_fg_color",
            "text_color",
            "fg_color",
        ])?,
        accent: colors.first(&[
            "accent_bg_color",
            "theme_selected_bg_color",
            "selected_bg_color",
        ]),
        danger: colors.first(&["error_color", "destructive_color", "error_bg_color"]),
    })
}

/// Reads a key from GTK's `settings.ini`.
#[must_use]
pub fn setting<'a>(settings_ini: &'a str, key: &str) -> Option<&'a str> {
    crate::ini::Ini::new(settings_ini).get("Settings", key)
}

struct Definitions<'a>(HashMap<String, &'a str>);

impl<'a> Definitions<'a> {
    fn parse(css: &'a str) -> Self {
        Self(statements(css).filter_map(definition).collect())
    }

    fn first(&self, names: &[&str]) -> Option<Color> {
        names.iter().find_map(|name| self.color(name, MAX_DEPTH))
    }

    fn color(&self, name: &str, depth: u8) -> Option<Color> {
        self.evaluate(self.0.get(name)?, depth.checked_sub(1)?)
    }

    /// Evaluates the colour expressions GTK allows.
    fn evaluate(&self, value: &str, depth: u8) -> Option<Color> {
        let value = value.trim();
        if value.starts_with('#') {
            return Color::parse_hex(value);
        }
        if let Some(name) = value.strip_prefix('@') {
            return self.color(&normal(name), depth);
        }
        let Some((function, arguments)) = value.strip_suffix(')').and_then(|v| v.split_once('('))
        else {
            return match value {
                "white" => Some(Color::WHITE),
                "black" => Some(Color::BLACK),
                _ => None,
            };
        };
        let depth = depth.checked_sub(1)?;
        let arguments = split_arguments(arguments);
        let color = |index: usize| self.evaluate(arguments.get(index)?, depth);
        let number = |index: usize| arguments.get(index)?.trim().parse::<f32>().ok();
        match function.trim() {
            "rgb" | "rgba" => rgb(&arguments),
            "var" => self
                .color(&normal(arguments.first()?.trim()), depth)
                .or_else(|| self.evaluate(arguments.get(1)?, depth)),
            "mix" => Some(color(0)?.mix(color(1)?, number(2)?)),
            "alpha" => color(0),
            "lighter" => Some(color(0)?.mix(Color::WHITE, 0.15)),
            "darker" => Some(color(0)?.mix(Color::BLACK, 0.15)),
            // Close to GTK's own shading, which scales lightness.
            "shade" => {
                let factor = number(1)?;
                let to = if factor > 1.0 {
                    Color::WHITE
                } else {
                    Color::BLACK
                };
                Some(color(0)?.mix(to, (factor - 1.0).abs()))
            }
            _ => None,
        }
    }
}

/// Splits a statement into the name and value of a colour it defines.
fn definition(statement: &str) -> Option<(String, &str)> {
    if let Some(rest) = statement.strip_prefix("@define-color") {
        let (name, value) = rest.trim_start().split_once(char::is_whitespace)?;
        return Some((normal(name), value));
    }
    let (name, value) = statement.split_once(':')?;
    name.starts_with("--")
        .then(|| (normal(name.trim_end()), value))
}

/// Gives both spellings one name: `--view-bg-color` is `view_bg_color`.
fn normal(name: &str) -> String {
    name.trim_start_matches("--").replace('-', "_")
}

/// Splits at commas that are not inside brackets.
fn split_arguments(text: &str) -> Vec<&str> {
    let mut depth = 0u32;
    text.split(move |c| {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        c == ',' && depth == 0
    })
    .collect()
}

/// `rgb(1, 2, 3)`, or the newer `rgb(1 2 3 / 80%)`.
fn rgb(arguments: &[&str]) -> Option<Color> {
    let mut parts = arguments
        .iter()
        .flat_map(|argument| argument.split([' ', '/']))
        .filter(|part| !part.is_empty())
        .map(|part| part.parse::<u8>().ok());
    Some(Color::rgb(parts.next()??, parts.next()??, parts.next()??))
}

#[cfg(test)]
mod tests;
