//! Writes a [`Text`] as Markdown, for which there is a view already.

use std::fmt::Write as _;

use super::Written;
use super::block::{Block, Item, Line, Look, Mark, Piece, Side, Text};
use super::inline::{Rows, write_line, write_note};

/// The most bytes of a text. About 3,000 pages.
const MOST: usize = 8 << 20;

/// Nobody can read more of them beside each other.
const COLUMNS: usize = 64;

pub(super) fn write(text: Text) -> Written {
    let mut writer = Writer::default();
    writer.blocks(&text.blocks);
    writer.end_list();
    if !writer.is_cut {
        for (number, note) in text.notes.iter().enumerate() {
            writer.gap();
            write_note(number, note, &mut writer.out);
        }
    }
    Written {
        text: writer.out,
        places: writer.places,
        pictures: text.pictures,
        is_cut: writer.is_cut,
    }
}

#[derive(Default)]
struct Writer {
    out: String,
    /// Of names that links may lead to: the bytes of the blocks that have them.
    places: Vec<(String, usize, usize)>,
    /// The lists that are open, from the outermost.
    lists: Vec<Open>,
    /// A point of a list was written last, and nothing more of it.
    after_point: bool,
    is_cut: bool,
}

/// A list with a point that others may be in.
struct Open {
    /// How far the lines of this point stand to the right of those around it.
    indent: usize,
    /// Its number and the sign behind that. Another sign begins another list.
    number: Option<(u32, char)>,
}

impl Writer {
    fn blocks(&mut self, blocks: &[Block]) {
        for (position, block) in blocks.iter().enumerate() {
            if self.out.len() > MOST {
                self.is_cut = true;
                return;
            }
            if !matches!(block, Block::Item(_)) {
                self.end_list();
            }
            let start = self.out.len();
            match block {
                Block::Heading(level, line) => {
                    self.gap();
                    let signs = "#".repeat((*level).clamp(1, 6).into());
                    let _ = write!(self.out, "{signs} ");
                    write_line(line, Rows::One, &mut self.out);
                }
                Block::Paragraph(side, line) => self.paragraph(*side, line),
                Block::Item(item) => self.item(item),
                Block::Table(rows) => self.table(rows),
                Block::Aside(blocks) => self.aside(blocks),
                Block::Sheet => {
                    // It parts nothing at the ends, and once is enough.
                    let is_last = blocks[position + 1..]
                        .iter()
                        .all(|it| matches!(it, Block::Sheet));
                    if !self.out.is_empty() && !is_last && !self.out.ends_with("\n***") {
                        self.gap();
                        self.out.push_str("***");
                    }
                }
            }
            self.note_places(block, start);
        }
    }

    /// Between two blocks.
    fn gap(&mut self) {
        if !self.out.is_empty() {
            self.out.push_str("\n\n");
        }
    }

    fn paragraph(&mut self, side: Side, line: &Line) {
        self.gap();
        let side = match side {
            Side::Left => None,
            Side::Middle => Some("center"),
            Side::Right => Some("right"),
        };
        if let Some(side) = side {
            let _ = write!(self.out, "<div align=\"{side}\">\n\n");
        }
        write_line(line, Rows::Many, &mut self.out);
        if side.is_some() {
            self.out.push_str("\n\n</div>");
        }
    }

    fn end_list(&mut self) {
        self.lists.clear();
        self.after_point = false;
    }

    fn item(&mut self, item: &Item) {
        // Some begin with a point that is in no other.
        let depth = item.depth.min(self.lists.len());
        let indent = |lists: &[Open]| lists.iter().map(|it| it.indent).sum::<usize>();
        match &item.mark {
            Mark::Dot | Mark::Number(_) => {
                let before = self.lists.get(depth).and_then(|it| it.number);
                self.lists.truncate(depth);
                let number = match item.mark {
                    Mark::Number(number) => Some(match before {
                        Some((last, sign)) if last.checked_add(1) == Some(number) => (number, sign),
                        // The view would count on otherwise.
                        Some((_, '.')) => (number, ')'),
                        Some(_) | None => (number, '.'),
                    }),
                    Mark::Dot | Mark::Words(_) | Mark::None => None,
                };
                let mark = number.map_or("- ".into(), |(number, sign)| format!("{number}{sign} "));
                let indent = indent(&self.lists);
                // Points stand close together. But a list that begins with another number than
                // 1 needs space above it, or it would be taken for a text.
                let goes_on = match (number, before) {
                    (None | Some((1, _)), _) => true,
                    (Some((_, sign)), Some((_, before))) => sign == before,
                    (Some(_), None) => false,
                };
                if self.after_point && goes_on {
                    self.out.push('\n');
                } else {
                    self.gap();
                }
                let _ = write!(self.out, "{:indent$}{mark}", "");
                self.lists.push(Open {
                    indent: mark.len(),
                    number,
                });
            }
            Mark::Words(words) => {
                self.lists.truncate(depth);
                let indent = indent(&self.lists);
                self.gap();
                let _ = write!(self.out, "{:indent$}", "");
                self.out
                    .push_str(&"&emsp;".repeat(item.depth.min(8) - depth.min(8)));
                let words = Piece::Words(format!("{words} "), Look::default());
                write_line(&[words], Rows::Many, &mut self.out);
            }
            Mark::None => {
                let indent = indent(&self.lists[..(depth + 1).min(self.lists.len())]);
                self.lists.truncate(depth + 1);
                self.gap();
                let _ = write!(self.out, "{:indent$}", "");
            }
        }
        write_line(&item.line, Rows::Many, &mut self.out);
        self.after_point = matches!(item.mark, Mark::Dot | Mark::Number(_));
    }

    fn table(&mut self, rows: &[Vec<Line>]) {
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
        self.is_cut |= columns > COLUMNS;
        let columns = columns.min(COLUMNS);
        self.gap();
        for (number, row) in rows.iter().enumerate() {
            if self.out.len() > MOST {
                self.is_cut = true;
                break;
            }
            if number > 0 {
                self.out.push('\n');
            }
            self.out.push('|');
            for column in 0..columns {
                self.out.push(' ');
                let cell = row.get(column).map_or(&[][..], Vec::as_slice);
                write_line(cell, Rows::Many, &mut self.out);
                self.out.push_str(" |");
            }
            // Markdown knows no table without titles.
            if number == 0 {
                self.out.push_str("\n|");
                self.out.push_str(&" --- |".repeat(columns));
            }
        }
    }

    fn aside(&mut self, blocks: &[Block]) {
        let mut inner = Self::default();
        inner.blocks(blocks);
        self.is_cut |= inner.is_cut;
        if inner.out.is_empty() {
            return;
        }
        self.gap();
        let start = self.out.len();
        for (number, line) in inner.out.split('\n').enumerate() {
            if number > 0 {
                self.out.push('\n');
            }
            self.out.push_str("> ");
            self.out.push_str(line);
        }
        let end = self.out.len();
        let names = inner.places.into_iter().map(|(name, ..)| name);
        self.places.extend(names.map(|name| (name, start, end)));
    }

    fn note_places(&mut self, block: &Block, start: usize) {
        let line: &[Piece] = match block {
            Block::Heading(_, line)
            | Block::Paragraph(_, line)
            | Block::Item(Item { line, .. }) => line,
            Block::Table(_) | Block::Aside(_) | Block::Sheet => &[],
        };
        let end = self.out.len();
        let written = &self.out[start..];
        let start = end - written.trim_start().len();
        for piece in line {
            if let Piece::Place(name) = piece {
                self.places.push((name.clone(), start, end));
            }
        }
    }
}
