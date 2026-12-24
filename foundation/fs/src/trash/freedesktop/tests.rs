//! Tests of the trash. None of them touches the real one.

use onyx_testkit::Tree;

use super::*;

fn path(tree: &Tree, name: &str) -> AbsPath {
    AbsPath::parse(tree.at(name)).unwrap()
}

fn trash(tree: &Tree) -> Trash {
    Trash::new(Some(path(tree, "home/Trash")))
}

#[test]
fn items_come_back_as_they_were() {
    let tree = Tree::new(&["a.txt = 1", "folder/b = 2"]);
    let trash = trash(&tree);
    for name in ["a.txt", "folder"] {
        let item = trash.put(&path(&tree, name)).unwrap().unwrap();
        assert!(!tree.at(name).exists());
        let info = fs::read_to_string(item.info.as_path()).unwrap();
        let line = format!("Path={}\n", percent_encode(&tree.at(name)));
        assert!(
            info.starts_with("[Trash Info]\n") && info.contains(&line),
            "{info}"
        );
        item.restore().unwrap();
        assert!(tree.at(name).exists() && !item.info.as_path().exists());
    }
    assert_eq!(fs::read_to_string(tree.at("folder/b")).unwrap(), "2");
}

#[test]
fn items_with_the_same_name_live_beside_each_other() {
    let tree = Tree::new(&["x/a.txt = 1", "y/a.txt = 2"]);
    // A file without a description, left by another program.
    tree.write("home/Trash/files/a.txt", "other");
    let trash = trash(&tree);
    let items = ["x/a.txt", "y/a.txt"].map(|name| trash.put(&path(&tree, name)).unwrap());
    for item in items.into_iter().flatten().rev() {
        item.restore().unwrap();
    }
    assert_eq!(fs::read_to_string(tree.at("x/a.txt")).unwrap(), "1");
    assert_eq!(fs::read_to_string(tree.at("y/a.txt")).unwrap(), "2");
    let other = fs::read_to_string(tree.at("home/Trash/files/a.txt"));
    assert_eq!(other.unwrap(), "other");
}

#[test]
fn restoring_replaces_nothing() {
    let tree = Tree::new(&["a = old"]);
    let item = trash(&tree).put(&path(&tree, "a")).unwrap().unwrap();
    tree.write("a", "new");
    assert!(matches!(item.restore(), Err(ChangeError::Exists)));
    assert_eq!(fs::read_to_string(tree.at("a")).unwrap(), "new");
    assert_eq!(fs::read_to_string(item.file.as_path()).unwrap(), "old");
}

#[test]
fn links_and_strange_names_can_be_thrown_away() {
    use std::os::unix::ffi::OsStrExt as _;
    let tree = Tree::new(&["target = 1"]);
    tree.link("link", "target");
    let strange = tree
        .path()
        .join(&EntryName::parse(std::ffi::OsStr::from_bytes(b"\xff")).unwrap());
    fs::write(strange.as_path(), "").unwrap();
    let long = path(&tree, &"ä".repeat(127));
    fs::write(long.as_path(), "").unwrap();
    let trash = trash(&tree);
    for item in [path(&tree, "link"), strange, long] {
        let trashed = trash.put(&item).unwrap().unwrap();
        assert!(fs::symlink_metadata(item.as_path()).is_err());
        trashed.restore().unwrap();
        assert!(fs::symlink_metadata(item.as_path()).is_ok());
    }
    assert!(tree.at("target").exists());
}

#[test]
fn a_missing_item_leaves_no_description() {
    let tree = Tree::new(&["locked/a = 1"]);
    let trash = trash(&tree);
    let gone = trash.put(&path(&tree, "gone"));
    assert!(matches!(gone, Err(ChangeError::Missing)));
    tree.chmod("locked", 0o500);
    let denied = trash.put(&path(&tree, "locked/a"));
    tree.chmod("locked", 0o700);
    assert!(matches!(denied, Err(ChangeError::Denied)));
    assert!(tree.at("locked/a").exists());
    let info = fs::read_dir(tree.at("home/Trash/info")).unwrap();
    assert_eq!(info.count(), 0);
}

#[test]
fn other_volumes_describe_paths_from_their_top() {
    let tree = Tree::new(&["disk/folder/a b = 1", "disk/.Trash-1/"]);
    let place = Place {
        folder: tree.at("disk/.Trash-1"),
        top: Some(tree.path().as_path().canonicalize().unwrap().join("disk")),
    };
    prepare(&place.folder).unwrap();
    let item = path(&tree, "disk/folder/a b");
    let trashed = put_into(&place, &item, &Stamp::of(&item).unwrap()).unwrap();
    let info = fs::read_to_string(trashed.info.as_path()).unwrap();
    assert!(info.contains("\nPath=folder/a%20b\n"), "{info}");
}

#[test]
fn a_link_in_place_of_a_trash_is_not_trusted() {
    let tree = Tree::new(&["elsewhere/"]);
    tree.link("trash", "elsewhere");
    assert!(prepare(&tree.at("trash")).is_err());
}

#[test]
fn a_trash_that_cannot_be_used_keeps_nothing() {
    let tree = Tree::new(&["a = 1", "home/Trash = not a folder"]);
    let put = trash(&tree).put(&path(&tree, "a"));
    assert!(matches!(put, Err(ChangeError::NoTrash)), "{put:?}");
    assert!(tree.at("a").exists());
}
