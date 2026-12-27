//! Reads `.odt`, the format of Writer. Only for the helper, as files may be broken or
//! hostile.

use roxmltree::{Document, Node};

use self::styles::Styles;
use super::block::{
    Block, Item, Line, Look, Mark, Piece, Side, Text, add_line, in_one_line, shows,
};
use super::numbers::{Counter, in_words};
use crate::office::Package;
use crate::picture::Unreadable;

mod runs;
mod styles;

pub(super) const MAIN: &str = "content.xml";

/// Nobody can read more of them beside each other.
const COLUMNS: usize = 64;

pub(super) fn read(package: &mut Package) -> Result<Text, Unreadable> {
    let main = package.text(MAIN).ok_or(Unreadable::Broken)?;
    let main = Document::parse(&main).map_err(|_| Unreadable::Broken)?;
    let shared = package.text("styles.xml").unwrap_or_default();
    let shared = Document::parse(&shared).ok();
    let styles = Styles::read(shared.iter().chain([&main]));
    let mut reader = Reader {
        headings: styles.headings(),
        styles,
        text: Text::default(),
        last_list: None,
    };
    let mut blocks = Vec::new();
    let body = main.descendants().find(|it| is(*it, "text", "body"));
    let body = body.or_else(|| {
        main.descendants()
            .find(|it| is(*it, "body", "document-content"))
    });
    reader.blocks(body.ok_or(Unreadable::Broken)?, &mut blocks);
    reader.text.blocks = blocks;
    Ok(reader.text)
}

struct Reader {
    styles: Styles,
    /// Counts the headings.
    headings: Counter,
    text: Text,
    /// Of the list that ended last. Another one may go on with it.
    last_list: Option<Counter>,
}

/// The list that is read.
struct List {
    style: String,
    counter: Counter,
}

impl Reader {
    fn blocks(&mut self, node: Node<'_, '_>, out: &mut Vec<Block>) {
        for child in node.children() {
            match child.tag_name().name() {
                "p" | "h" => self.paragraph(child, None, out),
                "list" => {
                    let style = attribute(child, "style-name").unwrap_or_default();
                    let goes_on = attribute(child, "continue-numbering") == Some("true")
                        || attribute(child, "continue-list").is_some();
                    let before = self.last_list.take().filter(|_| goes_on);
                    let mut list = List {
                        style: style.to_owned(),
                        counter: before.unwrap_or_else(|| self.styles.list(style)),
                    };
                    self.points(child, 0, &mut list, out);
                    self.last_list = Some(list.counter);
                }
                "table" => self.table(child, out),
                "frame" | "g" | "custom-shape" | "a" => {
                    let (mut line, mut boxes) = (Line::new(), Vec::new());
                    self.runs(child, &Look::default(), &mut line, &mut boxes);
                    add_line(out, &line, |line| Block::Paragraph(Side::Left, line));
                    out.extend(boxes);
                }
                "section" | "table-of-content" | "illustration-index" | "table-index"
                | "object-index" | "user-index" | "alphabetical-index" | "bibliography"
                | "index-body" | "index-title" => self.blocks(child, out),
                _ => {}
            }
        }
    }

    /// `point` is what it is in a list: how deep it is, and its mark.
    fn paragraph(
        &mut self,
        node: Node<'_, '_>,
        point: Option<(usize, Mark)>,
        out: &mut Vec<Block>,
    ) {
        let style = self.styles.paragraph(attribute(node, "style-name"));
        let level = is_named(node, "h").then(|| {
            let level = attribute(node, "outline-level").and_then(|it| it.parse().ok());
            level.unwrap_or(1)
        });
        let heading = level.or(style.is_title.then_some(1));
        let look = if heading.is_some() {
            // They are bold anyway.
            Look::default()
        } else {
            style.look
        };
        let mut line = Line::new();
        if style.begins_sheet {
            line.push(Piece::Sheet);
        }
        let mut boxes = Vec::new();
        self.runs(node, &look, &mut line, &mut boxes);
        let side = style.side;
        match (heading, point) {
            (Some(heading), point) => {
                let is_counted = level.is_some() && shows(&line);
                // Some headings are points of a list, which counts them too.
                let mark = match point {
                    Some((_, mark @ (Mark::Number(_) | Mark::Words(_)))) => Some(mark),
                    _ if is_counted && attribute(node, "is-list-header") != Some("true") => {
                        Some(self.headings.next(usize::from(heading.max(1)) - 1))
                    }
                    _ => None,
                };
                if let Some(words) = mark.and_then(in_words) {
                    line.insert(0, Piece::Words(words, look));
                }
                add_line(out, &line, |line| Block::Heading(heading, line));
            }
            (None, Some((depth, mark))) => {
                add_line(out, &line, |line| {
                    Block::Item(Item {
                        depth,
                        mark: mark.clone(),
                        line,
                    })
                });
            }
            (None, None) if style.is_quote => add_line(out, &line, |line| {
                Block::Aside(vec![Block::Paragraph(side, line)])
            }),
            (None, None) => add_line(out, &line, |line| Block::Paragraph(side, line)),
        }
        out.extend(boxes);
    }

