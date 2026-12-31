//! The test program itself is the helper: it is started with the name of a test that is
//! otherwise ignored.

use onyx_testkit::Tree;
use zip::write::SimpleFileOptions;
use zip::{AesMode, CompressionMethod};

use super::*;
use crate::testing::rar::Rar;
use crate::testing::{self, Contents, Hidden, LINK, LONG, NOON, contents, pack, things};
use crate::{End, Packing, Trouble};

mod hostile;
mod rar;

const PACKINGS: [Packing; 5] = [
    Packing::Plain,
    Packing::Gzip,
    Packing::Xz,
    Packing::Zstd,
    Packing::Bzip2,
];

#[test]
#[ignore = "this is the helper of the other tests"]
fn the_helper() {
    helper::serve();
}

fn start(bytes: &[u8], wish: Wish<'_>, password: Option<&str>) -> Result<Reading, ReadError> {
    let tree = Tree::new(&[]);
    // The name must not matter.
    tree.write_bytes("some.file", bytes);
    let path = AbsPath::parse(tree.at("some.file")).unwrap();
    let password = password.map(|it| Password::new(it.into()));
    let program = testing::helper_program();
    Reading::with(&program, &path, wish, password.as_ref(), None, &|| false)
}

fn list(bytes: &[u8]) -> Result<Contents, ReadError> {
    contents(start(bytes, Wish::List, None)?)
}

/// A file with its content, or `None` if that was damaged. Also what was left out.
type Unpacked = (Vec<(String, Option<Vec<u8>>)>, Vec<LeftOut>);

fn unpack(bytes: &[u8], password: Option<&str>) -> Result<Unpacked, (Unpacked, ReadError)> {
    let empty = Unpacked::default;
    let mut reading = start(bytes, Wish::Content, password).map_err(|error| (empty(), error))?;
    let (mut files, mut left_out) = empty();
    let mut open = None;
    loop {
        match reading.next(&|| false) {
            Ok(Some(Found::Entry(entry))) => {
                assert!(open.is_none());
                if matches!(entry.kind, Kind::File { .. }) {
                    open = Some((entry.path.to_string(), Vec::new()));
                }
            }
            Ok(Some(Found::Content(part))) => open.as_mut().unwrap().1.extend(part),
            Ok(Some(Found::Whole)) => {
                let (name, content) = open.take().unwrap();
                files.push((name, Some(content)));
            }
            Ok(Some(Found::Damaged)) => files.push((open.take().unwrap().0, None)),
            Ok(Some(Found::LeftOut(entry))) => left_out.push(entry),
            Ok(Some(Found::Read(_))) => {}
            Ok(None) => return Ok((files, left_out)),
            Err(error) => return Err(((files, left_out), error)),
        }
    }
}

fn wanted() -> Vec<(String, Option<Vec<u8>>)> {
    let files = things()
        .into_iter()
        .filter(|(_, content, _)| content.is_some());
    let mut files: Vec<_> = files
        .map(|(name, content, _)| (name.into(), content))
        .collect();
    files.sort();
    files
}

fn all_formats() -> Vec<(Format, Vec<u8>)> {
    let tars = PACKINGS.map(|packing| (Format::Tar(packing), pack(&testing::tar(), packing)));
    let mut all = Vec::from(tars);
    all.push((Format::Zip, testing::zip(SimpleFileOptions::default())));
    all.push((Format::SevenZip, testing::seven(None)));
    all.extend([Rar::NEW, Rar::OLD].map(|kind| (Format::Rar, kind.bytes())));
    all
}

#[test]
fn every_format_gives_the_same_list() {
    for (format, bytes) in all_formats() {
        let mut contents = list(&bytes).unwrap();
        assert_eq!(
            (contents.about.format, contents.about.encoding),
            (format, None)
        );
        assert!(contents.left_out.is_empty() && contents.end == End::Whole);
        contents.entries.sort_by(|a, b| a.path.cmp(&b.path));
        let mut found = Vec::new();
        for entry in &contents.entries {
            let what = match &entry.kind {
                Kind::File { size } => format!("{}", size.unwrap().bytes()),
                Kind::Folder => "folder".into(),
                // Without unpacking, a 7z or an old RAR does not say where it leads.
                Kind::Link { target } => match (format, target) {
                    (Format::SevenZip | Format::Rar, None) => LINK.1.into(),
                    _ => String::from_utf8(target.clone().unwrap()).unwrap(),
                },
                Kind::SameAs(_) | Kind::Special => "strange".into(),
            };
            let mode = entry.permissions.unwrap().octal();
            assert!(!entry.locked);
            if format != Format::Zip {
                let noon = std::time::UNIX_EPOCH + Duration::from_secs(NOON);
                assert_eq!(entry.modified, Some(noon), "{format:?}");
            }
            found.push(format!("{} {what} {mode}", entry.path));
        }
        let expected = [
            "a.txt 5 644".into(),
            "docs folder 755".into(),
            "docs/empty 0 644".into(),
            format!("docs/größe.bin {LONG} 600"),
            "docs/link ../a.txt 777".into(),
            "docs/run.sh 9 755".into(),
        ];
        let mut expected = expected.to_vec();
        expected.sort();
        found.sort();
        assert_eq!(found, expected, "{format:?}");
    }
}

