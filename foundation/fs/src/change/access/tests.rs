//! Tests of changing permissions, on real files of whoever runs them.

use std::os::unix::fs::MetadataExt as _;

use onyx_core::{
    AccessRules, GroupId, PermissionBit, Permissions, PermissionsEdit, Right, UserId, Who,
};
use onyx_testkit::Tree;

use super::*;

fn path(tree: &Tree, name: &str) -> AbsPath {
    AbsPath::parse(tree.at(name)).unwrap()
}

fn exactly(mode: u32) -> PermissionsEdit {
    PermissionsEdit::exactly(Permissions::from_mode(mode))
}

/// The same rules for what is chosen and for what is in it.
fn everywhere(files: PermissionsEdit, folders: PermissionsEdit) -> AccessEdit {
    let chosen = AccessRules { files, folders };
    AccessEdit {
        chosen,
        inside: Some(chosen),
        ..AccessEdit::default()
    }
}

fn change(tree: &Tree, names: &[&str], edit: &AccessEdit) -> AccessReport {
    let items = NonEmpty::from_items(names.iter().map(|name| path(tree, name))).unwrap();
    change_access(&items, edit, &mut |_| ControlFlow::Continue(()))
}

fn mode(tree: &Tree, name: &str) -> u32 {
    let found = std::fs::symlink_metadata(tree.at(name)).unwrap();
    found.mode() & 0o7777
}

fn undo(report: &AccessReport) {
    for change in report.changed.iter().rev() {
        restore_access(change).unwrap();
    }
}

fn is_root() -> bool {
    rustix::process::geteuid().is_root()
}

#[test]
fn files_and_folders_follow_rules_of_their_own() {
    let tree = Tree::new(&["a/b/c = 1", "a/run = 2", "other = 3"]);
    for (name, mode) in [
        ("a", 0o755),
        ("a/b", 0o755),
        ("a/b/c", 0o644),
        ("a/run", 0o755),
    ] {
        tree.chmod(name, mode);
    }
    let others = mode(&tree, "other");
    let report = change(&tree, &["a"], &everywhere(exactly(0o640), exactly(0o750)));
    assert!(report.failed.is_empty() && !report.stopped, "{report:?}");
    let modes = ["a", "a/b", "a/b/c", "a/run"].map(|name| mode(&tree, name));
    assert_eq!(modes, [0o750, 0o750, 0o640, 0o640]);
    assert_eq!(mode(&tree, "other"), others);

    undo(&report);
    let modes = ["a", "a/b", "a/b/c", "a/run"].map(|name| mode(&tree, name));
    assert_eq!(modes, [0o755, 0o755, 0o644, 0o755]);
}

#[test]
fn what_is_inside_stays_unless_it_is_asked_for() {
    let tree = Tree::new(&["a/b = 1"]);
    let before = mode(&tree, "a/b");
    let edit = AccessEdit {
        inside: None,
        ..everywhere(exactly(0o600), exactly(0o700))
    };
    let report = change(&tree, &["a"], &edit);
    assert_eq!((report.changed.len(), mode(&tree, "a")), (1, 0o700));
    assert_eq!(mode(&tree, "a/b"), before);
}

#[test]
fn a_folder_can_be_closed_and_opened_with_all_it_holds() {
    let tree = Tree::new(&["a/b/c = 1"]);
    let closed = change(&tree, &["a"], &everywhere(exactly(0), exactly(0)));
    assert!(closed.failed.is_empty(), "{closed:?}");
    assert_eq!((closed.changed.len(), mode(&tree, "a")), (3, 0));

    let opened = change(&tree, &["a"], &everywhere(exactly(0o600), exactly(0o700)));
    assert!(opened.failed.is_empty(), "{opened:?}");
    let modes = ["a", "a/b", "a/b/c"].map(|name| mode(&tree, name));
    assert_eq!(modes, [0o700, 0o700, 0o600]);

    // Back to closed, and from there to what it was at first.
    undo(&opened);
    assert_eq!(mode(&tree, "a"), 0);
    undo(&closed);
    assert_ne!(mode(&tree, "a/b/c"), 0);
}

#[test]
fn links_are_never_followed() {
    let tree = Tree::new(&["outside/keep = 1", "a/"]);
    tree.chmod("outside", 0o755);
    tree.chmod("outside/keep", 0o644);
    tree.link("a/folder", "../outside");
    tree.link("a/file", "../outside/keep");
    tree.link("a/broken", "nowhere");
    tree.link("a/loop", "loop");
    tree.link("link", "outside");
    let report = change(
        &tree,
        &["a", "link"],
        &everywhere(exactly(0), exactly(0o700)),
    );
    // The chosen link is named, since nothing happened to it.
    assert!(
        matches!(&report.failed[..], [(link, ChangeError::Link)] if *link == path(&tree, "link")),
        "{report:?}"
    );
    assert_eq!(mode(&tree, "outside"), 0o755);
    assert_eq!(mode(&tree, "outside/keep"), 0o644);
}

