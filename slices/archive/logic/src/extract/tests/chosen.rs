//! Only a part of an archive comes out.

use super::*;
use crate::testing::{Contents, LONG, contents};
use crate::{ArchivePath, Copies, Entry, Tree as Folders};

/// What the tab would ask for.
fn choice(names: &[&str], entries: Vec<Entry>) -> Choice {
    let mut folders = Folders::default();
    for entry in entries {
        folders.add(entry);
    }
    let ids = names.iter().map(|name| {
        let path = ArchivePath::parse(name.as_bytes()).unwrap();
        folders.at(path.names()).unwrap()
    });
    folders.choose(ids).unwrap()
}

fn listed(archive: &AbsPath) -> Contents {
    let program = helper_program();
    let reading = Reading::with(&program, archive, Wish::List, None, None, &|| false);
    contents(reading.unwrap()).unwrap()
}

/// Everything that comes out if only this is wanted.
fn take(bytes: &[u8], names: &[&str], password: Option<&str>) -> Done {
    let tree = Tree::new(&["done/", "work/"]);
    tree.write_bytes("some.file", bytes);
    let at = |name| AbsPath::parse(tree.at(name)).unwrap();
    let archive = at("some.file");
    let choice = choice(names, listed(&archive).entries);
    let password = password.map(|it| Password::new(it.into()));
    let source = Source {
        archive: &archive,
        password: password.as_ref(),
        encoding: None,
    };
    let room = Room {
        finished: &at("done"),
        workshop: &at("work"),
    };
    let mut notes = Notes::default();
    let take = Take::Only(&choice);
    let result = extract_with(&helper_program(), source, take, room, &mut notes);
    Done {
        tree,
        notes,
        result,
    }
}

#[test]
fn chosen_things_land_without_their_folders() {
    let locked = testing::seven(Some(("right", Hidden::Content)));
    let archives = [
        (testing::tar(), None),
        (testing::zip(SimpleFileOptions::default()), None),
        (testing::seven(None), None),
        (locked, Some("right")),
    ];
    for (bytes, password) in archives {
        let done = take(&bytes, &["docs/run.sh", "docs/empty", "a.txt"], password);
        assert!(done.result.is_ok(), "{:?}", done.result);
        let wanted = ["a.txt = alpha", "empty = ", "run.sh = #!/bin/sh"];
        assert_eq!(done.list(), wanted);
        assert_eq!(done.notes.problems, Vec::<String>::new());

        // A folder comes with everything in it, but not with what lies beside it.
        let done = take(&bytes, &["docs"], password);
        assert!(done.result.is_ok(), "{:?}", done.result);
        let list = done.list();
        assert!(list.contains(&"docs/run.sh = #!/bin/sh".into()));
        assert!(!list.iter().any(|line| line.starts_with("a.txt")));
        // The link in it leads to `a.txt`, which would now be a file of the user.
        assert_eq!(done.notes.problems.len(), 1, "{:?}", done.notes.problems);
        assert!(done.notes.problems[0].contains("docs/link"));
    }
}

#[test]
fn a_password_is_needed_only_for_what_is_locked() {
    use std::io::Write as _;

    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    zip.start_file("open", options).unwrap();
    zip.write_all(b"1").unwrap();
    let locked = options.with_aes_encryption(zip::AesMode::Aes256, "right");
    zip.start_file("locked", locked).unwrap();
    zip.write_all(b"2").unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    assert_eq!(take(&bytes, &["open"], None).list(), ["open = 1"]);
    let result = take(&bytes, &["locked"], None).result;
    let locked = Trouble::Locked;
    assert!(matches!(
        result,
        Err(UnpackError::Read(ReadError::Archive(trouble))) if trouble == locked
    ));
}

#[test]
fn a_second_name_comes_with_the_content_of_the_first() {
    let bytes = tar(&[
        (EntryType::Regular, "a/first", "1"),
        (EntryType::Link, "b/second", "a/first"),
        (EntryType::Regular, "b/first", "2"),
    ]);
    let done = take(&bytes, &["b/second"], None);
    assert_eq!(done.list(), ["second = 1"]);
    // From two folders, but they would lie beside each other.
    let done = take(&bytes, &["a/first", "b/first"], None);
    assert_eq!(done.list(), ["first = 1"]);
    let wanted = "“b/first” was left out: another one has the same name";
    assert_eq!(done.notes.problems, [wanted]);
}

#[test]
fn a_file_can_be_looked_at_until_the_archive_is_closed() {
    let tree = Tree::new(&[]);
    tree.write_bytes("some.file", &testing::seven(None));
    let archive = AbsPath::parse(tree.at("some.file")).unwrap();
    let choice = choice(&["docs/größe.bin"], listed(&archive).entries);
    let copies = Copies::new().unwrap();
    let take = || {
        let mut notes = Notes::default();
        let copy = copies.take_with(&helper_program(), (&archive).into(), &choice, &mut notes);
        copy.unwrap().as_path().to_owned()
    };
    let (first, second) = (take(), take());
    assert!(crate::is_copy(&AbsPath::parse(&first).unwrap()) && !crate::is_copy(&archive));
    assert_ne!(first, second);
    assert_eq!(first.file_name(), second.file_name());
    let metadata = std::fs::metadata(&first).unwrap();
    assert_eq!(metadata.len(), LONG as u64);
    assert!(metadata.permissions().readonly());
    drop(copies);
    assert!(!first.exists() && !second.exists());
}
