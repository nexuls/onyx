//! Tests of listing the trash.

use onyx_core::Category;
use onyx_testkit::Tree;

use super::*;

fn path(tree: &Tree, name: &str) -> AbsPath {
    AbsPath::parse(tree.at(name)).unwrap()
}

fn list(trash: &Trash, tops: &[AbsPath]) -> Vec<TrashEntry> {
    let folders = trash.folders(tops);
    let lists = folders.iter().flat_map(|folder| folder.list().unwrap());
    lists.collect()
}

#[test]
fn what_was_thrown_away_is_listed_and_comes_back() {
    let tree = Tree::new(&["photo ü.jpg = 123", "folder/a = 1", "x/photo ü.jpg = 4"]);
    let trash = Trash::new(Some(path(&tree, "home/Trash")));
    assert!(trash.folders(&[]).is_empty(), "looking must not make it");
    for name in ["photo ü.jpg", "folder", "x/photo ü.jpg"] {
        trash.put(&path(&tree, name)).unwrap();
    }
    let mut found = list(&trash, &[]);
    found.sort_by_key(|found| found.item.original().clone());
    let originals: Vec<_> = found
        .iter()
        .map(|found| found.item.original().clone())
        .collect();
    let wanted = ["folder", "photo ü.jpg", "x/photo ü.jpg"].map(|name| path(&tree, name));
    assert_eq!(originals, wanted);
    // Both have their own name, although one had to give it up in the trash.
    assert_eq!(found[1].entry.name, found[2].entry.name);
    assert_eq!(found[1].entry.category, Category::Image);
    let deleted = found[0].deleted.unwrap();
    assert!(deleted.elapsed().unwrap().as_secs() < 5, "{deleted:?}");
    for found in found {
        found.item.restore().unwrap();
    }
    assert!(tree.at("x/photo ü.jpg").exists() && tree.at("folder/a").exists());
    assert_eq!(list(&trash, &[]).len(), 0);
}

#[test]
fn each_volume_has_its_own() {
    let user = rustix::process::getuid().as_raw();
    let own = format!("disk/.Trash-{user}");
    let tree = Tree::new(&[&format!("{own}/files/a = 1")]);
    let info = format!("{own}/info/a.trashinfo");
    tree.write(
        &info,
        "[Trash Info]\nPath=docs/a%20b\nDeletionDate=2026-02-03T04:05:06\n",
    );
    // The same volume again, and one without a trash.
    let tops = ["disk", "disk", "elsewhere"].map(|name| path(&tree, name));
    let found = list(&Trash::new(None), &tops);
    assert_eq!(found.len(), 1);
    assert_eq!(*found[0].item.original(), path(&tree, "disk/docs/a b"));
}

#[test]
fn descriptions_that_lie_are_not_believed() {
    let top = Path::new("/media/stick");
    let original = |text: &str, top| parse(text, top).map(|(path, _)| path);
    let wanted = AbsPath::parse("/media/stick/a").unwrap();
    assert_eq!(
        original("[Trash Info]\nPath=a\nPath=b", Some(top)),
        Some(wanted)
    );
    for text in [
        "",
        "Path=a",
        "[Trash Info]\nDeletionDate=2026-02-03T04:05:06",
        "[Trash Info]\n[Other]\nPath=a",
        "[Trash Info]\nPath=../../home/me/a",
        "[Trash Info]\nPath=%2e%2e/a",
        "[Trash Info]\nPath=%zz",
    ] {
        assert_eq!(original(text, Some(top)), None, "{text}");
    }
    // Without a volume to start from, only a whole path says enough.
    assert_eq!(original("[Trash Info]\nPath=a", None), None);
    // A broken date is no reason to hide a file.
    let (_, date) = parse("[Trash Info]\nPath=/a\nDeletionDate=yesterday", None).unwrap();
    assert_eq!(date, None);
}

#[test]
fn a_link_inside_a_trash_is_not_followed() {
    let tree = Tree::new(&["mine/a = 1", "Trash/info/"]);
    tree.write("Trash/info/a.trashinfo", "[Trash Info]\nPath=/a\n");
    tree.link("Trash/files", "../mine");
    let trash = Trash::new(Some(path(&tree, "Trash")));
    assert_eq!(list(&trash, &[]).len(), 0);
}
