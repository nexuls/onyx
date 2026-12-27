//! What is in a line of a text of Writer: words, pictures, links and notes.

use roxmltree::Node;

use super::super::block::{Block, Line, Look, Piece, add_words, in_one_line};
use super::{Reader, attribute, is_named};

/// Pixels for each unit of length.
const LENGTHS: [(&str, f32); 5] = [
    ("cm", 96.0 / 2.54),
    ("mm", 96.0 / 25.4),
    ("in", 96.0),
    ("pt", 96.0 / 72.0),
    ("px", 1.0),
];

/// Pictures that the helper can read, by the ends of their names.
const KNOWN: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "bmp"];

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
            if let Some(words) = child.text().filter(|_| child.is_text()) {
                add_words(line, &folded(words, ends_with_space(line)), look);
                continue;
            }
            match child.tag_name().name() {
                "span" => {
                    let mut look = look.clone();
                    self.styles.dress(&mut look, attribute(child, "style-name"));
                    self.runs(child, &look, line, boxes);
                }
                "a" => {
                    let mut look = look.clone();
                    look.link = attribute(child, "href").map(|it| place(it).into());
                    self.runs(child, &look, line, boxes);
                }
                "s" => {
                    let count = attribute(child, "c").and_then(|it| it.parse().ok());
                    // A space that is meant, unlike those between the lines of the file.
                    let spaces = "\u{a0}".repeat(count.unwrap_or(1).min(1000));
                    add_words(line, &spaces, look);
                }
                "tab" => add_words(line, "\t", look),
                "line-break" => line.push(Piece::Break),
                "note" => self.note(child, line),
                "bookmark" | "bookmark-start" | "reference-mark" | "reference-mark-start" => {
                    if let Some(name) = attribute(child, "name") {
                        line.push(Piece::Place(name.to_owned()));
                    }
                }
                "frame" => self.frame(child, line, boxes),
                // These say how something came to be, or stand elsewhere.
                "annotation" | "annotation-end" | "ruby-text" | "tracked-changes" | "script"
                | "title" | "desc" | "event-listeners" => {}
                // Fields, such as a date, have what they show as text in them.
                _ => self.runs(child, look, line, boxes),
            }
        }
    }

    fn note(&mut self, node: Node<'_, '_>, line: &mut Line) {
        let Some(body) = node.children().find(|it| is_named(*it, "note-body")) else {
            return;
        };
        let mut blocks = Vec::new();
        self.blocks(body, &mut blocks);
        line.push(Piece::Note(self.text.notes.len()));
        self.text.notes.push(in_one_line(blocks));
    }

    /// A picture, or a box with text in it.
    fn frame(&mut self, node: Node<'_, '_>, line: &mut Line, boxes: &mut Vec<Block>) {
        let words = node
            .children()
            .find(|it| is_named(*it, "desc") || is_named(*it, "title"));
        let words = words.and_then(|it| it.text()).unwrap_or_default();
        // One picture may be there in several formats.
        let names = node.children().filter(|it| is_named(*it, "image"));
        let mut names = names.filter_map(|it| attribute(it, "href"));
        let name = names.find(|name| {
            let end = name.rsplit('.').next().unwrap_or_default();
            KNOWN.iter().any(|it| end.eq_ignore_ascii_case(it))
        });
        if let Some(name) = name.filter(|it| !it.contains(':')) {
            line.push(Piece::Picture {
                number: self.text.picture(name.trim_start_matches("./")),
                width: attribute(node, "width").and_then(pixels),
                words: words.to_owned(),
            });
        }
        for text in node.children().filter(|it| is_named(*it, "text-box")) {
            let mut inside = Vec::new();
            self.blocks(text, &mut inside);
            // A picture with the words below it stands in a box as well.
            if let [Block::Paragraph(_, only)] = inside.as_slice()
                && only.iter().any(|it| matches!(it, Piece::Picture { .. }))
            {
                boxes.append(&mut inside);
            } else if !inside.is_empty() {
                boxes.push(Block::Aside(inside));
            }
        }
    }
}

/// All white space in the file is one space, as there are signs for more.
fn folded(words: &str, after_space: bool) -> String {
    let mut folded = String::with_capacity(words.len());
    let mut is_after = after_space;
    for letter in words.chars() {
        let is_space = matches!(letter, ' ' | '\n' | '\r' | '\t');
        if !is_space {
            folded.push(letter);
        } else if !is_after {
            folded.push(' ');
        }
        is_after = is_space;
    }
    folded
}

fn ends_with_space(line: &Line) -> bool {
    match line.last() {
        Some(Piece::Words(words, _)) => words.ends_with(' '),
        Some(
            Piece::Place(_) | Piece::Break | Piece::Picture { .. } | Piece::Note(_) | Piece::Sheet,
        ) => false,
        None => true,
    }
}

/// Links to headings are written as `#Title|outline`.
fn place(link: &str) -> String {
    let inside = link.strip_prefix('#');
    let name = inside.map(|it| it.split('|').next().unwrap_or(it));
    name.map_or_else(|| link.to_owned(), |name| format!("#{name}"))
}

fn pixels(length: &str) -> Option<u32> {
    let (unit, pixels) = LENGTHS.iter().find(|(unit, _)| length.ends_with(unit))?;
    let number = length.strip_suffix(unit)?.parse::<f32>().ok()?;
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "too large numbers stop at the end"
    )]
    let pixels = (number * pixels).round() as u32;
    (pixels > 0).then_some(pixels)
}
