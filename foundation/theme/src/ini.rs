//! The small INI dialect shared by KDE, Qt and icon themes.
//!
//! Each of these formats is `[section]` lines followed by `key=value` lines.
//! Lookups scan the text. The files are small and read once, so an index would
//! add code without a visible gain.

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

#[cfg(test)]
mod tests {
    use super::Ini;

    const TEXT: &str = "# note\n[A]\nx = 1\n[A][Inactive]\nx=2\n[B]\ny=a=b\n";

    #[test]
    fn values_belong_to_their_section() {
        let ini = Ini::new(TEXT);
        assert_eq!(ini.get("A", "x"), Some("1"));
        assert_eq!(ini.get("A][Inactive", "x"), Some("2"));
        assert_eq!(ini.get("B", "y"), Some("a=b"));
        assert_eq!(ini.get("B", "x"), None);
    }
}