    fn points(&mut self, node: Node<'_, '_>, depth: usize, list: &mut List, out: &mut Vec<Block>) {
        for point in node.children() {
            let is_header = is_named(point, "list-header");
            if !is_header && !is_named(point, "list-item") {
                continue;
            }
            if let Some(start) = attribute(point, "start-value").and_then(|it| it.parse().ok()) {
                list.counter.set(depth, start);
            }
            // Only the first paragraph has a mark, and a point may have only another list.
            let mut has_mark = is_header;
            for child in point.children() {
                match child.tag_name().name() {
                    "p" | "h" => {
                        let mark = if has_mark {
                            Mark::None
                        } else {
                            list.counter.next(depth)
                        };
                        has_mark = true;
                        self.paragraph(child, Some((depth, mark)), out);
                    }
                    "list" => self.inner_list(child, depth + 1, list, out),
                    _ => {}
                }
            }
        }
    }

    /// A list in another one takes its style, unless it has its own.
    fn inner_list(
        &mut self,
        node: Node<'_, '_>,
        depth: usize,
        list: &mut List,
        out: &mut Vec<Block>,
    ) {
        match attribute(node, "style-name").filter(|it| *it != list.style) {
            Some(style) => {
                let mut own = List {
                    style: style.to_owned(),
                    counter: self.styles.list(style),
                };
                self.points(node, depth, &mut own, out);
            }
            None => self.points(node, depth, list, out),
        }
    }

    fn table(&mut self, node: Node<'_, '_>, out: &mut Vec<Block>) {
        let mut rows = Vec::new();
        self.rows(node, &mut rows);
        // A table with one cell is a frame around a text.
        if let [row] = rows.as_mut_slice()
            && let [cell] = row.as_mut_slice()
        {
            let inside = std::mem::take(cell);
            if !inside.is_empty() {
                out.push(Block::Aside(inside));
            }
            return;
        }
        let rows: Vec<Vec<Line>> = rows
            .into_iter()
            .map(|row| row.into_iter().map(in_one_line).collect())
            .collect();
        if rows.iter().flatten().any(|cell| shows(cell)) {
            out.push(Block::Table(rows));
        }
    }

    fn rows(&mut self, node: Node<'_, '_>, out: &mut Vec<Vec<Vec<Block>>>) {
        for row in node.children() {
            match row.tag_name().name() {
                "table-row" => {
                    let mut cells = Vec::new();
                    for cell in row.children() {
                        let is_covered = is_named(cell, "covered-table-cell");
                        if !is_covered && !is_named(cell, "table-cell") {
                            continue;
                        }
                        let mut blocks = Vec::new();
                        if !is_covered {
                            self.blocks(cell, &mut blocks);
                        }
                        let times = attribute(cell, "number-columns-repeated");
                        let times = times.and_then(|it| it.parse::<usize>().ok()).unwrap_or(1);
                        cells.extend(std::iter::repeat_n(blocks, times.clamp(1, COLUMNS)));
                    }
                    out.push(cells);
                }
                "table-header-rows" | "table-rows" | "table-row-group" => self.rows(row, out),
                _ => {}
            }
        }
    }
}

fn is_named(node: Node<'_, '_>, name: &str) -> bool {
    node.is_element() && node.tag_name().name() == name
}

/// Whether it has this name, and is in one of the other.
fn is(node: Node<'_, '_>, name: &str, parent: &str) -> bool {
    is_named(node, name) && node.parent().is_some_and(|it| is_named(it, parent))
}

fn attribute<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    let mut attributes = node.attributes();
    let found = attributes.find(|it| it.name() == name);
    found.map(|it| it.value())
}