#[test]
fn every_format_gives_the_same_content() {
    for (format, bytes) in all_formats() {
        let (mut files, left_out) = unpack(&bytes, None).unwrap();
        files.sort();
        assert!(files == wanted() && left_out.is_empty(), "{format:?}");
    }
}

#[test]
fn a_packed_file_without_a_name_gets_that_of_the_archive() {
    for packing in &PACKINGS[1..] {
        let bytes = pack(b"just a text", *packing);
        let contents = list(&bytes).unwrap();
        assert_eq!(contents.about.format, Format::Single(*packing));
        assert_eq!(contents.entries[0].kind, Kind::File { size: None });
        let (files, _) = unpack(&bytes, None).unwrap();
        assert_eq!(files, [("some".to_owned(), Some(b"just a text".to_vec()))]);
    }
}

#[test]
fn what_is_no_archive_is_refused() {
    for bytes in [&b""[..], b"text", &[b'a'; 2000]] {
        let result = list(bytes);
        assert!(
            matches!(result, Err(ReadError::Archive(Trouble::Unknown))),
            "{result:?}"
        );
    }
    for bytes in [
        &b"PK\x03\x04 and no more"[..],
        b"7z\xbc\xaf\x27\x1c",
        b"\x1f\x8b",
    ] {
        let result = list(bytes);
        assert!(
            matches!(result, Err(ReadError::Archive(Trouble::Broken))),
            "{result:?}"
        );
    }
}

#[test]
fn a_password_opens_what_is_locked() {
    let options = SimpleFileOptions::default();
    let zip = testing::zip(options.with_aes_encryption(AesMode::Aes256, "right"));
    for bytes in [zip, testing::seven(Some(("right", Hidden::Content)))] {
        // Its names are no secret.
        let entries = list(&bytes).unwrap().entries;
        assert!(entries.iter().any(|entry| entry.locked));
        let trouble = |password| match unpack(&bytes, password) {
            Err((_, ReadError::Archive(trouble))) => trouble,
            other => panic!("{other:?}"),
        };
        assert_eq!(trouble(None), Trouble::Locked);
        assert_eq!(trouble(Some("wrong")), Trouble::WrongPassword);
        let (mut files, _) = unpack(&bytes, Some("right")).unwrap();
        files.sort();
        let is_right = files == wanted();
        assert!(is_right);
    }
}

#[test]
fn a_7z_can_hide_even_its_names() {
    let bytes = testing::seven(Some(("right", Hidden::NamesToo)));
    for (password, wanted) in [
        (None, Trouble::Locked),
        (Some("wrong"), Trouble::WrongPassword),
    ] {
        let result = start(&bytes, Wish::List, password);
        assert!(
            matches!(result, Err(ReadError::Archive(trouble)) if trouble == wanted),
            "{password:?}: {result:?}"
        );
    }
    assert!(start(&bytes, Wish::List, Some("right")).is_ok());
}

#[test]
fn damage_costs_only_what_it_hits() {
    // Not packed, so that the place of the content is known.
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut zip = testing::zip(options);
    let place = zip.windows(5).position(|part| part == b"alpha").unwrap();
    zip[place] = b'x';
    let (files, _) = unpack(&zip, None).unwrap();
    assert_eq!(files[0], ("a.txt".to_owned(), None));
    assert!(files[1..].iter().all(|(_, content)| content.is_some()));

    let tar = testing::tar();
    let half = &tar[..LONG / 2];
    let contents = list(half).unwrap();
    assert!(contents.end == End::Early && contents.entries.len() >= 2);
    let ((files, _), error) = unpack(half, None).unwrap_err();
    assert!(matches!(error, ReadError::Archive(Trouble::Broken)));
    assert_eq!(files[0].1.as_deref(), Some(&b"alpha"[..]));
    assert_eq!(files[1], ("docs/größe.bin".to_owned(), None));
}

#[test]
fn a_dictionary_that_is_too_large_is_refused() {
    // An empty block, but a window of 2 GB.
    let bytes = b"\x28\xb5\x2f\xfd\x00\xa8\x01\x00\x00";
    let result = list(bytes);
    assert!(
        matches!(result, Err(ReadError::Archive(Trouble::TooLarge))),
        "{result:?}"
    );
}
