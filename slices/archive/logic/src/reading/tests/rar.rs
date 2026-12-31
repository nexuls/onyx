//! RARs. The library that reads them makes them here too, so what it packs is not proof of
//! much; its own tests have archives of the real program. These are about our side.

use super::*;
use crate::testing::rar::Rar;

const KINDS: [Rar; 4] = [
    Rar::NEW,
    Rar::OLD,
    Rar {
        solid: true,
        ..Rar::NEW
    },
    Rar {
        solid: true,
        ..Rar::OLD
    },
];

fn trouble_of(bytes: &[u8], password: Option<&str>) -> Trouble {
    match unpack(bytes, password) {
        Err((_, ReadError::Archive(trouble))) => trouble,
        other => panic!("{other:?}"),
    }
}

#[test]
fn files_packed_together_are_unpacked() {
    for kind in KINDS {
        let (mut files, left_out) = unpack(&kind.bytes(), None).unwrap();
        files.sort();
        assert!(files == wanted() && left_out.is_empty(), "{kind:?}");
    }
}

/// The library gives names as they are, and old ones separate folders in their own way.
#[test]
fn old_rars_have_folders_too() {
    for (kind, wanted) in [(Rar::NEW, 1), (Rar::OLD, 2)] {
        let mut rar = kind.empty();
        rar.add_bytes(b"a\\b".into(), b"abc".into(), None, None)
            .unwrap();
        let contents = list(&rar.to_bytes().unwrap()).unwrap();
        if cfg!(windows) && wanted == 1 {
            // It cannot have such a name there, and must not become a folder either.
            assert_eq!(contents.left_out[0].why, NameError::Strange);
            continue;
        }
        let names = contents.entries[0].path.names();
        assert_eq!(names.len(), wanted, "{kind:?}");
    }
}

/// The app wants one of them, so those before it are unpacked for nothing.
#[test]
fn one_file_of_many_can_be_taken() {
    for kind in KINDS {
        let tree = Tree::new(&[]);
        tree.write_bytes("a.rar", &kind.bytes());
        let path = AbsPath::parse(tree.at("a.rar")).unwrap();
        let mut folders = crate::Tree::default();
        for entry in list(&kind.bytes()).unwrap().entries {
            folders.add(entry);
        }
        let empty = ArchivePath::parse("docs/größe.bin".as_bytes()).unwrap();
        let choice = folders.choose(folders.at(empty.names())).unwrap();
        let program = testing::helper_program();
        let wish = Wish::Only(&choice);
        let mut reading = Reading::with(&program, &path, wish, None, None, &|| false).unwrap();
        let (mut names, mut length, mut whole) = (Vec::new(), 0, 0);
        while let Some(found) = reading.next(&|| false).unwrap() {
            match found {
                Found::Entry(entry) => names.push(entry.path.to_string()),
                Found::Content(part) => length += part.len(),
                Found::Whole => whole += 1,
                Found::Read(_) => {}
                Found::Damaged | Found::LeftOut(_) => panic!("{found:?}"),
            }
        }
        assert_eq!(
            (names, length, whole),
            (vec!["docs/größe.bin".into()], LONG, 1),
            "{kind:?}"
        );
    }
}

#[test]
fn a_password_opens_a_rar() {
    for kind in KINDS {
        let password = Some(("right", Hidden::Content));
        let bytes = Rar { password, ..kind }.bytes();
        let entries = list(&bytes).unwrap().entries;
        assert!(entries.iter().any(|entry| entry.locked));
        assert_eq!(trouble_of(&bytes, None), Trouble::Locked, "{kind:?}");
        assert_eq!(
            trouble_of(&bytes, Some("wrong")),
            Trouble::WrongPassword,
            "{kind:?}"
        );
        let (mut files, _) = unpack(&bytes, Some("right")).unwrap();
        files.sort();
        assert!(files == wanted(), "{kind:?}");
    }
}

