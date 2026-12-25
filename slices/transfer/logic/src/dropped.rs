//! What to do with files that were dropped on a folder, when the user did not
//! say (TRN-08).

use onyx_core::{AbsPath, NonEmpty};
use onyx_platform::clipboard::Intent;

/// Moves within a volume and copies to another one, as file managers do. Files
/// that cannot be looked at are copied, which leaves them where they are.
///
/// Looks at the drives, so it may take long.
#[must_use]
pub fn intent_for(items: &NonEmpty<AbsPath>, into: &AbsPath) -> Intent {
    let mut items = items.iter();
    let near = items.all(|item| onyx_fs::is_on_volume_of(item, into).unwrap_or(false));
    if near { Intent::Move } else { Intent::Copy }
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    #[test]
    fn files_move_only_when_nothing_has_to_be_copied() {
        let tree = Tree::new(&["a = 1", "b = 2", "to/"]);
        let path = |name: &str| AbsPath::parse(tree.at(name)).unwrap();
        let items = |names: &[&str]| NonEmpty::from_items(names.iter().map(|name| path(name)));
        let near = items(&["a", "b"]).unwrap();
        assert_eq!(intent_for(&near, &path("to")), Intent::Move);
        let missing = items(&["a", "gone"]).unwrap();
        assert_eq!(intent_for(&missing, &path("to")), Intent::Copy);
        if let Some(other) = Tree::on_another_volume() {
            assert_eq!(intent_for(&near, &other.path()), Intent::Copy);
        }
    }
}
