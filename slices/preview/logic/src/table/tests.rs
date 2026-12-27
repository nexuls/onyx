//! Whole files, read as the app does it.

use std::io::Write as _;

use onyx_testkit::Tree;

use super::sheet::{Filling, Refused, Room};
use super::*;
use crate::office::tests::package;

/// Numbers, a date, a share, words and a hidden sheet, as Excel writes them.
fn book() -> Vec<u8> {
    const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    const OFFICE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let workbook = format!(
        "<workbook xmlns='{MAIN}' xmlns:r='{OFFICE}'><sheets>
           <sheet name='Costs' sheetId='1' r:id='r1'/>
           <sheet name='Secret' sheetId='2' state='hidden' r:id='r2'/>
           <sheet name='Empty' sheetId='3' r:id='r2'/></sheets></workbook>"
    );
    let relations = format!(
        "<Relationships
           xmlns='http://schemas.openxmlformats.org/package/2006/relationships'>
           <Relationship Id='r1' Type='{OFFICE}/worksheet' Target='worksheets/sheet1.xml'/>
           <Relationship Id='r2' Type='{OFFICE}/worksheet' Target='worksheets/sheet2.xml'/>
         </Relationships>"
    );
    let styles = format!(
        "<styleSheet xmlns='{MAIN}'>
           <numFmts><numFmt numFmtId='170' formatCode='#,##0.00\\ \"€\"'/></numFmts>
           <cellXfs><xf numFmtId='0'/><xf numFmtId='14'/><xf numFmtId='170'/><xf numFmtId='9'/>
           <xf numFmtId='46'/></cellXfs></styleSheet>"
    );
    let words = |words: &str, place: &str| {
        format!("<c r='{place}' t='inlineStr'><is><t>{words}</t></is></c>")
    };
    let costs = format!(
        "<worksheet xmlns='{MAIN}'><sheetData>
           <row r='1'>{}{}</row>
           <row r='2'>{}<c r='B2' s='2'><v>1234.5</v></c><c r='C2' s='3'><v>0.19</v></c></row>
           <row r='4'><c r='A4' s='1'><v>46383</v></c><c r='B4'><v>0.30000000000000004</v></c>
             <c r='C4' t='b'><v>1</v></c><c r='D4' t='e'><v>#DIV/0!</v></c>
             <c r='E4' s='4'><v>1.5</v></c></row>
         </sheetData></worksheet>",
        words("What", "A1"),
        words("Price", "B1"),
        words("Stone &amp; sand", "A2"),
    );
    let empty = format!("<worksheet xmlns='{MAIN}'><sheetData/></worksheet>");
    let start = format!(
        "<Relationships
           xmlns='http://schemas.openxmlformats.org/package/2006/relationships'>
           <Relationship Id='r1' Type='{OFFICE}/officeDocument' Target='xl/workbook.xml'/>
         </Relationships>"
    );
    package(&[
        ("_rels/.rels", start.as_bytes()),
        ("xl/workbook.xml", workbook.as_bytes()),
        ("xl/_rels/workbook.xml.rels", relations.as_bytes()),
        ("xl/styles.xml", styles.as_bytes()),
        ("xl/worksheets/sheet1.xml", costs.as_bytes()),
        ("xl/worksheets/sheet2.xml", empty.as_bytes()),
    ])
}

fn file(content: &[u8]) -> File {
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(content).unwrap();
    file.rewind().unwrap();
    file
}

fn read(content: &[u8]) -> Result<Vec<Sheet>, Unreadable> {
    let sheets = read_book(file(content))?;
    Ok(sheets.into_iter().map(|it| it.checked().unwrap()).collect())
}

#[test]
fn a_workbook_looks_as_in_excel() {
    let sheets = read(&book()).unwrap();
    let names: Vec<_> = sheets.iter().map(Sheet::name).collect();
    assert_eq!(names, ["Costs", "Empty"]);
    let row = |row| sheets[0].row(row).collect::<Vec<_>>();
    assert_eq!(row(0), ["What", "Price"]);
    assert_eq!(row(1), ["Stone & sand", "1,234.50 €", "19%"]);
    assert_eq!(row(2), [""; 0]);
    assert_eq!(row(3), ["2026-12-27", "0.3", "TRUE", "#DIV/0!", "36:00:00"]);
    assert_eq!((sheets[1].rows(), sheets[1].columns()), (0, 0));
}

