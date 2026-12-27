//! Texts of Writer.

use super::*;

const STYLES: &str = "<styles>
  <outline-style><outline-level-style level='1' num-format='1' num-suffix='.'/>
    <outline-level-style level='2' num-format=''/></outline-style>
  <style family='paragraph' name='Title'/>
  <style family='paragraph' name='Quotations'/>
  <list-style name='L'><list-level-style-number level='1' num-format='1' num-suffix='.'/>
    <list-level-style-number level='2' num-format='a' num-suffix=')' display-levels='2'/>
  </list-style></styles>";

fn read_body(body: &str) -> Written {
    let main = format!(
        "<o:document-content xmlns:o='o' xmlns:t='t' xmlns:s='s' xmlns:d='d' xmlns:x='x'>
          <o:automatic-styles>
           <s:style s:family='paragraph' s:name='P1' s:parent-style-name='Title'/>
           <s:style s:family='text' s:name='P1'><s:text-properties s:font-weight='bold'
             s:text-position='-33% 58%'/></s:style></o:automatic-styles>
          <o:body><o:text>{body}</o:text></o:body></o:document-content>"
    );
    written(&[("content.xml", &main), ("styles.xml", STYLES)]).unwrap()
}

#[test]
fn headings_have_the_numbers_of_the_outline() {
    let read = read_body(
        "<t:p t:style-name='P1'>All</t:p><t:h t:outline-level='1'>One</t:h>
         <t:h t:outline-level='2'>Inner</t:h><t:h t:outline-level='1'>Two</t:h>
         <t:p t:style-name='Quotations'>said</t:p>",
    );
    let wanted = "# All\n\n# 1&#46; One\n\n## Inner\n\n# 2&#46; Two\n\n> said";
    assert_eq!(read.text, wanted);
}

#[test]
fn white_space_counts_only_where_it_is_meant() {
    let read = read_body(
        "<t:p>a\n   <t:span t:style-name='P1'> b</t:span><t:s t:c='2'/>c<t:line-break/>d
         <t:note><t:note-citation>1</t:note-citation><t:note-body><t:p>Below</t:p></t:note-body>
         </t:note></t:p>",
    );
    let wanted = "a <strong><sub>b</sub></strong>&nbsp;&nbsp;c<br>d [^n0]\n\n[^n0]: Below";
    assert_eq!(read.text.replace("[^n0] \n", "[^n0]\n"), wanted);
}

#[test]
fn lists_and_tables_are_like_those_of_word() {
    let point = |words: &str| format!("<t:list-item><t:p>{words}</t:p></t:list-item>");
    let read = read_body(&format!(
        "<t:list t:style-name='L'><t:list-item><t:p>one</t:p><t:p>more</t:p><t:list>{}</t:list>
          </t:list-item>{}</t:list>
         <t:list t:style-name='L' t:continue-numbering='true'>{}</t:list>
         <x:table><x:table-header-rows><x:table-row><x:table-cell><t:p>a</t:p></x:table-cell>
          <x:covered-table-cell/></x:table-row></x:table-header-rows><x:table-row>
          <x:table-cell x:number-columns-repeated='2'><t:p>b</t:p></x:table-cell></x:table-row>
         </x:table>",
        point("inner"),
        point("two"),
        point("three"),
    ));
    let wanted = format!(
        "1. one\n\n   more\n\n   {}inner\n\n2. two\n3. three\n\n| a |  |\n| --- | --- |\n| b | b |",
        signs("1.a) ")
    );
    assert_eq!(read.text, wanted);
}

#[test]
fn frames_have_pictures_and_texts() {
    let read = read_body(
        "<t:p><d:frame s:width='2.54cm'><d:image x:href='Pictures/a.svm'/>
          <d:image x:href='./Pictures/a.png'/><s:desc>A stone</s:desc></d:frame></t:p>
         <t:p><t:bookmark t:name='here'/>x<t:a x:href='#One|outline'>link</t:a><d:frame>
          <d:text-box><t:p>boxed</t:p></d:text-box></d:frame></t:p>",
    );
    let wanted = "<img src=\"picture:0\" width=\"96\" alt=\"A stone\">\n\n\
                  x<a href=\"#One\">link</a>\n\n> boxed";
    assert_eq!(read.text, wanted);
    assert_eq!(read.pictures, ["Pictures/a.png"]);
    assert_eq!(read.places.len(), 1);
}
