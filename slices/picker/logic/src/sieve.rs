//! [`Sieve`]: lets only files through that the other program can open.

use std::sync::Arc;

use onyx_core::{EntryName, fits_pattern};
use onyx_platform::file_chooser::{FileFilter, FilterRule, KnownTypes};

/// One filter, ready to be asked about many files.
pub struct Sieve {
    /// In small letters. Programs write `*.png` and mean `PHOTO.PNG` as well.
    patterns: Vec<String>,
    types: Vec<Type>,
    known: Arc<KnownTypes>,
}

enum Type {
    /// `image/png`.
    One(String),
    /// `image/*`, without the star.
    Group(String),
}

impl Sieve {
    /// Prepares a filter.
    #[must_use]
    pub fn new(filter: &FileFilter, known: Arc<KnownTypes>) -> Self {
        let (mut patterns, mut types) = (Vec::new(), Vec::new());
        for rule in &filter.rules {
            match rule {
                FilterRule::Name(pattern) => patterns.push(pattern.to_lowercase()),
                FilterRule::Type(kind) => types.push(match kind.strip_suffix('*') {
                    Some(group) => Type::Group(group.to_owned()),
                    None => Type::One(known.plain(kind).to_owned()),
                }),
            }
        }
        Self {
            patterns,
            types,
            known,
        }
    }

    /// Whether a file with this name fits.
    #[must_use]
    pub fn accepts(&self, name: &EntryName) -> bool {
        let name = name.display().to_string();
        let small = name.to_lowercase();
        if self.patterns.iter().any(|it| fits_pattern(it, &small)) {
            return true;
        }
        if self.types.is_empty() {
            return false;
        }
        // Every file is one, also those of which nothing is known.
        let everything = ["", "*/", "application/octet-stream"];
        let kinds = self.known.of(&name);
        self.types.iter().any(|wanted| match wanted {
            Type::One(one) => everything.contains(&one.as_str()) || kinds.contains(one),
            Type::Group(group) => {
                everything.contains(&group.as_str())
                    || kinds.iter().any(|kind| kind.starts_with(group))
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sieve(rules: Vec<FilterRule>) -> Sieve {
        let title = String::new();
        Sieve::new(&FileFilter { title, rules }, Arc::new(KnownTypes::read()))
    }

    fn accepts(sieve: &Sieve, name: &str) -> bool {
        sieve.accepts(&EntryName::parse(name).unwrap())
    }

    #[test]
    fn patterns_do_not_care_about_case() {
        let images = sieve(vec![
            FilterRule::Name("*.PNG".into()),
            FilterRule::Name("*.[jJ][pP][gG]".into()),
        ]);
        for (name, fits) in [
            ("a.png", true),
            ("A.PNG", true),
            ("b.Jpg", true),
            ("png", false),
        ] {
            assert_eq!(accepts(&images, name), fits, "{name}");
        }
    }

    #[test]
    fn everything_fits_what_stands_for_everything() {
        for rule in ["*/*", "application/octet-stream"] {
            let all = sieve(vec![FilterRule::Type(rule.into())]);
            assert!(accepts(&all, "nobody knows"), "{rule}");
        }
        assert!(accepts(&sieve(vec![FilterRule::Name("*".into())]), "a"));
    }

    // Other systems have no such list, and neither do all computers that only build.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "needs the shared MIME database"]
    fn types_count_with_all_that_they_are() {
        let images = sieve(vec![FilterRule::Type("image/*".into())]);
        assert!(accepts(&images, "a.png") && !accepts(&images, "a.txt"));
        // A script is a text as well.
        let texts = sieve(vec![FilterRule::Type("text/plain".into())]);
        assert!(accepts(&texts, "a.py") && !accepts(&texts, "a.png"));
    }
}
