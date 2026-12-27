//! What is in a line of a text of Word: words, pictures, links and notes.

use std::rc::Rc;

use roxmltree::Node;

use super::super::block::{Block, Line, Look, Piece, add_words};
use super::{Field, Named as _, Place, Reader, attribute, child, chosen};

/// So many units of Word make a pixel.
const UNITS: u64 = 9525;

/// Signs from the fonts of Microsoft, which others do not have.
const SIGNS: [(u32, char); 10] = [
    (0xF0A8, '☐'),
    (0xF06F, '☐'),
    (0xF0FE, '☑'),
    (0xF0FC, '✓'),
    (0xF0FB, '✗'),
    (0xF0E0, '→'),
    (0xF0E8, '→'),
    (0xF04A, '☺'),
    (0xF04C, '☹'),
    (0xF0D8, '▸'),
];

impl Reader {
    /// Adds what is in a paragraph. Boxes that hang on it go to `boxes`.
    pub(super) fn runs(
        &mut self,
        node: Node<'_, '_>,
        look: &Look,
        line: &mut Line,
        boxes: &mut Vec<Block>,
    ) {
        for child in node.children() {
            match child.tag_name().name() {
                "r" => self.run(child, look, line, boxes),
                "hyperlink" => {
                    let mut look = look.clone();
                    look.link = self.target(child).or(look.link);
                    self.runs(child, &look, line, boxes);
                }
                "fldSimple" => {
                    let mut look = look.clone();
                    let order = attribute(child, "instr").unwrap_or_default();
                    look.link = link_of(order).or(look.link);
                    self.runs(child, &look, line, boxes);
                }
                "bookmarkStart" => {
                    if let Some(name) = attribute(child, "name") {
                        line.push(Piece::Place(name.to_owned()));
                    }
                }
                // Formulas are only their letters.
                "oMath" | "oMathPara" => {
                    let letters = child.descendants().filter(|it| it.has_tag_name_of("t"));
                    let letters: String = letters.filter_map(|it| it.text()).collect();
                    add_words(line, &letters, look);
                }
                "AlternateContent" => {
                    if let Some(chosen) = chosen(child) {
                        self.runs(chosen, look, line, boxes);
                    }
                }
                "ins" | "moveTo" | "sdt" | "sdtContent" | "smartTag" | "customXml" | "dir"
                | "bdo" => self.runs(child, look, line, boxes),
                _ => {}
            }
        }
    }

    fn run(&mut self, node: Node<'_, '_>, look: &Look, line: &mut Line, boxes: &mut Vec<Block>) {
        let mut look = look.clone();
        if let Some(properties) = child(node, "rPr") {
            self.styles.dress(&mut look, properties);
        }
        self.parts(node, &look, line, boxes);
    }

    fn parts(&mut self, run: Node<'_, '_>, look: &Look, line: &mut Line, boxes: &mut Vec<Block>) {
        for part in run.children() {
            let name = part.tag_name().name();
            match name {
                "fldChar" => self.field(part),
                "instrText" => {
                    if let Some(field) = self.fields.last_mut().filter(|it| it.is_order) {
                        field.order.push_str(part.text().unwrap_or_default());
                    }
                }
                // Words of an order that is not complete yet.
                _ if self.fields.iter().any(|it| it.is_order) => {}
                "t" => add_words(line, part.text().unwrap_or_default(), &self.linked(look)),
                "tab" | "ptab" => add_words(line, "\t", &self.linked(look)),
                "noBreakHyphen" => add_words(line, "\u{2011}", look),
                "sym" => add_words(line, &sign(part), look),
                "br" => match attribute(part, "type") {
                    Some("page") => line.push(Piece::Sheet),
                    Some("column") => {}
                    _ => line.push(Piece::Break),
                },
                "cr" => line.push(Piece::Break),
                "drawing" | "pict" | "object" => self.drawing(part, line, boxes),
                "footnoteReference" => self.note(part, Place::BelowPage, line),
                "endnoteReference" => self.note(part, Place::AtEnd, line),
                "AlternateContent" => {
                    if let Some(chosen) = chosen(part) {
                        self.parts(chosen, look, line, boxes);
                    }
                }
                _ => {}
            }
        }
    }

