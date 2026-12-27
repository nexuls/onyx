//! Tables of Word. Cells that reach over several columns or rows are followed by empty ones.

use roxmltree::Node;

use super::super::block::{Block, Line, in_one_line, shows};
use super::{Named as _, Reader, attribute, child, value};

/// Nobody can read more of them beside each other.
const COLUMNS: usize = 64;

impl Reader {
    pub(super) fn table(&mut self, node: Node<'_, '_>, out: &mut Vec<Block>) {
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
                "tr" => {
                    let is_gone = child(row, "trPr").is_some_and(|it| child(it, "del").is_some());
                    if !is_gone {
                        let mut cells = Vec::new();
                        self.cells(row, &mut cells);
                        out.push(cells);
                    }
                }
                "sdt" | "sdtContent" | "ins" | "moveTo" | "customXml" => self.rows(row, out),
                _ => {}
            }
        }
    }

    fn cells(&mut self, node: Node<'_, '_>, out: &mut Vec<Vec<Block>>) {
        for cell in node.children() {
            if !cell.has_tag_name_of("tc") {
                if matches!(cell.tag_name().name(), "sdt" | "sdtContent" | "customXml") {
                    self.cells(cell, out);
                }
                continue;
            }
            let properties = child(cell, "tcPr");
            let above = properties.and_then(|it| child(it, "vMerge"));
            let goes_on = above.is_some_and(|it| attribute(it, "val") != Some("restart"));
            let mut blocks = Vec::new();
            if !goes_on {
                self.blocks(cell, &mut blocks);
            }
            out.push(blocks);
            let span = properties.and_then(|it| value(it, "gridSpan")?.parse::<usize>().ok());
            let empty = span.unwrap_or(1).clamp(1, COLUMNS) - 1;
            out.extend(std::iter::repeat_with(Vec::new).take(empty));
        }
    }
}
