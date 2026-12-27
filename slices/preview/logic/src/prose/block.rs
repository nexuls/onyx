//! What a text is made of, however the file writes it: [`Block`]s one below the other, and
//! in them [`Piece`]s one after the other.

use std::collections::BTreeSet;
use std::rc::Rc;

/// A whole text, before it is written down for the app.
#[derive(Debug, Default)]
pub(super) struct Text {
    pub(super) blocks: Vec<Block>,
    /// The notes below or behind the text, in the order in which it speaks of them.
    pub(super) notes: Vec<Line>,
    /// Names of the pictures in the archive.
    pub(super) pictures: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Block {
    /// From 1 for the largest.
    Heading(u8, Line),
    Paragraph(Side, Line),
    Item(Item),
    /// Rows of cells. They may have different lengths.
    Table(Vec<Vec<Line>>),
    /// Stands apart from the rest, like a quotation or a box with a text.
    Aside(Vec<Block>),
    /// Here a new sheet of paper begins, because somebody wanted so.
    Sheet,
}

/// A point of a list.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Item {
    /// In how many other lists its list is.
    pub(super) depth: usize,
    pub(super) mark: Mark,
    pub(super) line: Line,
}

/// What stands in front of a point.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Mark {
    Dot,
    /// As in `3.`
    Number(u32),
    /// Any other, as in `3.1` or `(c)`.
    Words(String),
    /// Nothing, since it belongs to the point before.
    None,
}

/// To which side the lines of a paragraph lean.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Side {
    #[default]
    Left,
    Middle,
    Right,
}

pub(super) type Line = Vec<Piece>;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Piece {
    Words(String, Look),
    Break,
    /// The number of a picture.
    Picture {
        number: usize,
        /// In pixels, if the file says it.
        width: Option<u32>,
        /// For those who cannot see it.
        words: String,
    },
    /// The number of a note.
    Note(usize),
    /// A name for this place. Links may lead here.
    Place(String),
    /// See [`Block::Sheet`]. Only while a paragraph is read.
    Sheet,
}

/// How words look.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Look {
    pub(super) faces: BTreeSet<Face>,
    /// The colour behind them, as in `#ffff00`.
    pub(super) marker: Option<&'static str>,
    pub(super) link: Option<Rc<str>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Face {
    Bold,
    Italic,
    Underlined,
    Struck,
    Raised,
    Lowered,
    /// Written in capitals, whatever the file has.
    Capitals,
    /// Not to be seen.
    Hidden,
}

impl Look {
    pub(super) fn set(&mut self, face: Face, is_on: bool) {
        if is_on {
            self.faces.insert(face);
        } else {
            self.faces.remove(&face);
        }
    }
}

impl Text {
    /// The number of a picture. Many texts show the same one more than once.
    pub(super) fn picture(&mut self, name: &str) -> usize {
        let known = self.pictures.iter().position(|it| it == name);
        known.unwrap_or_else(|| {
            self.pictures.push(name.to_owned());
            self.pictures.len() - 1
        })
    }
}

/// Adds words in this look, unless nobody shall see them.
pub(super) fn add_words(line: &mut Line, words: &str, look: &Look) {
    if words.is_empty() || look.faces.contains(&Face::Hidden) {
        return;
    }
    let words = if look.faces.contains(&Face::Capitals) {
        words.to_uppercase()
    } else {
        words.to_owned()
    };
    // Files cut words into pieces wherever somebody has changed something.
    if let Some(Piece::Words(before, same)) = line.last_mut()
        && same == look
    {
        before.push_str(&words);
    } else {
        line.push(Piece::Words(words, look.clone()));
    }
}

/// Whether there is something to see in it.
pub(super) fn shows(line: &[Piece]) -> bool {
    line.iter().any(|piece| match piece {
        Piece::Words(words, _) => !words.trim().is_empty(),
        Piece::Picture { .. } | Piece::Note(_) => true,
        Piece::Break | Piece::Place(_) | Piece::Sheet => false,
    })
}

/// Adds a paragraph, and what of it begins on a new sheet. Empty ones only make space.
pub(super) fn add_line(blocks: &mut Vec<Block>, line: &[Piece], block: impl Fn(Line) -> Block) {
    let parts = line.split(|piece| *piece == Piece::Sheet);
    for (number, part) in parts.enumerate() {
        if number > 0 {
            blocks.push(Block::Sheet);
        }
        if shows(part) {
            blocks.push(block(part.to_vec()));
        }
    }
}

/// Everything in one line with breaks, for a cell or a note.
pub(super) fn in_one_line(blocks: Vec<Block>) -> Line {
    let mut all = Line::new();
    for block in blocks {
        let lines = match block {
            Block::Heading(_, line) | Block::Paragraph(_, line) => vec![line],
            Block::Item(Item { depth, mark, line }) => {
                let mark = match mark {
                    Mark::Dot => "• ".to_owned(),
                    Mark::Number(number) => format!("{number}. "),
                    Mark::Words(words) => format!("{words} "),
                    Mark::None => String::new(),
                };
                let words = format!("{}{mark}", "\t".repeat(depth));
                let mut whole = vec![Piece::Words(words, Look::default())];
                whole.extend(line);
                vec![whole]
            }
            Block::Table(rows) => rows
                .into_iter()
                .map(|row| {
                    let gap = Piece::Words("\t".into(), Look::default());
                    row.into_iter()
                        .flat_map(|cell| cell.into_iter().chain([gap.clone()]))
                        .collect()
                })
                .collect(),
            Block::Aside(blocks) => vec![in_one_line(blocks)],
            Block::Sheet => continue,
        };
        for line in lines {
            if !all.is_empty() {
                all.push(Piece::Break);
            }
            all.extend(line);
        }
    }
    all
}
