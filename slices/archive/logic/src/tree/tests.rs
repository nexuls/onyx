//! Trees out of lists, as archives have them.

use onyx_core::NonEmpty;

use super::*;

fn entry(path: &str, kind: Kind) -> Entry {
    Entry {
        path: ArchivePath::parse(path.as_bytes()).unwrap(),
        kind,
        modified: None,
        permissions: None,
        locked: false,
    }
}

fn file(path: &str, size: u64) -> Entry {
    let size = Some(ByteSize::new(size));
    entry(path, Kind::File { size })
}

fn tree(entries: impl IntoIterator<Item = Entry>) -> Tree {
    let mut tree = Tree::default();
    entries.into_iter().for_each(|entry| tree.add(entry));
    tree
}

fn paths(tree: &Tree, rows: &[Id]) -> Vec<String> {
    let path = |id: &Id| ArchivePath::from_names(tree.names(*id)).unwrap();
    rows.iter().map(|id| path(id).to_string()).collect()
}

fn at(tree: &Tree, path: &str) -> Id {
    let path = ArchivePath::parse(path.as_bytes()).unwrap();
    tree.at(path.names()).unwrap()
}

#[test]
fn folders_are_made_up_and_counted() {
    let mut dated = entry("a", Kind::Folder);
    dated.modified = Some(SystemTime::UNIX_EPOCH);
    let tree = tree([
        file("a/b/c.txt", 3),
        dated,
        file("a/d.txt", 4),
        entry("a/link", Kind::Link { target: None }),
        file("e", 5),
    ]);
    assert_eq!((tree.all().files, tree.all().size), (3, ByteSize::new(12)));
    let folder = tree.get(at(&tree, "a"));
    assert_eq!(folder.size(), Some(ByteSize::new(7)));
    assert_eq!(folder.modified, Some(SystemTime::UNIX_EPOCH));
    let top = tree.rows(Tree::TOP, Order::default());
    assert_eq!(paths(&tree, &top), ["a", "e"]);
    let inside = tree.rows(at(&tree, "a"), Order::default());
    assert_eq!(paths(&tree, &inside), ["a/b", "a/d.txt", "a/link"]);
}

#[test]
fn the_first_of_a_name_stays() {
    let tree = tree([
        file("a", 1),
        file("a", 2),
        file("a/b", 4),
        entry("a", Kind::Folder),
    ]);
    assert_eq!((tree.all().files, tree.all().size), (1, ByteSize::new(1)));
    assert!(!tree.get(at(&tree, "a")).is_folder());
}

#[test]
fn rows_can_be_sorted_in_every_way() {
    let mut new = file("10", 1);
    new.modified = Some(SystemTime::UNIX_EPOCH);
    let tree = tree([file("2", 5), new, file("in/x", 9), file("B", 3)]);
    let sorted = |order| paths(&tree, &tree.rows(Tree::TOP, order));
    let names = Order::default();
    assert_eq!(sorted(names), ["in", "2", "10", "B"]);
    assert_eq!(sorted(names.pressed(By::Name)), ["in", "B", "10", "2"]);
    let sizes = names.pressed(By::Size);
    assert_eq!(sorted(sizes), ["in", "2", "B", "10"]);
    assert_eq!(sorted(sizes.pressed(By::Size)), ["in", "10", "B", "2"]);
    assert_eq!(sorted(names.pressed(By::Modified))[1], "10");
}

#[test]
fn things_are_found_in_all_folders_below() {
    let tree = tree([
        file("notes/Year.txt", 1),
        file("notes/old/year.md", 1),
        file("year", 1),
    ]);
    let found = tree.find(at(&tree, "notes"), " YEAR", Order::default());
    assert_eq!(
        paths(&tree, &found),
        ["notes/old/year.md", "notes/Year.txt"]
    );
}

#[test]
fn a_second_name_needs_the_first_one() {
    let tree = tree([
        file("a/first", 1),
        entry("b/second", Kind::SameAs(b"a/first".to_vec())),
    ]);
    let choice = tree.choose([at(&tree, "b")]).unwrap();
    let path = |name: &str| ArchivePath::parse(name.as_bytes()).unwrap();
    assert_eq!(choice.chosen(), &NonEmpty::one(path("b")));
    let only = choice.only();
    assert!(only.takes(&path("a/first")) && only.takes(&path("b/second")));
    assert!(!only.takes(&path("a/other")));
    // The archive itself is no thing in it.
    assert_eq!(tree.choose([Tree::TOP]), None);
}
