//! What can go wrong while an archive is made.

use super::*;

#[test]
fn a_stopped_archive_leaves_no_file() {
    for shape in shapes() {
        for steps in [0, 5, 320] {
            let tree = sample();
            let mut notes = Notes {
                stop_after: Some(Cell::new(steps)),
                ..Notes::default()
            };
            let result = make(&tree, &shape, Strength::Fast, &mut notes);
            assert!(matches!(result, Err(PackError::Stopped)), "{result:?}");
            assert_eq!(below(&tree, "made"), Vec::<String>::new());
        }
    }
}

#[test]
fn files_that_change_meanwhile_are_named() {
    for shape in shapes() {
        for longer in [false, true] {
            let tree = Tree::new(&["in/photos/", "made/", "work/", "done/"]);
            tree.write_bytes("in/photos/a", &vec![7; 1 << 20]);
            tree.write("in/photos/b", "after it");
            let file = tree.at("in/photos/a");
            let meanwhile = move || {
                let file = std::fs::OpenOptions::new().write(true).open(file).unwrap();
                file.set_len(if longer { 2 << 20 } else { 400_000 })
                    .unwrap();
            };
            let mut notes = Notes {
                meanwhile: Some(Box::new(meanwhile)),
                ..Notes::default()
            };
            let archive = make(&tree, &shape, Strength::Fast, &mut notes).unwrap();
            assert_eq!(notes.problems.len(), 1, "{:?}", notes.problems);
            assert!(notes.problems[0].contains("photos/a” may not be whole"));
            // The others are right all the same.
            let room = Room {
                finished: &at(&tree, "done"),
                workshop: &at(&tree, "work"),
            };
            let mut unpacker = Unpacker(Some(Password::new(RIGHT.into())), Vec::new());
            extract_with(
                &helper_program(),
                Source::from(&archive),
                Take::All(Top::AsNeeded),
                room,
                &mut unpacker,
            )
            .unwrap();
            assert_eq!(unpacker.1, Vec::<String>::new());
            assert!(below(&tree, "done").contains(&"photos/b = after it".into()));
        }
    }
}

#[cfg(unix)]
#[test]
#[expect(clippy::disallowed_methods, reason = "only in the folder of the test")]
fn what_cannot_be_read_is_named() {
    use std::os::unix::ffi::OsStrExt as _;

    let tree = Tree::new(&["in/photos/a = 1", "in/photos/closed = 2", "made/", "work/"]);
    tree.chmod("in/photos/closed", 0);
    let strange = std::ffi::OsStr::from_bytes(b"in/photos/\xff");
    std::fs::write(tree.at("").join(strange), "3").unwrap();
    std::os::unix::net::UnixListener::bind(tree.at("in/photos/pipe")).unwrap();
    let is_root = std::fs::File::open(tree.at("in/photos/closed")).is_ok();
    for shape in shapes() {
        let mut notes = Notes::default();
        make(&tree, &shape, Strength::Fast, &mut notes).unwrap();
        std::fs::remove_dir_all(tree.at("made")).unwrap();
        std::fs::create_dir(tree.at("made")).unwrap();
        let mut problems = notes.problems;
        problems.sort();
        let text = "“photos/\u{FFFD}” has this name in the archive, since its own is no text";
        let mut wanted = vec!["“photos/pipe” was left out: it is a device or a pipe"];
        if !is_root {
            wanted.insert(0, "“photos/closed” was left out: permission was denied");
        }
        if !matches!(shape, Shape::TarZstd | Shape::TarGzip) {
            wanted.push(text);
        }
        assert_eq!(problems, wanted);
    }
}

#[test]
fn an_archive_never_contains_itself() {
    let tree = Tree::new(&["in/a = 1", "in/.work/"]);
    let file = at(&tree, "in/.work/x.zip");
    let recipe = Recipe {
        shape: Shape::Zip { password: None },
        strength: Strength::Fast,
    };
    let items = NonEmpty::one(at(&tree, "in"));
    let mut notes = Notes::default();
    pack(&items, &file, &at(&tree, "in/.work"), &recipe, &mut notes).unwrap();
    // The folder and the file in it.
    assert_eq!(notes.expected, (2, 1));
}

#[test]
fn names_begin_where_all_of_them_are() {
    let root = AbsPath::parse(std::env::temp_dir()).unwrap();
    let path = |name: &str| AbsPath::parse(root.as_path().join(name)).unwrap();
    let items = |names: &[&str]| NonEmpty::from_items(names.iter().map(|it| path(it))).unwrap();
    for (names, folder, suggested) in [
        (&["x/photos"][..], "x", "photos"),
        (&["x/photo.jpg"], "x", "photo"),
        (&["x/v1.0"], "x", "v1.0"),
        (&["x/a", "x/b"], "x", "x"),
        (&["x/y/a", "x/z/a"], "x", "x"),
    ] {
        let items = items(names);
        assert_eq!(common_folder(&items), Some(path(folder)));
        assert_eq!(suggested_name(&items), suggested);
    }
}
