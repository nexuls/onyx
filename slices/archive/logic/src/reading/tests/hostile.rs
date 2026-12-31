//! Archives and helpers that mean harm.

use super::*;
use crate::testing::header;

#[test]
fn names_that_lead_out_are_named_and_passed_over() {
    let mut tar = tar::Builder::new(Vec::new());
    for name in [&b"../../evil"[..], b"/etc/evil", b"good"] {
        let mut header = header(tar::EntryType::Regular, 3, 0o4755);
        // The library would not write such a name.
        header.as_mut_bytes()[..name.len()].copy_from_slice(name);
        header.set_cksum();
        tar.append(&header, &b"abc"[..]).unwrap();
    }
    let bytes = tar.into_inner().unwrap();
    let (files, left_out) = unpack(&bytes, None).unwrap();
    assert_eq!(files, [("good".to_owned(), Some(b"abc".to_vec()))]);
    let left_out: Vec<_> = left_out.iter().map(|it| (&*it.name, it.why)).collect();
    let wanted = [
        ("../../evil", NameError::Outside),
        ("/etc/evil", NameError::Absolute),
    ];
    assert_eq!(left_out, wanted);
    // Nobody shall run as the owner of what came out of an archive.
    let permissions = list(&bytes).unwrap().entries[0].permissions;
    assert_eq!(permissions, Some(Permissions::from_mode(0o755)));
}

/// The side of the app, with a helper that says whatever it likes.
#[test]
fn a_helper_that_was_taken_over_cannot_fool_the_app() {
    let mut reading = start(&testing::tar(), Wish::Content, None).unwrap();
    let file = |size| Meta {
        what: What::File(size),
        modified: None,
        mode: None,
        locked: false,
    };
    let entry = |size, name| Message::Entry(file(size), name, b"");
    for messages in [
        // Content of nothing.
        vec![Message::Content(b"a")],
        vec![Message::Whole],
        // A file in a file.
        vec![entry(None, b"a"), entry(None, b"b")],
        // More than it said, also for a file that is passed over.
        vec![entry(Some(2), b"a"), Message::Content(b"abc")],
        vec![entry(Some(2), b"../a"), Message::Content(b"abc")],
    ] {
        reading.open = Open::Nothing;
        let count = messages.len();
        for (place, message) in messages.into_iter().enumerate() {
            let result = reading.take(message);
            let is_last = place + 1 == count;
            assert_eq!(matches!(result, Err(ReadError::Harmful)), is_last);
        }
    }
    reading.open = Open::Nothing;
    for message in [entry(Some(2), b"a"), Message::Content(b"a")] {
        assert!(reading.take(message).unwrap().is_some());
    }
    // Less than it said is not whole.
    let end = reading.take(Message::Whole).unwrap();
    assert_eq!(end, Some(Found::Damaged));
}

#[test]
fn a_helper_cannot_send_what_nobody_wants() {
    let tree = Tree::new(&[]);
    tree.write_bytes("a.tar", &testing::tar());
    let path = AbsPath::parse(tree.at("a.tar")).unwrap();
    let mut folders = crate::Tree::default();
    for entry in list(&testing::tar()).unwrap().entries {
        folders.add(entry);
    }
    let docs = ArchivePath::parse(b"docs").unwrap();
    let choice = folders.choose(folders.at(docs.names())).unwrap();
    let program = testing::helper_program();
    let wish = Wish::Only(&choice);
    let mut reading = Reading::with(&program, &path, wish, None, None, &|| false).unwrap();
    let meta = || Meta {
        what: What::Folder,
        modified: None,
        mode: None,
        locked: false,
    };
    assert!(reading.take(Message::Entry(meta(), b"docs/x", b"")).is_ok());
    for name in [&b"other"[..], b"docs2"] {
        let result = reading.take(Message::Entry(meta(), name, b""));
        assert!(matches!(result, Err(ReadError::Harmful)));
    }
}
