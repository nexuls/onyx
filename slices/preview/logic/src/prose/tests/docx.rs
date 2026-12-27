//! Texts of Word.

use super::*;

const LINKS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

const STYLES: &str = "<styles>
  <style type='paragraph' default='1' styleId='N'><name val='Normal'/></style>
  <style type='paragraph' styleId='berschrift1'><name val='heading 1'/><basedOn val='N'/>
    <pPr><outlineLvl val='0'/></pPr><rPr><b/></rPr></style>
  <style type='paragraph' styleId='Mine'><name val='Mine'/><basedOn val='berschrift1'/></style>
  <style type='paragraph' styleId='Circle'><name val='C'/><basedOn val='Circle'/></style>
  <style type='paragraph' styleId='V1'><name val='toc 1'/></style>
  <style type='character' styleId='Loud'><name val='Loud'/><rPr><b/><i/></rPr></style>
</styles>";

const LISTS: &str = "<numbering>
  <abstractNum abstractNumId='7'>
    <lvl ilvl='0'><start val='1'/><numFmt val='decimal'/><lvlText val='%1.'/></lvl>
    <lvl ilvl='1'><numFmt val='lowerLetter'/><lvlText val='%2)'/></lvl></abstractNum>
  <abstractNum abstractNumId='8'>
    <lvl ilvl='0'><numFmt val='bullet'/><lvlText val='x'/></lvl></abstractNum>
  <num numId='1'><abstractNumId val='7'/></num>
  <num numId='2'><abstractNumId val='8'/></num>
  <num numId='3'><abstractNumId val='7'/>
    <lvlOverride ilvl='0'><startOverride val='1'/></lvlOverride></num>
</numbering>";

fn read_body(body: &str) -> Written {
    let main = format!(
        "<w:document xmlns:w='w' xmlns:r='r' xmlns:a='a' xmlns:mc='mc'>
           <w:body>{body}</w:body></w:document>"
    );
    let links = format!(
        "<Relationships>
          <Relationship Id='p' Type='{LINKS}/image' Target='media/a.png'/>
          <Relationship Id='w' Type='{LINKS}/hyperlink' Target='https://a.example/&quot;b'
            TargetMode='External'/></Relationships>"
    );
    let notes = "<footnotes><footnote id='4'><p><r><t>Below</t></r></p><p><r><t>it</t></r></p>
        </footnote></footnotes>";
    written(&[
        (word::MAIN, &main),
        ("word/styles.xml", STYLES),
        ("word/numbering.xml", LISTS),
        ("word/footnotes.xml", notes),
        ("word/_rels/document.xml.rels", &links),
    ])
    .unwrap()
}

fn run(words: &str) -> String {
    format!("<w:r><w:t>{words}</w:t></w:r>")
}

fn styled(style: &str, inside: &str) -> String {
    format!("<w:p><w:pPr><w:pStyle w:val='{style}'/></w:pPr>{inside}</w:p>")
}

fn point(list: u8, level: u8, words: &str) -> String {
    let list = format!("<w:ilvl w:val='{level}'/><w:numId w:val='{list}'/>");
    format!(
        "<w:p><w:pPr><w:numPr>{list}</w:numPr></w:pPr>{}</w:p>",
        run(words)
    )
}

#[test]
fn styles_tell_headings_in_every_language() {
    let read = read_body(&format!(
        "{}{}<w:p/>{}{}",
        styled("berschrift1", &run("One")),
        styled("Mine", &run("Two")),
        styled("Circle", &run("Three")),
        "<w:p><w:pPr><w:jc w:val='center'/></w:pPr><w:r><w:t>Four</w:t></w:r></w:p>",
    ));
    let wanted = "# One\n\n# Two\n\nThree\n\n<div align=\"center\">\n\nFour\n\n</div>";
    assert_eq!(read.text, wanted);
}

#[test]
fn words_look_as_they_did() {
    let read = read_body(
        "<w:p><w:r><w:rPr><w:rStyle w:val='Loud'/><w:i w:val='0'/></w:rPr><w:t>bo</w:t></w:r>
         <w:r><w:rPr><w:b/></w:rPr><w:t>ld </w:t></w:r>
         <w:r><w:rPr><w:highlight w:val='yellow'/><w:u w:val='single'/></w:rPr><w:t>a</w:t></w:r>
         <w:r><w:rPr><w:vertAlign w:val='superscript'/></w:rPr><w:t>2</w:t></w:r>
         <w:r><w:rPr><w:position w:val='-2'/></w:rPr><w:t>3</w:t></w:r>
         <w:r><w:rPr><w:caps/></w:rPr><w:t>big</w:t><w:br/></w:r>
         <w:r><w:rPr><w:vanish/></w:rPr><w:t>hidden</w:t></w:r>
         <w:del><w:r><w:delText>gone</w:delText></w:r></w:del><w:ins><w:r><w:t>new</w:t></w:r>
         </w:ins></w:p>",
    );
    let wanted = "<strong>bold </strong><mark color=\"#fff176\"><u>a</u></mark><sup>2</sup><sub>3</sub>BIG\
                  <br>new";
    assert_eq!(read.text, wanted);
}

