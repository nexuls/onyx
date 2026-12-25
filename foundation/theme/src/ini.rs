//! The small INI dialect shared by KDE, Qt and icon themes.
//!
//! Each of these formats is `[section]` lines followed by `key=value` lines.
//! Most files are small and asked for a few values, so [`Ini`] scans the text each
//! time. [`Sections`] is for the others.

use std::collections::HashMap;

/// A parsed view of INI text.
#[derive(Clone, Copy)]
pub(crate) struct Ini<'a>(&'a str);

impl<'a> Ini<'a> {
    pub(crate) fn new(text: &'a str) -> Self {
        Self(text)
    }

    /// The value of a key in a section, without surrounding spaces.
    ///
    /// The section is everything between the first `[` and the last `]`, so
    /// KDE's `[Colors:Header][Inactive]` does not pass for `[Colors:Header]`.
    pub(crate) fn get(self, section: &str, key: &str) -> Option<&'a str> {
        let mut inside = false;
        for line in self.0.lines().map(str::trim) {
            if let Some(name) = line
                .strip_prefix('[')
                .and_then(|line| line.strip_suffix(']'))
            {
                inside = name == section;
            } else if inside
                && let Some((name, value)) = line.split_once('=')
                && name.trim_end() == key
            {
                return Some(value.trim_start());
            }
        }
        None
    }
}

/// The sections of a long file, found in one pass. The index of an icon pack asks
/// for hundreds of them.
pub(crate) struct Sections<'a>(HashMap<&'a str, Vec<(&'a str, &'a str)>>);

impl<'a> Sections<'a> {
    pub(crate) fn read(text: &'a str) -> Self {
        let mut sections = HashMap::<_, Vec<_>>::new();
        let mut current = None;
        for line in text.lines().map(str::trim) {
            let title = line.strip_prefix('[');
            if let Some(name) = title.and_then(|line| line.strip_suffix(']')) {
                current = Some(sections.entry(name).or_default());
            } else if let (Some(section), Some((name, value))) =
                (&mut current, line.split_once('='))
            {
                section.push((name.trim_end(), value.trim_start()));
            }
        }
        Self(sections)
    }

    /// The same answer as from [`Ini::get`].
    pub(crate) fn get(&self, section: &str, key: &str) -> Option<&'a str> {
        let mut lines = self.0.get(section)?.iter();
        lines.find_map(|&(name, value)| (name == key).then_some(value))
    }
}

#[cfg(test)]
mod tests {
    use super::{Ini, Sections};

    const TEXT: &str = "# note\n[A]\nx = 1\n[A][Inactive]\nx=2\n[B]\ny=a=b\n";

    #[test]
    fn values_belong_to_their_section() {
        let ini = Ini::new(TEXT);
        assert_eq!(ini.get("A", "x"), Some("1"));
        assert_eq!(ini.get("A][Inactive", "x"), Some("2"));
        assert_eq!(ini.get("B", "y"), Some("a=b"));
        assert_eq!(ini.get("B", "x"), None);
        let sections = Sections::read(TEXT);
        for (section, key) in [("A", "x"), ("A][Inactive", "x"), ("B", "y"), ("B", "x")] {
            assert_eq!(sections.get(section, key), ini.get(section, key));
        }
    }
}