#[test]
fn an_open_document_is_read_as_well() {
    const NAMES: &str = "urn:oasis:names:tc:opendocument:xmlns";
    let content = format!(
        "<o:document-content xmlns:o='{NAMES}:office:1.0' xmlns:t='{NAMES}:text:1.0'
           xmlns:table='{NAMES}:table:1.0' xmlns:office='{NAMES}:office:1.0'
           xmlns:text='{NAMES}:text:1.0'><office:body><office:spreadsheet>
         <table:table table:name='One'>
           <table:table-row table:number-rows-repeated='2'><table:table-cell/></table:table-row>
           <table:table-row><table:table-cell/>
             <table:table-cell office:value-type='string'><text:p>word</text:p></table:table-cell>
             <table:table-cell office:value-type='date' office:date-value='2026-12-27'>
               <text:p>27.12.</text:p></table:table-cell>
             <table:table-cell office:value-type='float' office:value='2.5'>
               <text:p>2,5</text:p></table:table-cell></table:table-row>
         </table:table></office:spreadsheet></office:body></o:document-content>"
    );
    let kind = b"application/vnd.oasis.opendocument.spreadsheet".as_slice();
    let manifest = b"<manifest/>".as_slice();
    let content = package(&[
        ("mimetype", kind),
        ("META-INF/manifest.xml", manifest),
        ("content.xml", content.as_bytes()),
    ]);
    let sheets = read(&content).unwrap();
    assert_eq!(sheets[0].rows(), 3);
    let row: Vec<_> = sheets[0].row(2).collect();
    assert_eq!(row, ["", "word", "2026-12-27", "2.5"]);
}

#[test]
fn what_is_no_workbook_says_so() {
    for content in [
        b"PK\x03\x04".to_vec(),
        b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1".to_vec(),
        package(&[("a.txt", b"a")]),
        package(&[("content.xml", b"<a/>")]),
        Vec::new(),
    ] {
        assert_eq!(read(&content), Err(Unreadable::Broken));
    }
}

#[test]
fn a_locked_open_document_says_so() {
    let content = package(&[("mimetype", b"a"), ("encrypted-package", b"?")]);
    assert_eq!(read(&content), Err(Unreadable::Locked));
}

#[test]
fn a_text_is_read_without_a_helper() {
    let tree = Tree::new(&["a.csv = x;y"]);
    let open = |name| {
        let path = AbsPath::parse(tree.at(name)).unwrap();
        Table::open(path).recv_blocking().unwrap()
    };
    let table = open("a.csv").unwrap();
    assert_eq!(table.sheets().count(), 1);
    assert_eq!(table.sheet(7).cell(0, 1), "y");
    assert!(matches!(open("b.csv"), Err(PreviewError::NotOpened(_))));
}

#[test]
fn too_much_is_cut() {
    let mut room = Room::default();
    let mut filling = Filling::new("", &mut room);
    assert_eq!(filling.put(0, 20_000, "far away"), Ok(()));
    assert_eq!(filling.put(3, 0, "a"), Ok(()));
    assert_eq!(filling.put(2, 0, "b"), Err(Refused::Disorder));
    assert_eq!(filling.put(3, 0, "b"), Err(Refused::Disorder));
    assert_eq!(filling.put(usize::MAX / 2, 0, "c"), Err(Refused::Full));
    let sheet = filling.done();
    assert!(sheet.is_cut());
    assert_eq!((sheet.rows(), sheet.columns()), (4, 1));
}

#[test]
fn titles_are_words_for_every_column() {
    let has = |text| separated::parse(text, separated::Sign::FindOut).has_titles();
    assert!(has("name,age\nTom,7"));
    for text in ["name,age", "name,7\nTom,8", "name\nTom,7", "a,a\n1,2"] {
        assert!(!has(text), "{text}");
    }
    assert_eq!(
        [0, 25, 26, 701, 702].map(letters),
        ["A", "Z", "AA", "ZZ", "AAA"]
    );
}
