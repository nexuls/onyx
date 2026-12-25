//! Counts what is in a folder, without looking at any of it.

use std::fs;

use onyx_core::{AbsPath, Children, EntryName};

use crate::read::is_found_hidden;

/// Asking whether to go on costs more than counting an entry.
const CHECK_EVERY: usize = 256;

/// How many entries a folder has. `None` when it cannot be read, or when
/// `goes_on` said no.
#[must_use]
pub fn count_children(folder: &AbsPath, goes_on: impl Fn() -> bool) -> Option<Children> {
    let mut children = Children::default();
    for (position, found) in fs::read_dir(folder.as_path()).ok()?.enumerate() {
        if position.is_multiple_of(CHECK_EVERY) && !goes_on() {
            return None;
        }
        let found = found.ok()?;
        // As in a listing, which leaves these out.
        let Ok(name) = EntryName::parse(found.file_name()) else {
            continue;
        };
        if is_found_hidden(&name, &found) {
            children.hidden += 1;
        } else {
            children.plain += 1;
        }
    }
    Some(children)
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    #[test]
    fn only_what_is_directly_inside_counts() {
        let tree = Tree::new(&["a", "docs/one", "docs/two"]);
        let count = |path| count_children(&path, || true);
        let children = count(tree.path()).unwrap();
        assert_eq!((children.plain, children.hidden), (2, 0));
        assert_eq!(count(AbsPath::parse(tree.at("a")).unwrap()), None);
        assert_eq!(count_children(&tree.path(), || false), None);
    }

    #[test]
    #[cfg(unix)]
    fn hidden_entries_are_counted_apart() {
        let tree = Tree::new(&["a", ".b", ".c/"]);
        let children = count_children(&tree.path(), || true).unwrap();
        assert_eq!((children.plain, children.hidden), (1, 2));
    }
}
