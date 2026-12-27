//! The styles of a text of Word: which paragraphs are headings, and how words look.
//!
//! A style takes over all that the style says that it is based on.

use std::collections::HashMap;

use roxmltree::{Document, Node};

use super::super::block::{Face, Look, Side};
use super::{Named as _, attribute, child, switch, value};

/// Nobody bases more styles on each other, except in a circle.
const DEEPEST: usize = 20;

/// Properties that are on or off, and what they do.
const FACES: [(&str, Face); 6] = [
    ("b", Face::Bold),
    ("i", Face::Italic),
    ("strike", Face::Struck),
    ("dstrike", Face::Struck),
    ("caps", Face::Capitals),
    ("vanish", Face::Hidden),
];

/// The colours for marking words, which have names. Lighter than those of Word where dark
/// letters could not be read on them.
const MARKERS: [(&str, &str); 15] = [
    ("yellow", "#fff176"),
    ("green", "#8bf08b"),
    ("cyan", "#80eaea"),
    ("magenta", "#f5a3f5"),
    ("blue", "#9db8ff"),
    ("red", "#ff9d9d"),
    ("darkBlue", "#8fa3e0"),
    ("darkCyan", "#7fc4c4"),
    ("darkGreen", "#8fce8f"),
    ("darkMagenta", "#cf9ccf"),
    ("darkRed", "#dc9a9a"),
    ("darkYellow", "#d6cf7a"),
    ("darkGray", "#b5b5b5"),
    ("lightGray", "#dcdcdc"),
    ("black", "#a8a8a8"),
];

/// How a paragraph is meant.
#[derive(Clone, Debug, Default)]
pub(super) struct Paragraph {
    pub(super) look: Look,
    pub(super) heading: Option<u8>,
    /// The name of its list, and the level in that.
    pub(super) list: Option<(String, usize)>,
    pub(super) side: Side,
    pub(super) begins_sheet: bool,
    pub(super) is_quote: bool,
    /// A line in a table of contents.
    pub(super) is_contents: bool,
}

#[derive(Default)]
pub(super) struct Styles {
    paragraphs: HashMap<String, Paragraph>,
    /// Those for words are kept as they are written, since they add to what is there.
    words: HashMap<String, Vec<(Face, bool)>>,
    /// Of paragraphs that name no style.
    usual: Paragraph,
}

impl Styles {
    /// A file without styles is read as well.
    pub(super) fn read(content: Option<String>) -> Self {
        let content = content.unwrap_or_default();
        let Ok(content) = Document::parse(&content) else {
            return Self::default();
        };
        let styles = content.root_element().children();
        let styles = styles.filter(|it| it.has_tag_name_of("style"));
        let styles: HashMap<_, _> = styles
            .filter_map(|it| Some((attribute(it, "styleId")?, it)))
            .collect();
        let mut read = Self::default();
        for (name, style) in &styles {
            let line = ancestry(*style, &styles);
            if attribute(*style, "type") == Some("character") {
                let faces = line.iter().filter_map(|it| child(*it, "rPr"));
                let faces = faces.flat_map(faces_of).collect();
                read.words.insert((*name).to_owned(), faces);
                continue;
            }
            let mut paragraph = Paragraph::default();
            for style in line {
                paragraph.take_name(value(style, "name").unwrap_or_default());
                if let Some(properties) = child(style, "pPr") {
                    paragraph.take(properties);
                }
                if let Some(properties) = child(style, "rPr") {
                    paragraph.look.take(properties);
                }
            }
            if attribute(*style, "default").is_some_and(|it| matches!(it, "1" | "true"))
                && attribute(*style, "type") == Some("paragraph")
            {
                read.usual = paragraph.clone();
            }
            read.paragraphs.insert((*name).to_owned(), paragraph);
        }
        read
    }

    /// A paragraph with these properties.
    pub(super) fn paragraph(&self, properties: Option<Node<'_, '_>>) -> Paragraph {
        let style = properties.and_then(|it| value(it, "pStyle"));
        let style = style.and_then(|style| self.paragraphs.get(style));
        let mut paragraph = style.unwrap_or(&self.usual).clone();
        if let Some(properties) = properties {
            paragraph.take(properties);
        }
        if paragraph.heading.is_some() {
            // They are bold anyway.
            paragraph.look = Look::default();
        }
        paragraph
    }

