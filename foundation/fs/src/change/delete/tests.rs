//! Tests of deleting for good.

use onyx_testkit::Tree;

use super::*;

fn path(tree: &Tree, name: &str) -> AbsPath {
    AbsPath::parse(tree.at(name)).unwrap()
}

fn delete_all(tree: &Tree, names: &[&str]) -> Deleted {
    let items = NonEmpty::from_items(names.iter().map(|name| path(tree, name))).unwrap();
    let confirmed = ConfirmedDelete::by_the_user(items);
    delete(&confirmed, &mut || ControlFlow::Continue(()))
}

#[test]
fn everything_inside_goes_and_nothing_else() {
    let tree = Tree::new(&["a/b/c = 1", "a/d = 2", "keep = 3", "file = 4"]);
    let deleted = delete_all(&tree, &["a", "file"]);
    assert_eq!((deleted.count, deleted.failed.len()), (5, 0));
    assert!(tree.at("keep").exists() && !tree.at("a").exists());
}

#[cfg(unix)]
#[test]
fn links_go_but_not_what_they_lead_to() {
    let tree = Tree::new(&["outside/keep = 1", "a/"]);
    tree.link("a/folder", "../outside");
    tree.link("a/file", "../outside/keep");
    tree.link("a/broken", "nowhere");
    tree.link("a/loop", "loop");
    tree.link("link", "outside");
    let deleted = delete_all(&tree, &["a", "link"]);
    assert!(deleted.failed.is_empty(), "{deleted:?}");
    assert!(tree.at("outside/keep").exists() && !tree.at("link").is_symlink());
}

#[cfg(unix)]
#[test]
fn one_failure_is_named_and_the_rest_goes() {
    let tree = Tree::new(&["a/locked/x = 1", "a/b = 2"]);
    tree.chmod("a/locked", 0o500);
    let deleted = delete_all(&tree, &["a", "gone"]);
    tree.chmod("a/locked", 0o700);
    let failed: Vec<_> = deleted
        .failed
        .iter()
        .map(|(path, _)| path.clone())
        .collect();
    assert_eq!(failed, [path(&tree, "a/locked/x"), path(&tree, "gone")]);
    assert!(tree.at("a/locked/x").exists() && !tree.at("a/b").exists());
}

#[cfg(windows)]
#[test]
fn links_to_folders_go_but_not_what_they_lead_to() {
    use std::os::windows::fs::symlink_dir;

    let tree = Tree::new(&["outside/keep = 1", "a/b = 2"]);
    // Only administrators and developers may make links.
    if symlink_dir(tree.at("outside"), tree.at("a/link")).is_err() {
        return;
    }
    let deleted = delete_all(&tree, &["a"]);
    assert_eq!((deleted.count, deleted.failed.len()), (3, 0), "{deleted:?}");
    assert!(tree.at("outside/keep").exists() && !tree.at("a").exists());
}

#[test]
fn it_can_be_stopped() {
    let tree = Tree::new(&["a/1", "a/2", "a/3", "b"]);
    let items = ["a", "b"].map(|name| path(&tree, name));
    let confirmed = ConfirmedDelete::by_the_user(NonEmpty::from_items(items).unwrap());
    let deleted = delete(&confirmed, &mut || ControlFlow::Break(()));
    assert_eq!(deleted.failed.len(), 1);
    assert!(tree.at("b").exists() && tree.at("a").exists());
}

#[test]
fn a_moved_file_goes_only_if_it_did_not_change() {
    let tree = Tree::new(&["a = 1", "folder/x"]);
    let file = path(&tree, "a");
    let stamp = Stamp::of(&file).unwrap();
    tree.write("a", "new text");
    let result = remove_moved_file(&file, &stamp);
    assert!(matches!(result, Err(ChangeError::Changed)));
    remove_moved_file(&file, &Stamp::of(&file).unwrap()).unwrap();
    assert!(!tree.at("a").exists());
    let full = remove_empty_folder(&path(&tree, "folder"));
    assert!(matches!(full, Err(ChangeError::Exists)));
}
