//! Tests of copying one file.

use onyx_testkit::Tree;

use super::*;
#[cfg(unix)]
use crate::copy_link;

fn path(tree: &Tree, name: &str) -> AbsPath {
    AbsPath::parse(tree.at(name)).unwrap()
}

fn copy(tree: &Tree, from: &str, to: &str) -> Result<Copied, ChangeError> {
    let mut go_on = |_| ControlFlow::Continue(());
    copy_file(
        &path(tree, from),
        &path(tree, to),
        Copying::ToRemove,
        &mut go_on,
    )
}

fn names(tree: &Tree) -> Vec<String> {
    let entries = fs::read_dir(tree.path().as_path()).unwrap();
    let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
    let mut names: Vec<_> = names.collect();
    names.sort();
    names
}

#[test]
fn the_copy_is_the_same_and_keeps_its_time() {
    let tree = Tree::new(&[]);
    let content = "onyx ".repeat(2_000_000);
    tree.write("a", &content);
    let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
    let file = OpenOptions::new().write(true).open(tree.at("a")).unwrap();
    file.set_modified(old).unwrap();
    let mut seen = 0;
    let copied = copy_file(
        &path(&tree, "a"),
        &path(&tree, "b"),
        Copying::ToKeep,
        &mut |bytes| {
            seen += bytes;
            ControlFlow::Continue(())
        },
    );
    let copied = copied.unwrap();
    assert_eq!(seen, content.len() as u64);
    assert_eq!(copied.target.modified(), Some(old));
    assert!(copied.kept_all);
    assert_eq!(fs::read_to_string(tree.at("b")).unwrap(), content);
}

#[test]
fn a_taken_name_is_left_alone() {
    let tree = Tree::new(&["a = 1", "b = 2", "folder/"]);
    for name in ["b", "folder", "a"] {
        assert!(matches!(copy(&tree, "a", name), Err(ChangeError::Exists)));
    }
    assert_eq!(names(&tree), ["a", "b", "folder"]);
    assert_eq!(fs::read_to_string(tree.at("b")).unwrap(), "2");
}

#[test]
fn a_name_that_is_taken_while_copying_is_left_alone() {
    let tree = Tree::new(&["a = 1"]);
    let result = copy_file(
        &path(&tree, "a"),
        &path(&tree, "b"),
        Copying::ToKeep,
        &mut |_| {
            tree.write("b", "another program");
            ControlFlow::Continue(())
        },
    );
    assert!(matches!(result, Err(ChangeError::Exists)));
    assert_eq!(names(&tree), ["a", "b"]);
    let content = fs::read_to_string(tree.at("b")).unwrap();
    assert_eq!(content, "another program");
}

#[test]
fn stopping_leaves_no_part() {
    let tree = Tree::new(&["a = 1"]);
    let result = copy_file(
        &path(&tree, "a"),
        &path(&tree, "b"),
        Copying::ToKeep,
        &mut |_| ControlFlow::Break(()),
    );
    assert!(matches!(result, Err(ChangeError::Stopped)));
    assert_eq!(names(&tree), ["a"]);
}

#[test]
fn a_source_that_changes_is_not_ready_to_be_removed() {
    let tree = Tree::new(&["a = 1"]);
    let result = copy_file(
        &path(&tree, "a"),
        &path(&tree, "b"),
        Copying::ToRemove,
        &mut |_| {
            tree.write("a", "more");
            ControlFlow::Continue(())
        },
    );
    assert!(matches!(result, Err(ChangeError::Changed)));
    assert_eq!(names(&tree), ["a"]);
}

#[cfg(unix)]
#[test]
fn permissions_are_kept_without_running_as_the_owner() {
    use std::os::unix::fs::MetadataExt as _;
    let tree = Tree::new(&["a = 1"]);
    tree.chmod("a", 0o4551);
    assert!(copy(&tree, "a", "b").unwrap().kept_all);
    assert_eq!(fs::metadata(tree.at("b")).unwrap().mode() & 0o7777, 0o551);
    tree.chmod("a", 0o000);
    assert!(matches!(copy(&tree, "a", "c"), Err(ChangeError::Denied)));
}

#[cfg(unix)]
#[test]
fn links_are_copied_as_links_and_pipes_are_refused() {
    let tree = Tree::new(&["a = 1"]);
    tree.link("broken", "no/where");
    copy_link(&path(&tree, "broken"), &path(&tree, "copy")).unwrap();
    assert_eq!(
        fs::read_link(tree.at("copy")).unwrap().to_str(),
        Some("no/where")
    );
    let taken = copy_link(&path(&tree, "broken"), &path(&tree, "a"));
    assert!(matches!(taken, Err(ChangeError::Exists)));

    let socket = std::os::unix::net::UnixListener::bind(tree.at("socket")).unwrap();
    for name in ["socket", "broken"] {
        assert!(matches!(
            copy(&tree, name, "new"),
            Err(ChangeError::Special)
        ));
    }
    drop(socket);
}

#[cfg(target_os = "linux")]
#[test]
fn tags_are_kept_and_generated_files_are_read() {
    use rustix::fs::{XattrFlags, getxattr, setxattr};
    let tree = Tree::new(&["a = 1"]);
    let tag = "user.xdg.tags";
    // Not every volume that holds temporary files has tags.
    if setxattr(tree.at("a"), tag, b"red", XattrFlags::empty()).is_ok() {
        copy(&tree, "a", "b").unwrap();
        let mut value = [0; 8];
        let length = getxattr(tree.at("b"), tag, &mut value[..]).unwrap();
        assert_eq!(&value[..length], b"red");
    }
    // The kernel says that these are empty.
    let version = AbsPath::parse("/proc/version").unwrap();
    let mut go_on = |_| ControlFlow::Continue(());
    copy_file(&version, &path(&tree, "v"), Copying::ToKeep, &mut go_on).unwrap();
    assert!(
        fs::read_to_string(tree.at("v"))
            .unwrap()
            .starts_with("Linux")
    );
}