#[test]
fn lists_count_on_where_they_were_left() {
    let read = read_body(&format!(
        "{}{}{}{}<w:p>{}</w:p>{}{}{}",
        point(1, 0, "one"),
        point(1, 1, "inner"),
        point(2, 0, "dot"),
        point(1, 0, "two"),
        run("between"),
        point(1, 0, "three"),
        point(3, 0, "again"),
        point(9, 0, "no list"),
    ));
    let a = signs("a) ");
    let wanted = format!(
        "1. one\n\n   {a}inner\n\n- dot\n\n2. two\n\nbetween\n\n3. three\n1) again\n\nno list"
    );
    // The space behind the letter is one that Markdown keeps.
    assert_eq!(read.text, wanted);
}

#[test]
fn links_pictures_and_notes_are_found() {
    let read = read_body(
        "<w:p><w:bookmarkStart w:id='0' w:name='top'/><w:hyperlink r:id='w'><w:r><w:t>web</w:t>
           </w:r></w:hyperlink><w:r><w:footnoteReference w:id='4'/></w:r></w:p>
         <w:p><w:r><w:fldChar w:fldCharType='begin'/><w:instrText> HYPERLINK \\l \"top\" </w:instrText>
           <w:fldChar w:fldCharType='separate'/><w:t>up</w:t><w:fldChar w:fldCharType='end'/>
           <w:t>!</w:t></w:r></w:p>
         <w:p><w:r><mc:AlternateContent><mc:Choice><w:drawing><extent cx='952500'/>
           <docPr descr='A \"stone\"'/><a:blip r:embed='p'/></w:drawing></mc:Choice>
           <mc:Fallback><w:pict/></mc:Fallback></mc:AlternateContent></w:r></w:p>",
    );
    let wanted = "<a href=\"https://a.example/%22b\">web</a>[^n0]\n\n<a href=\"#top\">up</a>&#33;\
        \n\n<img src=\"picture:0\" width=\"100\" alt=\"A &#34;stone&#34;\">\n\n[^n0]: Below<br>it";
    assert_eq!(read.text, wanted);
    assert_eq!(read.pictures, ["word/media/a.png"]);
    let (name, start, end) = &read.places[0];
    assert_eq!(name, "top");
    assert!(read.text[*start..*end].ends_with("[^n0]"));
}

#[test]
fn tables_keep_their_columns() {
    let cell = |properties: &str, words: &str| {
        format!(
            "<w:tc><w:tcPr>{properties}</w:tcPr><w:p>{}</w:p></w:tc>",
            run(words)
        )
    };
    let read = read_body(&format!(
        "<w:tbl><w:tr>{}{}</w:tr><w:tr>{}{}{}</w:tr></w:tbl>
         <w:tbl><w:tr>{}</w:tr></w:tbl>",
        cell("<w:gridSpan w:val='2'/>", "a|b"),
        cell("<w:vMerge w:val='restart'/>", "c"),
        cell("", "1"),
        cell("", "2"),
        cell("<w:vMerge/>", "hidden"),
        cell("", "framed"),
    ));
    let wanted = format!(
        "| {} |  | c |\n| --- | --- | --- |\n| 1 | 2 |  |\n\n> framed",
        signs("a|b")
    );
    assert_eq!(read.text, wanted);
}

#[test]
fn sheets_and_contents_lose_only_their_numbers() {
    let read = read_body(&format!(
        "<w:p><w:r><w:br w:type='page'/></w:r></w:p>{}<w:p>{}<w:r><w:br w:type='page'/></w:r>
         {}</w:p><w:p><w:r><w:br w:type='page'/></w:r></w:p>",
        styled(
            "V1",
            "<w:r><w:t>Stones</w:t><w:tab/></w:r><w:r><w:t>12</w:t></w:r>"
        ),
        run("before"),
        run("after"),
    ));
    assert_eq!(read.text, "Stones\n\nbefore\n\n***\n\nafter");
}
