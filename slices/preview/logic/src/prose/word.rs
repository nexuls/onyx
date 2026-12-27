//! Reads `.docx`, the format of Word. Only for the helper, as files may be broken or hostile.
//!
//! What was taken out while changes were tracked is left out, and what was added is there.
//! Names are compared without their long addresses, since there are two sets of those.

use std::collections::HashMap;

use roxmltree::{Document, Node};

use self::numbering::Numbering;
use self::styles::Styles;
use super::block::{Block, Item, Line, Mark, Piece, Text, add_line, in_one_line};
use super::numbers::in_words;
use crate::office::{Link, Package};
use crate::picture::Unreadable;

mod numbering;
mod runs;
mod styles;
mod table;

pub(super) const MAIN: &str = "word/document.xml";

pub(super) fn read(package: &mut Package) -> Result<Text, Unreadable> {
    let main = package.text(MAIN).ok_or(Unreadable::Broken)?;
    let main = Document::parse(&main).map_err(|_| Unreadable::Broken)?;
    let mut reader = Reader {
        styles: Styles::read(package.text("word/styles.xml")),
        numbering: Numbering::read(package.text("word/numbering.xml")),
        links: package.links(MAIN),
        text: Text::default(),
        notes: Vec::new(),
        fields: Vec::new(),
    };
    let mut blocks = Vec::new();
    for body in main.root_element().children() {
        reader.blocks(body, &mut blocks);
    }
    reader.text.blocks = blocks;
    reader.read_notes(package);
    Ok(reader.text)
}

struct Reader {
    styles: Styles,
    numbering: Numbering,
    links: HashMap<String, Link>,
    text: Text,
    /// The notes that the text speaks of: whether they are at its end, and their name.
    notes: Vec<(Place, String)>,
    /// Fields that are open. They may go over many paragraphs, as a table of contents does.
    fields: Vec<Field>,
}

/// Where a note stands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    BelowPage,
    AtEnd,
}

/// Words that Word makes by itself, as a date, and what they are made from.
struct Field {
    order: String,
    /// The rest is what it made last time.
    is_order: bool,
}

impl Reader {
    fn blocks(&mut self, node: Node<'_, '_>, out: &mut Vec<Block>) {
        for child in node.children() {
            match child.tag_name().name() {
                "p" => self.paragraph(child, out),
                "tbl" => self.table(child, out),
                "AlternateContent" => {
                    if let Some(chosen) = chosen(child) {
                        self.blocks(chosen, out);
                    }
                }
                "sdt" | "sdtContent" | "ins" | "moveTo" | "customXml" | "smartTag" => {
                    self.blocks(child, out);
                }
                _ => {}
            }
        }
    }

    fn paragraph(&mut self, node: Node<'_, '_>, out: &mut Vec<Block>) {
        let properties = child(node, "pPr");
        let style = self.styles.paragraph(properties);
        let mut line = Line::new();
        if style.begins_sheet {
            line.push(Piece::Sheet);
        }
        let mut boxes = Vec::new();
        self.runs(node, &style.look, &mut line, &mut boxes);
        if style.is_contents {
            leave_page_number_out(&mut line);
        }
        // Word counts empty points too, but shows no number for them in most lists.
        let is_seen = super::block::shows(&line);
        let list = style.list.filter(|_| is_seen);
        let mark = list.and_then(|(list, level)| {
            let mark = self.numbering.next(&list, level)?;
            Some((level, mark))
        });
        match (style.heading, mark) {
            (Some(level), mark) => {
                if let Some(words) = mark.and_then(|(_, mark)| in_words(mark)) {
                    line.insert(0, Piece::Words(words, style.look.clone()));
                }
                add_line(out, &line, |line| Block::Heading(level, line));
            }
            (None, Some((depth, mark))) => {
                let mut mark = Some(mark);
                let mut items = Vec::new();
                add_line(&mut items, &line, |line| {
                    Block::Item(Item {
                        depth,
                        mark: Mark::None,
                        line,
                    })
                });
                // Only the first line of it, if a sheet begins in the middle.
                for item in &mut items {
                    if let Block::Item(item) = item {
                        item.mark = mark.take().unwrap_or(Mark::None);
                    }
                }
                out.extend(items);
            }
            (None, None) if style.is_quote => {
                add_line(out, &line, |line| {
                    Block::Aside(vec![Block::Paragraph(style.side, line)])
                });
            }
            (None, None) => add_line(out, &line, |line| Block::Paragraph(style.side, line)),
        }
        out.extend(boxes);
    }

    /// Notes stand in files of their own, and may speak of further ones.
    fn read_notes(&mut self, package: &mut Package) {
        let files = [
            (Place::BelowPage, "footnote", "word/footnotes.xml"),
            (Place::AtEnd, "endnote", "word/endnotes.xml"),
        ];
        let mut found: HashMap<usize, Line> = HashMap::new();
        for (place, kind, file) in files {
            if !self.notes.iter().any(|(it, _)| *it == place) {
                continue;
            }
            let Some(content) = package.text(file) else {
                continue;
            };
            let Ok(content) = Document::parse(&content) else {
                continue;
            };
            self.links = package.links(file);
            for note in content.root_element().children() {
                let name = attribute(note, "id").filter(|_| note.has_tag_name_of(kind));
                let number = self
                    .notes
                    .iter()
                    .position(|(it, known)| *it == place && Some(known.as_str()) == name);
                if let Some(number) = number {
                    let mut blocks = Vec::new();
                    self.fields.clear();
                    self.blocks(note, &mut blocks);
                    found.insert(number, in_one_line(blocks));
                }
            }
        }
        let count = self.notes.len();
        let notes = (0..count).map(|number| found.remove(&number).unwrap_or_default());
        self.text.notes = notes.collect();
    }
}

/// A table of contents says on which page something is. Here are no pages.
fn leave_page_number_out(line: &mut Line) {
    let is_number = |piece: &Piece| match piece {
        Piece::Words(words, _) => words.trim().chars().all(|it| it.is_ascii_digit()),
        Piece::Place(_) => true,
        Piece::Break | Piece::Picture { .. } | Piece::Note(_) | Piece::Sheet => false,
    };
    while line.len() > 1 && line.last().is_some_and(is_number) {
        line.pop();
    }
    if let Some(Piece::Words(words, _)) = line.last_mut() {
        if let Some((before, number)) = words.rsplit_once('\t')
            && number.trim().chars().all(|it| it.is_ascii_digit())
        {
            words.truncate(before.len());
        }
        words.truncate(words.trim_end().len());
    }
}

/// Of the ways in which something is written for newer and older programs, the first.
fn chosen<'a, 'input>(node: Node<'a, 'input>) -> Option<Node<'a, 'input>> {
    child(node, "Choice").or_else(|| child(node, "Fallback"))
}

fn child<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    node.children().find(|it| it.has_tag_name_of(name))
}

fn attribute<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    let mut attributes = node.attributes();
    let found = attributes.find(|it| it.name() == name);
    found.map(|it| it.value())
}

/// The value of a property that has only one.
fn value<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    attribute(child(node, name)?, "val")
}

/// Whether a property is on, off, or not spoken of.
fn switch(node: Node<'_, '_>, name: &str) -> Option<bool> {
    let property = child(node, name)?;
    let value = attribute(property, "val");
    Some(!matches!(value, Some("0" | "false" | "off" | "none")))
}

trait Named {
    fn has_tag_name_of(&self, name: &str) -> bool;
}

impl Named for Node<'_, '_> {
    fn has_tag_name_of(&self, name: &str) -> bool {
        self.is_element() && self.tag_name().name() == name
    }
}