#[test]
fn differences_that_nobody_touched_stay() {
    let tree = Tree::new(&["a", "b"]);
    tree.chmod("a", 0o4711);
    tree.chmod("b", 0o604);
    let read = PermissionBit::Allow(Who::Group, Right::Read);
    let files = PermissionsEdit::default().with(read, Some(true));
    let report = change(&tree, &["a", "b"], &everywhere(files, files));
    assert!(report.failed.is_empty(), "{report:?}");
    assert_eq!((mode(&tree, "a"), mode(&tree, "b")), (0o4751, 0o644));
    // Nothing is left to do, so nothing is written down.
    let again = change(&tree, &["a", "b"], &everywhere(files, files));
    assert!(again.changed.is_empty() && again.failed.is_empty());
}

#[test]
fn a_missing_file_is_named_and_the_rest_goes_on() {
    use std::os::unix::ffi::OsStrExt as _;
    let tree = Tree::new(&["a", "b"]);
    // The file system of macOS refuses names that are not text.
    let odd: &[u8] = if cfg!(target_vendor = "apple") {
        "odd ä".as_bytes()
    } else {
        b"\xff\xfe"
    };
    let odd = std::ffi::OsStr::from_bytes(odd);
    std::fs::File::create_new(tree.at("").join(odd)).unwrap();
    let long = "x".repeat(255);
    tree.write(&long, "");
    let items = [
        path(&tree, "gone"),
        path(&tree, "a"),
        AbsPath::parse(tree.at("").join(odd)).unwrap(),
        path(&tree, &long),
    ];
    let items = NonEmpty::from_items(items).unwrap();
    let edit = everywhere(exactly(0o600), exactly(0o700));
    let report = change_access(&items, &edit, &mut |_| ControlFlow::Continue(()));
    assert!(matches!(&report.failed[..], [(_, ChangeError::Missing)]));
    assert_eq!(report.changed.len(), 3);
}

#[test]
fn it_can_be_stopped_and_what_was_done_is_known() {
    let tree = Tree::new(&["a/1", "a/2", "a/3"]);
    let items = NonEmpty::one(path(&tree, "a"));
    let mut left = 3;
    let edit = everywhere(exactly(0o600), exactly(0o700));
    let report = change_access(&items, &edit, &mut |_| {
        left -= 1;
        if left == 0 {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    });
    assert!(report.stopped);
    assert_eq!(report.changed.len(), 1, "the folder itself comes last");
}

#[test]
fn undo_leaves_what_changed_since() {
    let tree = Tree::new(&["a", "b"]);
    let report = change(&tree, &["a", "b"], &everywhere(exactly(0o600), exactly(0)));
    tree.chmod("a", 0o640);
    tree.remove("b");
    tree.write("b", "another one");
    tree.chmod("b", 0o600);
    for change in &report.changed {
        let restored = restore_access(change);
        // A file system may give the number of a deleted file to the next one.
        assert!(
            matches!(restored, Err(ChangeError::Changed)) || change.path == path(&tree, "b"),
            "{restored:?}"
        );
    }
    assert_eq!(mode(&tree, "a"), 0o640);
}

#[test]
fn only_an_administrator_gives_files_away() {
    if is_root() {
        return;
    }
    let tree = Tree::new(&["a"]);
    let user = AccessEdit {
        user: Some(UserId(0)),
        ..AccessEdit::default()
    };
    let report = change(&tree, &["a"], &user);
    assert!(matches!(
        &report.failed[..],
        [(_, ChangeError::NotAdministrator)]
    ));
    // On macOS it is a link.
    let etc = std::path::Path::new("/etc").canonicalize().unwrap();
    let system = NonEmpty::one(AbsPath::parse(etc).unwrap());
    let edit = AccessEdit {
        inside: None,
        ..everywhere(exactly(0o600), exactly(0o700))
    };
    let report = change_access(&system, &edit, &mut |_| ControlFlow::Continue(()));
    assert!(matches!(&report.failed[..], [(_, ChangeError::NotOwner)]));
}

#[test]
fn a_file_goes_to_another_group_of_its_owner_and_back() {
    let tree = Tree::new(&["a"]);
    let group = |tree: &Tree| std::fs::metadata(tree.at("a")).unwrap().gid();
    let before = group(&tree);
    let groups = rustix::process::getgroups().unwrap();
    let Some(other) = groups.iter().map(|id| id.as_raw()).find(|id| *id != before) else {
        return;
    };
    let edit = AccessEdit {
        group: Some(GroupId(other)),
        ..AccessEdit::default()
    };
    let report = change(&tree, &["a"], &edit);
    assert!(report.failed.is_empty(), "{report:?}");
    assert_eq!(group(&tree), other);
    undo(&report);
    assert_eq!(group(&tree), before);
}
