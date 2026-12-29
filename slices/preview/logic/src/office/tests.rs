//! With the installed `LibreOffice`. Without one, only what needs none is looked at.

use std::io::Write as _;

use onyx_testkit::Tree;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::*;
use crate::pdf::is_pdf;

/// An archive with these files.
pub(crate) fn package(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut archive = ZipWriter::new(io::Cursor::new(Vec::new()));
    for (name, content) in files {
        let options = SimpleFileOptions::default();
        archive.start_file(*name, options).unwrap();
        archive.write_all(content).unwrap();
    }
    archive.finish().unwrap().into_inner()
}

fn open(tree: &Tree, name: &str) -> (AbsPath, File) {
    let path = AbsPath::parse(tree.at(name)).unwrap();
    let file = File::open(path.as_path()).unwrap();
    (path, file)
}

fn rich_text(words: &str) -> String {
    format!("{{\\rtf1\\ansi {words}\\par}}")
}

#[test]
fn a_name_and_the_first_bytes_tell_what_it_is() {
    let kind = |name: &str, start: &[u8]| {
        let path = AbsPath::parse(std::env::temp_dir().join(name)).unwrap();
        Kind::of(&path, start)
    };
    let (new, old) = (b"PK\x03\x04", b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1");
    assert!(kind("a.PPTX", new).unwrap().has_notes());
    assert!(!kind("a.doc", old).unwrap().has_notes());
    assert!(kind("a.xlsx", new).unwrap().filter().contains("SinglePage"));
    let long = kind("a.xlsx", new).unwrap().on_paper().unwrap();
    assert_eq!((long.filter(), long.on_paper()), ("pdf", None));
    assert!(kind("a.rtf", b"{\\rtf1").is_some());
    for (name, start) in [
        ("a.docx", b"hello".as_slice()),
        ("a.zip", new),
        ("docx", new),
        ("a.doc", b"{\\rtf1"),
    ] {
        assert_eq!(kind(name, start), None, "{name}");
    }
}

#[test]
fn a_document_becomes_a_pdf_and_stays_as_it_was() {
    let Some(office) = Office::installed() else {
        return;
    };
    let tree = Tree::new(&[]);
    tree.write("a.rtf", &rich_text("hello"));
    let (path, file) = open(&tree, "a.rtf");
    let kind = Kind::of(&path, b"{\\rtf1").unwrap();
    let mut start = Vec::new();
    let pdf = convert(&office, &file, kind, &|| false).unwrap();
    pdf.take(9).read_to_end(&mut start).unwrap();
    assert!(is_pdf(&start));
    assert_eq!(
        std::fs::read_to_string(tree.at("a.rtf")).unwrap(),
        rich_text("hello")
    );

    let given_up = convert(&office, &file, kind, &|| true);
    assert!(matches!(
        given_up,
        Err(PreviewError::Unreadable(Unreadable::TooSlow))
    ));
}

#[test]
fn what_libreoffice_cannot_read_is_said() {
    let Some(office) = Office::installed() else {
        return;
    };
    let tree = Tree::new(&["a.docx = PK\u{3}\u{4} and no more"]);
    let (path, file) = open(&tree, "a.docx");
    let kind = Kind::of(&path, b"PK\x03\x04").unwrap();
    let failed = convert(&office, &file, kind, &|| false);
    assert!(matches!(failed, Err(PreviewError::Refused)), "{failed:?}");
}

#[test]
fn only_the_pdf_of_the_document_as_it_is_now_is_found() {
    let tree = Tree::new(&["a.docx = one", "whole = %PDF-1.7 %%EOF", "half = %PDF-1.7"]);
    let cache = tree.path();
    let (path, file) = open(&tree, "a.docx");
    let kept = Kept::in_folder(&cache, &path, &file).unwrap();
    assert!(kept.find().is_none());
    kept.keep(&open(&tree, "whole").1).unwrap();
    assert!(kept.find().is_some());

    let writable = File::options().write(true).open(path.as_path()).unwrap();
    writable.set_modified(std::time::UNIX_EPOCH).unwrap();
    let changed = Kept::in_folder(&cache, &path, &file).unwrap();
    assert!(changed.find().is_none());
    // As after a power cut.
    changed.keep(&open(&tree, "half").1).unwrap();
    assert!(changed.find().is_none());
}
