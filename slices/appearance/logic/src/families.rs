//! Finds installed themes that are the light and the dark side of one.
//!
//! No toolkit says which themes belong together, but their names do: `Adwaita` and
//! `Adwaita-dark`, `Breeze Light` and `Breeze Dark`, `KvArc` and `KvArcDark`. What a theme is
//! can be seen from its colours, whatever it is called.

use std::ops::Range;
use std::sync::Arc;

use onyx_platform::themes::InstalledTheme;
use onyx_theme::{Appearance, Palette};

use crate::{Sides, ThemeChoice, ThemeOption};

/// Themes of one toolkit as they are offered, in the order they came in.
pub(crate) fn families(themes: Vec<InstalledTheme>) -> Vec<ThemeOption> {
    let mut themes: Vec<_> = themes
        .into_iter()
        .map(|theme| Found {
            stem: stem(&theme.title),
            palette: Arc::new(Palette::derive(&theme.colors)),
            theme,
        })
        .collect();
    let mut options = Vec::new();
    while !themes.is_empty() {
        let first = themes.remove(0);
        // The shortest name is the plain theme, and not a variant of it.
        let is_variant = themes.iter().any(|other| {
            other.stem == first.stem
                && other.palette.appearance == first.palette.appearance
                && other.theme.title.len() < first.theme.title.len()
        });
        let others = if is_variant { 0 } else { themes.len() };
        let other = (0..others)
            .filter(|&at| {
                let other = &themes[at];
                other.stem == first.stem && other.palette.appearance != first.palette.appearance
            })
            .min_by_key(|&at| themes[at].theme.title.len());
        options.push(match other {
            Some(other) => first.with(themes.remove(other)),
            None => first.alone(),
        });
    }
    options
}

struct Found {
    stem: Vec<String>,
    palette: Arc<Palette>,
    theme: InstalledTheme,
}

impl Found {
    fn alone(self) -> ThemeOption {
        ThemeOption {
            title: self.theme.title,
            choice: ThemeChoice::Installed(self.theme.id),
            sides: Sides::One(self.palette),
        }
    }

    fn with(self, other: Self) -> ThemeOption {
        let (light, dark) = match self.palette.appearance {
            Appearance::Light => (self, other),
            Appearance::Dark => (other, self),
        };
        ThemeOption {
            title: plain(&light.theme.title),
            choice: ThemeChoice::InstalledPair {
                light: light.theme.id,
                dark: dark.theme.id,
            },
            sides: Sides::Both {
                light: light.palette,
                dark: dark.palette,
            },
        }
    }
}

/// Where the words of a name are. A new one starts after a sign and with a capital letter.
fn words(name: &str) -> Vec<Range<usize>> {
    let mut words: Vec<Range<usize>> = Vec::new();
    let mut before = None;
    for (at, letter) in name.char_indices() {
        if letter.is_alphanumeric() {
            let end = at + letter.len_utf8();
            let goes_on = before.is_some_and(|before: char| {
                before.is_alphanumeric() && (!letter.is_uppercase() || before.is_uppercase())
            });
            match words.last_mut() {
                Some(word) if goes_on => word.end = end,
                _ => words.push(at..end),
            }
        }
        before = Some(letter);
    }
    words
}

fn names_a_side(word: &str) -> bool {
    word.eq_ignore_ascii_case("light") || word.eq_ignore_ascii_case("dark")
}

/// What both sides of a theme are called.
fn stem(name: &str) -> Vec<String> {
    let words = words(name).into_iter().map(|word| &name[word]);
    let words = words.filter(|word| !names_a_side(word));
    words.map(str::to_lowercase).collect()
}

/// The name without the side, or all of it if nothing else is left.
fn plain(name: &str) -> String {
    let mut rest = String::new();
    let mut from = 0;
    for word in words(name) {
        if names_a_side(&name[word.clone()]) {
            let before = &name[from..word.start];
            rest.push_str(before.trim_end_matches(|sign: char| !sign.is_alphanumeric()));
            from = word.end;
        }
    }
    rest.push_str(&name[from..]);
    let rest = rest.trim_matches(|sign: char| "-_ ".contains(sign));
    if rest.is_empty() { name } else { rest }.to_owned()
}

#[cfg(test)]
mod tests {
    use onyx_theme::{Color, SystemColors};

    use super::*;

    fn theme(name: &str, is_dark: bool) -> InstalledTheme {
        let (back, text) = if is_dark {
            (Color::BLACK, Color::WHITE)
        } else {
            (Color::WHITE, Color::BLACK)
        };
        InstalledTheme {
            id: format!("gtk:{name}").parse().unwrap(),
            title: name.into(),
            colors: SystemColors {
                window: back,
                view: back,
                text,
                accent: None,
                danger: None,
            },
        }
    }

    fn found(themes: &[(&str, bool)]) -> Vec<(String, String)> {
        let themes = themes.iter().map(|&(name, is_dark)| theme(name, is_dark));
        let options = families(themes.collect()).into_iter();
        let words = options.map(|option| (option.title, option.choice.to_string()));
        words.collect()
    }

    #[test]
    fn sides_are_found_by_their_names() {
        for (light, dark, title) in [
            ("adw-gtk3", "adw-gtk3-dark", "adw-gtk3"),
            ("Breeze Light", "Breeze Dark", "Breeze"),
            ("KvArc", "KvArcDark", "KvArc"),
            (
                "Materia-light-compact",
                "Materia-dark-compact",
                "Materia-compact",
            ),
        ] {
            let wanted = (title.to_owned(), format!("gtk:{light} and gtk:{dark}"));
            assert_eq!(
                found(&[(light, false), (dark, true)]),
                std::slice::from_ref(&wanted)
            );
            assert_eq!(found(&[(dark, true), (light, false)]), [wanted]);
        }
    }

    #[test]
    fn others_stay_alone() {
        // Two that are dark, a word that only contains one, and another variant.
        let themes = [
            ("Sea", true),
            ("Sea-dark", true),
            ("Highlight", false),
            ("Arc-Darker", false),
            ("Arc-Dark", true),
        ];
        let alone = |name: &str| (name.to_owned(), format!("gtk:{name}"));
        assert_eq!(found(&themes), themes.map(|(name, _)| alone(name)));
        assert_eq!(found(&[("Dark", true)]), [alone("Dark")]);
    }

    #[test]
    fn the_plain_theme_is_preferred_to_a_variant() {
        let themes = [
            ("KvFlatLight", false),
            ("KvFlat", false),
            ("KvFlatDark", true),
        ];
        let names: Vec<_> = found(&themes).into_iter().map(|(title, _)| title).collect();
        assert_eq!(names, ["KvFlatLight", "KvFlat"]);
        let themes = [("Sea-dark", true), ("Sea-light", false), ("Sea", false)];
        assert_eq!(found(&themes)[0].1, "gtk:Sea and gtk:Sea-dark");
    }
}
