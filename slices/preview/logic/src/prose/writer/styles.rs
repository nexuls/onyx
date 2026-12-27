//! The styles of a text of Writer. Most of them were made by the program for a few words,
//! and are based on those that the user knows.

use std::collections::HashMap;

use roxmltree::{Document, Node};

use super::super::block::{Face, Look, Side};
use super::super::numbers::{Counter, Digits, Form, LEVELS};
use super::{attribute, is_named};

/// Nobody bases more styles on each other, except in a circle.
const DEEPEST: usize = 20;

/// How a paragraph is meant.
#[derive(Clone, Debug, Default)]
pub(super) struct Paragraph {
    pub(super) look: Look,
    pub(super) side: Side,
    pub(super) begins_sheet: bool,
    pub(super) is_title: bool,
    pub(super) is_quote: bool,
}

#[derive(Default)]
pub(super) struct Styles {
    /// By their family and their name, as two families may use one name.
    all: HashMap<(String, String), Style>,
    lists: HashMap<String, Vec<Form>>,
    outline: Vec<Form>,
}

#[derive(Default)]
struct Style {
    parent: Option<String>,
    faces: Vec<(Face, bool)>,
    side: Option<Side>,
    begins_sheet: Option<bool>,
}

impl Styles {
    pub(super) fn read<'a>(files: impl Iterator<Item = &'a Document<'a>>) -> Self {
        let mut read = Self::default();
        for node in files.flat_map(Document::descendants) {
            match node.tag_name().name() {
                "style" => {
                    let family = attribute(node, "family").unwrap_or_default().to_owned();
                    if let Some(name) = attribute(node, "name") {
                        let style = Style::read(node);
                        read.all.insert((family, name.to_owned()), style);
                    }
                }
                "list-style" => {
                    if let Some(name) = attribute(node, "name") {
                        read.lists.insert(name.to_owned(), forms(node));
                    }
                }
                "outline-style" => read.outline = forms(node),
                _ => {}
            }
        }
        read
    }

    pub(super) fn headings(&self) -> Counter {
        Counter::new(self.outline.clone())
    }

    /// Counts the points of a new list.
    pub(super) fn list(&self, name: &str) -> Counter {
        Counter::new(self.lists.get(name).cloned().unwrap_or_default())
    }

    pub(super) fn paragraph(&self, name: Option<&str>) -> Paragraph {
        let mut paragraph = Paragraph::default();
        for (name, style) in self.ancestry("paragraph", name) {
            paragraph.is_title |= name == "Title";
            paragraph.is_quote |= name == "Quotations";
            for (face, is_on) in &style.faces {
                paragraph.look.set(*face, *is_on);
            }
            paragraph.side = style.side.unwrap_or(paragraph.side);
            paragraph.begins_sheet = style.begins_sheet.unwrap_or(paragraph.begins_sheet);
        }
        paragraph
    }

    /// Changes a look by the style of some words.
    pub(super) fn dress(&self, look: &mut Look, name: Option<&str>) {
        for (_, style) in self.ancestry("text", name) {
            for (face, is_on) in &style.faces {
                look.set(*face, *is_on);
            }
        }
    }

    /// The style and those that it is based on, from the most general one.
    fn ancestry<'a>(&'a self, family: &str, name: Option<&'a str>) -> Vec<(&'a str, &'a Style)> {
        let find = |name: &'a str| {
            let style = self.all.get(&(family.to_owned(), name.to_owned()))?;
            Some((name, style))
        };
        let first = name.and_then(find);
        let next = |(_, style): &(&'a str, &'a Style)| find(style.parent.as_deref()?);
        let mut line: Vec<_> = std::iter::successors(first, next).take(DEEPEST).collect();
        line.reverse();
        line
    }
}

impl Style {
    fn read(node: Node<'_, '_>) -> Self {
        let mut style = Self {
            parent: attribute(node, "parent-style-name").map(str::to_owned),
            ..Self::default()
        };
        for properties in node.children() {
            if is_named(properties, "text-properties") {
                style.faces = faces(properties);
            } else if is_named(properties, "paragraph-properties") {
                style.side = attribute(properties, "text-align").map(|side| match side {
                    "center" => Side::Middle,
                    "end" | "right" => Side::Right,
                    _ => Side::Left,
                });
                let begins = attribute(properties, "break-before");
                style.begins_sheet = begins.map(|it| it == "page");
            }
        }
        style
    }
}

fn faces(properties: Node<'_, '_>) -> Vec<(Face, bool)> {
    let is_heavy = |weight: &str| {
        let weight = weight.parse::<u16>();
        weight.map_or_else(|_| None, |it| Some(it >= 600))
    };
    let mut faces = Vec::new();
    for property in properties.attributes() {
        let value = property.value();
        let (face, is_on) = match property.name() {
            "font-weight" => (Face::Bold, is_heavy(value).unwrap_or(value == "bold")),
            "font-style" => (Face::Italic, matches!(value, "italic" | "oblique")),
            "text-underline-style" => (Face::Underlined, value != "none"),
            "text-line-through-style" => (Face::Struck, value != "none"),
            "text-transform" => (Face::Capitals, value == "uppercase"),
            "display" => (Face::Hidden, value == "none"),
            "text-position" => {
                // As in `super 58%` or `-33% 58%`.
                let height = value.split(' ').next().unwrap_or_default();
                let number = height.trim_end_matches('%').parse::<f32>().unwrap_or(0.0);
                faces.push((Face::Lowered, height == "sub" || number < 0.0));
                (Face::Raised, height == "super" || number > 0.0)
            }
            _ => continue,
        };
        faces.push((face, is_on));
    }
    faces
}

fn forms(list: Node<'_, '_>) -> Vec<Form> {
    let mut forms = vec![Form::Dot; LEVELS];
    for level in list.children() {
        let number = attribute(level, "level").and_then(|it| it.parse::<usize>().ok());
        let number = number.and_then(|it| it.checked_sub(1));
        let Some((number, form)) = number.and_then(|it| Some((it, forms.get_mut(it)?))) else {
            continue;
        };
        if !matches!(
            level.tag_name().name(),
            "list-level-style-number" | "outline-level-style"
        ) {
            continue;
        }
        let digits = match attribute(level, "num-format").unwrap_or_default() {
            "" => Digits::None,
            "a" => Digits::SmallLetters,
            "A" => Digits::Letters,
            "i" => Digits::SmallRoman,
            "I" => Digits::Roman,
            _ => Digits::Usual,
        };
        let start = attribute(level, "start-value").and_then(|it| it.parse().ok());
        *form = Form::Counted {
            digits,
            start: start.unwrap_or(1),
            words: words(level, number + 1, digits),
        };
    }
    forms
}

/// What stands around the numbers of a level, with those of the levels above it.
fn words(level: Node<'_, '_>, number: usize, digits: Digits) -> String {
    if let Some(words) = attribute(level, "num-list-format") {
        // As in `%1%.%2%.`
        return (1..=LEVELS).fold(words.to_owned(), |words, number| {
            words.replace(&format!("%{number}%"), &format!("%{number}"))
        });
    }
    let around = |name| attribute(level, name).unwrap_or_default();
    let (before, after) = (around("num-prefix"), around("num-suffix"));
    if digits == Digits::None {
        return format!("{before}{after}");
    }
    let shown = attribute(level, "display-levels").and_then(|it| it.parse().ok());
    let first = (number + 1).saturating_sub(shown.unwrap_or(1)).max(1);
    let numbers: Vec<_> = (first..=number).map(|it| format!("%{it}")).collect();
    format!("{before}{}{after}", numbers.join("."))
}