#[test]
fn a_rar_can_hide_even_its_names() {
    for kind in KINDS {
        let password = Some(("right", Hidden::NamesToo));
        let bytes = Rar { password, ..kind }.bytes();
        for (password, wanted) in [
            (None, Trouble::Locked),
            (Some("wrong"), Trouble::WrongPassword),
        ] {
            let result = start(&bytes, Wish::List, password);
            assert!(
                matches!(result, Err(ReadError::Archive(trouble)) if trouble == wanted),
                "{kind:?} {password:?}: {result:?}"
            );
        }
        assert!(start(&bytes, Wish::List, Some("right")).is_ok());
    }
}

#[test]
fn damage_in_a_rar_is_noticed() {
    for (kind, others_too) in KINDS.into_iter().zip([false, false, true, true]) {
        let mut rar = kind.empty().store(!kind.solid);
        let text = |seed: u32| -> Vec<u8> {
            let mut state = seed;
            let mut next = || {
                state = state.wrapping_mul(1_103_515_245).wrapping_add(12345);
                state.to_be_bytes()[0]
            };
            (0..5000).map(|_| next()).collect()
        };
        for (name, seed) in [("a", 1), ("b", 2), ("c", 3)] {
            rar.add_bytes(name.into(), text(seed), None, None).unwrap();
        }
        let mut bytes = rar.to_bytes().unwrap();
        // In the second of three files that are of the same length.
        let middle = bytes.len() / 2;
        bytes[middle] ^= 0xff;
        let (files, _) = unpack(&bytes, None).unwrap();
        let whole: Vec<_> = files.iter().map(|(_, content)| content.is_some()).collect();
        assert_eq!(whole, [true, false, !others_too], "{kind:?}");
    }
}

#[test]
fn a_rar_that_was_cut_off_shows_what_is_there() {
    for kind in [Rar::NEW, Rar::OLD] {
        let mut bytes = kind.bytes();
        bytes.truncate(bytes.len() * 2 / 3);
        let result = list(&bytes);
        match result {
            Ok(contents) => assert!(contents.end == End::Early && !contents.entries.is_empty()),
            Err(ReadError::Archive(Trouble::Broken)) => {}
            Err(error) => panic!("{kind:?}: {error:?}"),
        }
    }
}

#[test]
fn a_part_of_a_rar_is_left_to_others() {
    let tree = Tree::new(&[]);
    for kind in [Rar::NEW, Rar::OLD] {
        let mut rar = kind.empty().store(true).volume_size(Some(3000));
        rar.add_bytes(b"a".into(), vec![1; 8000], None, None)
            .unwrap();
        let parts = rar.build_volumes(None).unwrap();
        assert!(parts.len() > 1);
        for part in parts {
            let result = list(&part);
            assert!(
                matches!(result, Err(ReadError::Archive(Trouble::InParts))),
                "{kind:?}: {result:?}"
            );
            tree.write_bytes("a.part1.rar", &part);
            let path = AbsPath::parse(tree.at("a.part1.rar")).unwrap();
            assert!(!crate::opens_as_archive(&path), "{kind:?}");
        }
    }
}

#[test]
fn a_rar_can_be_opened_by_its_name() {
    let tree = Tree::new(&[]);
    tree.write_bytes("a.rar", &Rar::OLD.bytes());
    tree.write_bytes("b.cbr", &Rar::NEW.bytes());
    tree.write_bytes("c.rar", b"Rar is a town, too");
    let opens = ["a.rar", "b.cbr", "c.rar"].map(|name| {
        let path = AbsPath::parse(tree.at(name)).unwrap();
        crate::opens_as_archive(&path)
    });
    assert_eq!(opens, [true, true, false]);
}

#[test]
fn no_broken_byte_breaks_the_helper() {
    for kind in [Rar::NEW, Rar::OLD] {
        let mut rar = kind.empty().solid(true);
        for name in ["a", "b"] {
            rar.add_bytes(name.into(), b"some text ".repeat(9), None, None)
                .unwrap();
        }
        let whole = rar.to_bytes().unwrap();
        for place in (0..whole.len()).step_by(3) {
            let mut bytes = whole.clone();
            bytes[place] ^= 0x41;
            let result = unpack(&bytes, None);
            assert!(
                matches!(result, Ok(_) | Err((_, ReadError::Archive(_)))),
                "{kind:?}, {place}: {result:?}"
            );
        }
    }
}
