//! Small documents, with only what the notes need.

use std::io::{Seek as _, Write as _};

use super::*;
use crate::office::tests::package;

const LINK: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

fn read(files: &[(&str, &str)]) -> Result<Vec<String>, Unreadable> {
    let files: Vec<_> = files
        .iter()
        .map(|(name, text)| (*name, text.as_bytes()))
        .collect();
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(&package(&files)).unwrap();
    file.rewind().unwrap();
    notes(file)
}

fn links(links: &[(&str, &str, &str)]) -> String {
    let links = links.iter().map(|(id, kind, target)| {
        format!("<Relationship Id='{id}' Type='{LINK}/{kind}' Target='{target}'/>")
    });
    let links: String = links.collect();
    format!("<Relationships>{links}</Relationships>")
}

fn shape(kind: &str, text: &str) -> String {
    format!(
        "<p:sp><p:nvSpPr><p:nvPr><p:ph type='{kind}'/></p:nvPr></p:nvSpPr>
         <p:txBody>{text}</p:txBody></p:sp>"
    )
}

#[test]
fn notes_of_powerpoint_follow_the_order_of_the_slides() {
    let names = format!("xmlns:p='p' xmlns:a='{DRAWING}' xmlns:r='{LINK}'");
    let list = format!(
        "<p:presentation {names}><p:sldIdLst><p:sldId id='1' r:id='c'/><p:sldId id='2' r:id='b'/>
         <p:sldId id='3' r:id='a'/></p:sldIdLst></p:presentation>"
    );
    let slide = format!("<p:sld {names}/>");
    let hidden = format!("<p:sld {names} show='0'/>");
    let page = format!(
        "<p:notes {names}>{}{}{}</p:notes>",
        shape("sldImg", ""),
        shape(
            "body",
            "<a:p><a:r><a:t>Say </a:t></a:r><a:r><a:t>hello.</a:t></a:r></a:p>
             <a:p><a:r><a:t>Then</a:t></a:r><a:br/><a:r><a:t>wait.</a:t></a:r></a:p>"
        ),
        shape("sldNum", "<a:p><a:fld><a:t>7</a:t></a:fld></a:p>"),
    );
    let found = read(&[
        ("ppt/presentation.xml", &list),
        (
            "ppt/_rels/presentation.xml.rels",
            &links(&[
                ("a", "slide", "slides/one.xml"),
                ("b", "slide", "/ppt/slides/two.xml"),
                ("c", "slide", "slides/three.xml"),
            ]),
        ),
        ("ppt/slides/one.xml", &slide),
        ("ppt/slides/two.xml", &hidden),
        ("ppt/slides/three.xml", &slide),
        (
            "ppt/slides/_rels/three.xml.rels",
            &links(&[("n", "notesSlide", "../notesSlides/n.xml")]),
        ),
        ("ppt/notesSlides/n.xml", &page),
    ]);
    assert_eq!(found.unwrap(), ["Say hello.\nThen\nwait.", ""]);
}

#[test]
fn notes_of_impress_leave_out_hidden_slides() {
    let frame = |class: &str, text: &str| {
        format!(
            "<draw:frame presentation:class='{class}'><draw:text-box>{text}</draw:text-box></draw:frame>"
        )
    };
    let page = |style: &str, notes: &str| {
        format!(
            "<draw:page draw:style-name='{style}'><draw:frame><text:p>On the slide</text:p>
             </draw:frame><presentation:notes>{notes}</presentation:notes></draw:page>"
        )
    };
    let first = frame(
        "notes",
        "<text:p>Two<text:s/><text:span>words</text:span></text:p>",
    ) + &frame("page-number", "<text:p>1</text:p>");
    let content = format!(
        "<office:document xmlns:office='o' xmlns:style='{STYLE}' xmlns:text='{TEXT}'
           xmlns:draw='{DRAWN}' xmlns:presentation='{SHOWN}'>
         <style:style style:name='h'><style:p presentation:visibility='hidden'/></style:style>
         {}{}{}</office:document>",
        page("s", &first),
        page("h", &frame("notes", "<text:p>Hidden</text:p>")),
        page("s", ""),
    );
    let found = read(&[("content.xml", &content)]);
    assert_eq!(found.unwrap(), ["Two words", ""]);
}

#[test]
fn others_have_no_notes() {
    assert_eq!(read(&[("a", "b")]), Err(Unreadable::Unknown));
    assert_eq!(read(&[("content.xml", "<a>")]), Err(Unreadable::Broken));
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(b"no archive").unwrap();
    assert_eq!(notes(file), Err(Unreadable::Broken));
}
