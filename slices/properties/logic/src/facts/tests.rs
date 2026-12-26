//! Tests of what is known of files, and of changing it for many at once.

use onyx_core::{GroupId, PermissionBit, Right, UserId, Who};
use onyx_platform::apps::NoApps;
use onyx_testkit::Tree;

use super::*;
use crate::{Draft, Warning};

fn facts(tree: &Tree, names: &[&str]) -> Facts {
    let items = names
        .iter()
        .map(|name| AbsPath::parse(tree.at(name)).unwrap());
    Facts::read(&NonEmpty::from_items(items).unwrap(), &NoApps).unwrap()
}

fn tree() -> Tree {
    let tree = Tree::new(&["a = 123", "b = 12", "folder/c = 1"]);
    tree.link("link", "a");
    for (name, mode) in [("a", 0o644), ("b", 0o600), ("folder", 0o755)] {
        tree.chmod(name, mode);
    }
    tree
}

#[test]
fn many_files_are_put_together() {
    let tree = tree();
    let files = facts(&tree, &["a", "b", "link", "gone"]);
    assert_eq!((files.missing, files.single()), (1, None));
    assert_eq!(files.size(), Some(ByteSize::new(5)));
    assert_eq!(files.folder(), Shared::Same(tree.path()));
    assert_eq!(files.paths().count(), 3);
    let kinds = files.kinds();
    assert_eq!((kinds.files, kinds.folders, kinds.links), (2, 0, 1));
    assert_eq!(files.editable(), Editable::Partly);

    let spread = facts(&tree, &["a", "folder", "folder/c"]);
    assert_eq!((spread.folder(), spread.size()), (Shared::Mixed, None));
    assert_eq!(spread.editable(), Editable::Yes);
    assert_eq!(facts(&tree, &["link"]).editable(), Editable::OnlyLinks);
}

#[test]
fn nothing_at_all_is_an_error() {
    let gone = AbsPath::parse(tree().at("gone")).unwrap();
    let read = Facts::read(&NonEmpty::one(gone), &NoApps);
    assert!(matches!(read, Err(ChangeError::Missing)));
}

#[test]
fn files_of_others_can_only_be_looked_at() {
    let tree = tree();
    let mut facts = facts(&tree, &["a"]);
    facts.accounts = Accounts::new([], [], UserId(u32::MAX - 1), Vec::new());
    assert_eq!(facts.editable(), Editable::NotOwner);
}

#[test]
fn a_draft_changes_only_what_was_touched() {
    let tree = tree();
    let mut draft = Draft::new(&facts(&tree, &["a", "b", "folder", "link"]));
    assert_eq!(draft.edit(), None);
    let read = PermissionBit::Allow(Who::Group, Right::Read);
    draft.files.as_mut().unwrap().press(read);
    let edit = draft.edit().unwrap();
    assert_eq!(edit.chosen.files.wanted(read), Some(true));
    assert!(edit.chosen.folders.is_nothing() && edit.inside.is_none());

    // Going inside alone changes nothing yet.
    let mut draft = Draft::new(&facts(&tree, &["folder"]));
    assert_eq!(draft.files, None);
    draft.go_inside(true);
    assert_eq!(draft.edit(), None);
    draft.group = Some(GroupId(1));
    assert!(draft.edit().unwrap().inside.is_some());
}

#[test]
fn what_is_often_a_mistake_is_said() {
    let tree = tree();
    let mut draft = Draft::new(&facts(&tree, &["folder"]));
    draft.go_inside(true);
    assert_eq!(draft.warnings(), []);
    let (files, folders) = draft.inside.as_mut().unwrap();
    // The mistake of `chmod -R 644`, and its opposite.
    folders.write_octal("644").unwrap();
    files.write_octal("777").unwrap();
    let all = [
        Warning::ClosesFolders,
        Warning::OpenToAll,
        Warning::RunsEverything,
    ];
    assert_eq!(draft.warnings(), all);
}
