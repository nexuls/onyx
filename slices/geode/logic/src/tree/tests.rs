//! Tests of the tree, with folders that are read at once.

use onyx_testkit::Tree as Disk;

use super::*;

/// Reads every folder that is unfolded.
fn read(tree: &mut Tree) {
    let mut folders = vec![tree.root().clone()];
    folders.extend(tree.unfolded().cloned());
    for folder in folders {
        let listing = Listing::read(&folder);
        tree.receive(News { folder, listing });
    }
}

/// The names from top to bottom, with two spaces for each folder around them.
fn shown(tree: &Tree) -> Vec<String> {
    let line = |line: &Line| {
        let mark = if line.fold.is_open() { "-" } else { "" };
        format!(
            "{}{mark}{}",
            "  ".repeat(line.depth),
            line.entry.name.display()
        )
    };
    tree.lines().iter().map(line).collect()
}

fn path(disk: &Disk, name: &str) -> AbsPath {
    AbsPath::parse(disk.at(name)).unwrap()
}

#[test]
fn folders_show_their_content_below_them() {
    let disk = Disk::new(&["src/", "src/ui/", "src/ui/a.rs", "src/main.rs", "README"]);
    let mut tree = Tree::new(disk.path(), []);
    assert!(!tree.is_known());
    read(&mut tree);
    assert_eq!(shown(&tree), ["src", "README"]);

    // Everything around a file unfolds, so that it can be seen.
    let file = path(&disk, "src/ui/a.rs");
    assert_eq!(tree.reveal(&file).len(), 2);
    read(&mut tree);
    let all = ["-src", "  -ui", "    a.rs", "  main.rs", "README"];
    assert_eq!(shown(&tree), all);
    assert_eq!(tree.position(&file), Some(2));
    assert_eq!(tree.reveal(&file).len(), 0);

    // What was unfolded inside is so again.
    assert!(tree.fold(&path(&disk, "src")));
    assert_eq!(shown(&tree), ["src", "README"]);
    assert!(tree.unfold(&path(&disk, "src")));
    read(&mut tree);
    assert_eq!(shown(&tree), all);
    assert_eq!(tree.fold_all().len(), 2);
    assert_eq!(shown(&tree), ["src", "README"]);
}

#[test]
fn folders_that_are_gone_are_forgotten() {
    let disk = Disk::new(&["src/", "src/ui/", "b"]);
    let open = [path(&disk, "src"), path(&disk, "src/ui")];
    let elsewhere = AbsPath::parse(std::env::temp_dir()).unwrap();
    let outside = open.iter().cloned().chain([elsewhere]);
    let mut tree = Tree::new(disk.path(), outside);
    read(&mut tree);
    assert_eq!(shown(&tree), ["-src", "  -ui", "b"]);
    disk.remove("src");
    let folder = disk.path();
    let listing = Listing::read(&folder);
    let gone = tree.receive(News { folder, listing });
    assert_eq!(gone, open);
    assert_eq!(tree.unfolded().count(), 0);
    // News that were on their way change nothing.
    let folder = open[0].clone();
    let listing = Ok(Listing::default());
    assert_eq!(tree.receive(News { folder, listing }).len(), 0);
    assert_eq!(shown(&tree), ["b"]);
}

#[test]
fn a_renamed_folder_stays_unfolded() {
    let disk = Disk::new(&["src/", "src/ui/", "src/ui/a"]);
    let (from, to) = (path(&disk, "src"), path(&disk, "lib"));
    let mut tree = Tree::new(disk.path(), [from.clone(), path(&disk, "src/ui")]);
    read(&mut tree);
    disk.rename("src", "lib");
    let (old, new) = tree.follow_move(&from, &to);
    assert_eq!((old.len(), new.len()), (2, 2));
    read(&mut tree);
    assert_eq!(shown(&tree), ["-lib", "  -ui", "    a"]);
}

#[test]
fn a_folder_that_cannot_be_read_says_so() {
    let disk = Disk::new(&["src/"]);
    let folder = path(&disk, "src");
    let mut tree = Tree::new(disk.path(), [folder.clone()]);
    read(&mut tree);
    let listing = Err(FolderError::Denied);
    tree.receive(News { folder, listing });
    assert!(matches!(tree.lines()[0].fold, Fold::Unreadable(_)));
    let folder = disk.path();
    let listing = Err(FolderError::Missing);
    tree.receive(News { folder, listing });
    assert!(tree.problem().is_some() && tree.lines().is_empty());
}

#[test]
fn hidden_names_get_no_line_and_come_back() {
    let disk = Disk::new(&[".git/", ".git/config", "src/", "src/a.log", "src/b"]);
    let mut tree = Tree::new(disk.path(), [path(&disk, "src"), path(&disk, ".git")]);
    read(&mut tree);
    let all = ["-.git", "  config", "-src", "  a.log", "  b"];
    assert_eq!(shown(&tree), all);
    assert!(tree.hide(HiddenNames::parse(".git, *.log")));
    assert!(!tree.hide(HiddenNames::parse(".git,*.log")));
    assert_eq!(shown(&tree), ["-src", "  b"]);
    // A new file must not take the name of one that is hidden.
    assert!(tree.has(&path(&disk, "src"), &EntryName::parse("a.log").unwrap()));
    tree.hide(HiddenNames::parse("*"));
    assert!(tree.lines().is_empty() && tree.has_content());
    tree.hide(HiddenNames::default());
    assert_eq!(shown(&tree), all);
}
