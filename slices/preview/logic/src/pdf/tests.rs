//! Tests on small PDFs that are written here. They have no table of their objects, which
//! some real ones have not either.

use std::io::Write as _;

use super::*;
use crate::document::{Heading, Place, Target};

/// Two pages: one that is 200 by 100, and one turned on its side.
pub(crate) const PDF: &str = "%PDF-1.4
1 0 obj <</Type/Catalog /Pages 2 0 R /Outlines 6 0 R /Dests <</end [5 0 R /XYZ 0 80 0]>> >> endobj
2 0 obj <</Type/Pages /Kids [3 0 R 5 0 R] /Count 2 /MediaBox [0 0 200 100]
  /Resources <</Font <</F <</Type/Font /Subtype/Type1 /BaseFont/Helvetica>> >> >> >> endobj
3 0 obj <</Type/Page /Parent 2 0 R /Contents 4 0 R /Annots [9 0 R 10 0 R 11 0 R]>> endobj
4 0 obj <</Length 96>> stream
1 0 0 rg 0 90 10 10 re f 0 g
BT /F 10 Tf 20 50 Td (black onyx) Tj 0 -20 Td [(ja) -500 (de)] TJ ET          
endstream endobj
5 0 obj <</Type/Page /Parent 2 0 R /Rotate 90>> endobj
6 0 obj <</First 7 0 R>> endobj
7 0 obj <</Title (One) /Dest [3 0 R /Fit] /First 8 0 R /Next 7 0 R>> endobj
8 0 obj <</Title <FEFF00540077006F> /A <</S/GoTo /D/end>> >> endobj
9 0 obj <</Subtype/Link /Rect [20 45 60 60] /A <</S/URI /URI(https://example.org)>> >> endobj
10 0 obj <</Subtype/Link /Rect [0 0 9 9] /Dest [5 0 R /Fit]>> endobj
11 0 obj <</Subtype/Link /Rect [0 0 9 9] /A <</S/URI /URI(file:///etc/passwd)>> >> endobj
trailer <</Root 1 0 R>>
%%EOF
";

fn file(content: &str) -> File {
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(content.as_bytes()).unwrap();
    file
}

fn pdf() -> Pdf {
    open(file(PDF), "").unwrap()
}

#[test]
fn pages_and_the_outline_are_found() {
    let contents = contents(&pdf());
    let sizes: Vec<_> = contents
        .pages
        .iter()
        .map(|it| (it.width, it.height))
        .collect();
    assert_eq!(sizes, [(200.0, 100.0), (100.0, 200.0)]);
    let heading = |title: &str, depth, page| Heading {
        title: title.into(),
        depth,
        place: Some(Place { page, top: 0.0 }),
    };
    // The second is a circle, and leads to the page that lies on its side.
    assert_eq!(
        contents.outline,
        [heading("One", 0, 0), heading("Two", 1, 1)]
    );
}

#[test]
fn letters_have_places_and_gaps_are_spaces() {
    let words = words(&pdf(), 0).unwrap();
    assert_eq!(words.text(0..99), "black onyx\nja de");
    let line = words.lines(0..5)[0];
    assert!((line.left - 20.0).abs() < 0.1 && line.top > 38.0 && line.bottom < 54.0);
    let targets: Vec<_> = words.links().iter().map(|link| &link.target).collect();
    // The one to a file of this computer is left out.
    let web = Target::Web("https://example.org".into());
    assert_eq!(targets, [&web, &Target::Place(Place { page: 1, top: 0.0 })]);
}

#[test]
fn parts_of_a_page_are_drawn_on_white() {
    let part = |left, top| PagePart {
        scale: 2.0,
        left,
        top,
        width: 20,
        height: 20,
    };
    let first = |part| draw(&pdf(), 0, part).unwrap().picture.pixels()[..4].to_vec();
    assert_eq!(first(part(0, 0)), [0, 0, 255, 255]);
    assert_eq!(first(part(300, 0)), [255, 255, 255, 255]);
    let huge = PagePart {
        scale: 1.0e9,
        ..part(0, 0)
    };
    assert_eq!(draw(&pdf(), 0, huge), Err(Unreadable::TooLarge));
    assert_eq!(draw(&pdf(), 9, part(0, 0)), Err(Unreadable::Broken));
}

#[test]
fn the_first_page_is_the_picture_of_a_file() {
    let cover = cover(file(PDF), Side::new(50)).unwrap();
    let (width, height) = (cover.picture.size().width, cover.picture.size().height);
    assert_eq!((width, height), (50, 25));
    assert_eq!((cover.original.width, cover.original.height), (200, 100));
}

#[test]
fn a_document_stays_open_until_another_is_wanted() {
    let mut desk = Desk::default();
    let key = |number| DocumentKey {
        number,
        password: String::new(),
    };
    assert!(desk.open(file(PDF), key(1)).is_ok());
    // Nothing is read from the file again.
    assert!(desk.open(file(""), key(1)).is_ok());
    assert_eq!(desk.open(file(""), key(2)).err(), Some(Unreadable::Unknown));
}

#[test]
fn what_is_no_pdf_is_refused() {
    assert!(is_pdf(b"mail\r\n%PDF-1.7") && !is_pdf(b"%PD") && !is_pdf(b""));
    assert_eq!(
        open(file("%PDF-1.4 nothing"), "").err(),
        Some(Unreadable::Broken)
    );
}

#[test]
fn names_of_headings_come_in_several_forms() {
    assert_eq!(outline::text(&[0xfe, 0xff, 0x21, 0x22]), "™");
    assert_eq!(outline::text(&[0xef, 0xbb, 0xbf, 0xe2, 0x84, 0xa2]), "™");
    assert_eq!(outline::text(&[b'a', 0x92]), "a™");
}
