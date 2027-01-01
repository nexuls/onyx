//! [`FileTypes`]: which type a file is likely to have, going by its name.
//!
//! Types are written as in web pages and mails, such as `text/x-python`. The
//! table is the `globs2` file of the shared MIME database, which every Linux
//! desktop has. This module only reads its text. Whoever knows where the file
//! lies supplies it.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use self::glob::matches;

mod glob;

/// Whether a pattern such as `*.tar.*` describes a whole name, as a shell understands it.
#[must_use]
pub fn fits_pattern(pattern: &str, name: &str) -> bool {
    matches(pattern, name)
}

/// Patterns of file names, and the types they stand for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileTypes {
    /// `*.C` is C++ while `*.c` is C, so some patterns care about case.
    exact: Patterns,
    /// Everything else, in lower case.
    any_case: Patterns,
}

/// Patterns by how they can be found. Nearly all are endings, and looking those
/// up directly makes a guess cheap enough to be made while drawing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Patterns {
    /// `*.tar.gz`, without the star.
    endings: HashMap<Box<str>, Types>,
    /// `makefile`.
    names: HashMap<Box<str>, Types>,
    /// `readme*` and the like.
    others: Vec<(Box<str>, Types)>,
}

/// The types of one pattern with their weights, best first. There are several
/// when the database cannot tell: a `.ts` file is a program, a translation or a
/// film.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Types(Vec<(u8, Arc<str>)>);

impl Types {
    fn add(&mut self, weight: u8, kind: &Arc<str>) {
        if self.0.iter().all(|(_, known)| known != kind) {
            // Behind its equals, so that the order of the file decides among them.
            let at = self.0.partition_point(|&(other, _)| other >= weight);
            self.0.insert(at, (weight, Arc::clone(kind)));
        }
    }

    /// How much the pattern says about its best type.
    fn weight(&self) -> u8 {
        self.0.first().map_or(0, |&(weight, _)| weight)
    }

    fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|(_, kind)| &**kind)
    }
}

impl FileTypes {
    /// Adds the lines of a `globs2` file. Lines that make no sense are skipped,
    /// because a guess less is no reason to do without all others.
    pub fn read(&mut self, text: &str) {
        for line in text.lines().filter(|line| !line.starts_with('#')) {
            let mut fields = line.split(':');
            let (Some(weight), Some(kind), Some(pattern)) =
                (fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            // `__NOGLOBS__` takes back what another file said. No package uses it.
            let Ok(weight) = weight.parse() else { continue };
            if pattern.is_empty() || pattern == "__NOGLOBS__" || !kind.contains('/') {
                continue;
            }
            let kind = Arc::from(kind);
            if fields.any(|flags| flags.split(',').any(|flag| flag == "cs")) {
                self.exact.add(pattern, weight, &kind);
            } else {
                self.any_case.add(&pattern.to_lowercase(), weight, &kind);
            }
        }
    }

    /// The types a file with this name may have, the likeliest first. Mostly it
    /// is one, and none when the name does not tell.
    pub fn of(&self, name: &str) -> impl Iterator<Item = &str> {
        let exact = self.exact.best(name);
        let any_case = self.any_case.best(&name.to_lowercase());
        let best = match (exact, any_case) {
            (Some(exact), Some(other)) if other.0 > exact.0 => Some(other),
            (exact, other) => exact.or(other),
        };
        best.into_iter().flat_map(|(_, types)| types.iter())
    }

    /// Every type there is a pattern for, sorted.
    #[must_use]
    pub fn all(&self) -> BTreeSet<&str> {
        let patterns = [&self.exact, &self.any_case].into_iter();
        let types = patterns.flat_map(|patterns| {
            let others = patterns.others.iter().map(|(_, types)| types);
            let named = patterns.endings.values().chain(patterns.names.values());
            named.chain(others)
        });
        types.flat_map(Types::iter).collect()
    }
}

/// The weight decides, and among equals the longer pattern, which says more.
type Rank = (u8, usize);

impl Patterns {
    fn add(&mut self, pattern: &str, weight: u8, kind: &Arc<str>) {
        let special = |text: &str| text.contains(['*', '?', '[']);
        let types = match pattern.strip_prefix('*') {
            Some(ending) if !special(ending) => self.endings.entry(ending.into()).or_default(),
            _ if !special(pattern) => self.names.entry(pattern.into()).or_default(),
            _ => {
                let known = self
                    .others
                    .iter()
                    .position(|(other, _)| **other == *pattern);
                let at = known.unwrap_or_else(|| {
                    self.others.push((pattern.into(), Types::default()));
                    self.others.len() - 1
                });
                &mut self.others[at].1
            }
        };
        types.add(weight, kind);
    }

    fn best(&self, name: &str) -> Option<(Rank, &Types)> {
        let endings = name.char_indices().filter_map(|(at, _)| {
            let ending = &name[at..];
            let types = self.endings.get(ending)?;
            Some(((types.weight(), ending.len()), types))
        });
        let whole = self.names.get(name);
        let whole = whole.map(|types| ((types.weight(), name.len()), types));
        let others = self.others.iter();
        let others = others.filter(|(pattern, _)| matches(pattern, name));
        let others = others.map(|(pattern, types)| ((types.weight(), pattern.len()), types));
        endings
            .chain(whole)
            .chain(others)
            .max_by_key(|(rank, _)| *rank)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GLOBS: &str = "\
# made by hand
80:application/vnd.efi.iso:*.iso
50:application/gzip:*.gz
50:application/x-compressed-tar:*.tar.gz
50:text/x-csrc:*.c:cs
50:text/x-csrc:*.c
50:text/x-c++src:*.C:cs
50:text/x-makefile:makefile
10:text/x-makefile:makefile.*
10:text/x-readme:readme*
50:text/markdown:*.md
50:video/mp2t:*.ts
50:text/x-linguist:*.ts
40:text/x-minor:*.ts
nonsense
50:text/x-gone:__NOGLOBS__
";

    fn types(name: &str) -> String {
        let mut types = FileTypes::default();
        types.read(GLOBS);
        types.of(name).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn the_best_pattern_decides() {
        for (name, wanted) in [
            ("disk.ISO", "application/vnd.efi.iso"),
            ("backup.tar.gz", "application/x-compressed-tar"),
            ("notes.gz", "application/gzip"),
            ("Makefile", "text/x-makefile"),
            ("Makefile.old", "text/x-makefile"),
            // The ending weighs more than the start.
            ("README.md", "text/markdown"),
            ("README", "text/x-readme"),
            ("unknown.xyz", ""),
            ("", ""),
        ] {
            assert_eq!(types(name), wanted, "{name}");
        }
    }

    #[test]
    fn case_matters_where_the_database_says_so() {
        assert_eq!(types("main.c"), "text/x-csrc");
        assert_eq!(types("main.C"), "text/x-c++src");
    }

    #[test]
    fn a_name_can_leave_several_types_open() {
        assert_eq!(types("app.ts"), "video/mp2t text/x-linguist text/x-minor");
    }

    #[test]
    fn all_types_are_listed_once() {
        let mut types = FileTypes::default();
        types.read(GLOBS);
        assert_eq!(types.all().len(), 11);
        assert!(!types.all().contains("text/x-gone"));
    }
}