    fn field(&mut self, mark: Node<'_, '_>) {
        match attribute(mark, "fldCharType") {
            Some("begin") => self.fields.push(Field {
                order: String::new(),
                is_order: true,
            }),
            Some("separate") => {
                if let Some(field) = self.fields.last_mut() {
                    field.is_order = false;
                }
            }
            Some("end") => drop(self.fields.pop()),
            _ => {}
        }
    }

    /// The same look, but as a link where a field says so.
    fn linked(&self, look: &Look) -> Look {
        let mut look = look.clone();
        if look.link.is_none() {
            let mut fields = self.fields.iter().rev();
            look.link = fields.find_map(|field| link_of(&field.order));
        }
        look
    }

    fn target(&self, link: Node<'_, '_>) -> Option<Rc<str>> {
        let place = attribute(link, "anchor").map(|place| format!("#{place}"));
        let outside = attribute(link, "id").and_then(|id| self.links.get(id));
        let outside = outside.filter(|it| it.is_outside);
        let address = match outside {
            Some(link) => link.target.clone() + &place.unwrap_or_default(),
            None => place?,
        };
        Some(address.into())
    }

    fn note(&mut self, mark: Node<'_, '_>, place: Place, line: &mut Line) {
        let Some(name) = attribute(mark, "id") else {
            return;
        };
        let mut notes = self.notes.iter();
        let known = notes.position(|(it, known)| *it == place && known == name);
        let number = known.unwrap_or_else(|| {
            self.notes.push((place, name.to_owned()));
            self.notes.len() - 1
        });
        line.push(Piece::Note(number));
    }

    /// A picture, or a box with text in it. Shapes and charts have neither.
    fn drawing(&mut self, node: Node<'_, '_>, line: &mut Line, boxes: &mut Vec<Block>) {
        let find = |name: &str| node.descendants().find(|it| it.has_tag_name_of(name));
        let words = find("docPr").and_then(|it| attribute(it, "descr"));
        let words = words.unwrap_or_default();
        let width = find("extent").and_then(|it| attribute(it, "cx")?.parse::<u64>().ok());
        let width = width.and_then(|it| u32::try_from(it / UNITS).ok());
        for part in node.descendants() {
            let name = match part.tag_name().name() {
                "blip" => attribute(part, "embed"),
                "imagedata" => attribute(part, "id"),
                _ => None,
            };
            let file = name.and_then(|name| self.links.get(name));
            let Some(file) = file.filter(|it| !it.is_outside) else {
                continue;
            };
            line.push(Piece::Picture {
                number: self.text.picture(&file.target),
                width: width.filter(|it| *it > 0),
                words: words.to_owned(),
            });
        }
        let texts = node.descendants();
        let texts = texts.filter(|it| it.has_tag_name_of("txbxContent"));
        // A box in a box comes with the outer one.
        let outer = texts.filter(|it| {
            let mut around = it.ancestors().skip(1).take_while(|it| *it != node);
            !around.any(|it| it.has_tag_name_of("txbxContent"))
        });
        for text in outer {
            let mut inside = Vec::new();
            self.blocks(text, &mut inside);
            if !inside.is_empty() {
                boxes.push(Block::Aside(inside));
            }
        }
    }
}

/// Of a field as `HYPERLINK "https://…" \l "place"`.
fn link_of(order: &str) -> Option<Rc<str>> {
    let rest = order.trim_start().strip_prefix("HYPERLINK")?;
    let mut parts = rest.split('"');
    let mut address = String::new();
    while let (Some(before), Some(word)) = (parts.next(), parts.next()) {
        match before.trim().rsplit(' ').next() {
            Some("") => address.push_str(word),
            Some("\\l") => {
                address.push('#');
                address.push_str(word);
            }
            // As the words that are shown when the mouse rests on it.
            _ => {}
        }
    }
    (!address.is_empty()).then(|| address.into())
}

fn sign(node: Node<'_, '_>) -> String {
    let code = attribute(node, "char").and_then(|it| u32::from_str_radix(it, 16).ok());
    let Some(code) = code else {
        return String::new();
    };
    let known = SIGNS.iter().find(|(known, _)| *known == code);
    let is_private = (0xF000..0xF100).contains(&code);
    let letter = match known {
        Some((_, letter)) => Some(*letter),
        None if is_private => Some('•'),
        None => char::from_u32(code),
    };
    letter.map_or_default(String::from)
}