    /// Changes a look by the properties of some words.
    pub(super) fn dress(&self, look: &mut Look, properties: Node<'_, '_>) {
        let style = value(properties, "rStyle").and_then(|it| self.words.get(it));
        for (face, is_on) in style.into_iter().flatten() {
            look.set(*face, *is_on);
        }
        look.take(properties);
    }
}

/// The style and those that it is based on, from the most general one.
fn ancestry<'a, 'input>(
    style: Node<'a, 'input>,
    all: &HashMap<&str, Node<'a, 'input>>,
) -> Vec<Node<'a, 'input>> {
    let next = |it: &Node<'a, 'input>| all.get(value(*it, "basedOn")?).copied();
    let mut line: Vec<_> = std::iter::successors(Some(style), next)
        .take(DEEPEST)
        .collect();
    line.reverse();
    line
}

impl Paragraph {
    /// Word gives its own styles the same English names in every language.
    fn take_name(&mut self, name: &str) {
        let name = name.to_lowercase();
        if let Some(level) = name.strip_prefix("heading ") {
            self.heading = level.trim().parse().ok().or(self.heading);
        }
        self.heading = match name.as_str() {
            "title" => Some(1),
            // What stands in a table of contents is based on nothing, and is no heading.
            _ if name.starts_with("toc ") => None,
            _ => self.heading,
        };
        self.is_contents |= name.starts_with("toc ");
        self.is_quote |= matches!(name.as_str(), "quote" | "intense quote");
    }

    fn take(&mut self, properties: Node<'_, '_>) {
        if let Some(level) = value(properties, "outlineLvl") {
            // The tenth is the level of common text.
            self.heading = level
                .parse::<u8>()
                .ok()
                .filter(|it| *it < 9)
                .map(|it| it + 1);
        }
        if let Some(numbers) = child(properties, "numPr") {
            let before = self.list.take();
            let level = value(numbers, "ilvl").and_then(|it| it.parse().ok());
            let level = level.or(before.as_ref().map(|it| it.1)).unwrap_or(0);
            let list = value(numbers, "numId").map(str::to_owned);
            // `0` takes a paragraph out of the list of its style.
            let list = list.or(before.map(|it| it.0)).filter(|it| it != "0");
            self.list = list.map(|list| (list, level));
        }
        if let Some(side) = value(properties, "jc") {
            self.side = match side {
                "center" => Side::Middle,
                "right" | "end" => Side::Right,
                _ => Side::Left,
            };
        }
        if let Some(begins) = switch(properties, "pageBreakBefore") {
            self.begins_sheet = begins;
        }
    }
}

impl Look {
    fn take(&mut self, properties: Node<'_, '_>) {
        for (face, is_on) in faces_of(properties) {
            self.set(face, is_on);
        }
        if let Some(name) = value(properties, "highlight") {
            let known = MARKERS.iter().find(|(known, _)| *known == name);
            self.marker = known.map(|(_, colour)| *colour);
        }
    }
}

fn faces_of(properties: Node<'_, '_>) -> Vec<(Face, bool)> {
    let switches = FACES
        .iter()
        .filter_map(|(name, face)| Some((*face, switch(properties, name)?)));
    let mut faces: Vec<_> = switches.collect();
    if let Some(line) = switch(properties, "u") {
        faces.push((Face::Underlined, line));
    }
    // Some programs move the letters by themselves. One half point is only a correction.
    let moved = value(properties, "position").and_then(|it| it.parse::<i32>().ok());
    if let Some(moved) = moved {
        faces.push((Face::Raised, moved > 1));
        faces.push((Face::Lowered, moved < -1));
    }
    if let Some(height) = value(properties, "vertAlign") {
        faces.push((Face::Raised, height == "superscript"));
        faces.push((Face::Lowered, height == "subscript"));
    }
    faces
}
