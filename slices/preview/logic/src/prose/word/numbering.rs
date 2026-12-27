//! The lists of a text of Word. A list says which form it takes, and several lists may
//! share one form and count on together.

use std::collections::HashMap;

use roxmltree::{Document, Node};

use super::super::block::Mark;
use super::super::numbers::{Counter, Digits, Form, LEVELS};
use super::{Named as _, attribute, child, value};

#[derive(Default)]
pub(super) struct Numbering {
    /// By the name of a form.
    counters: HashMap<String, Counter>,
    lists: HashMap<String, List>,
}

struct List {
    form: String,
    /// Levels where it begins anew, with their number. Only until it was used first.
    begins: Vec<(usize, u32)>,
}

impl Numbering {
    pub(super) fn read(content: Option<String>) -> Self {
        let content = content.unwrap_or_default();
        let Ok(content) = Document::parse(&content) else {
            return Self::default();
        };
        let mut read = Self::default();
        for node in content.root_element().children() {
            if node.has_tag_name_of("abstractNum") {
                let Some(name) = attribute(node, "abstractNumId") else {
                    continue;
                };
                read.counters
                    .insert(name.to_owned(), Counter::new(forms(node)));
            } else if node.has_tag_name_of("num")
                && let Some(name) = attribute(node, "numId")
                && let Some(form) = value(node, "abstractNumId")
            {
                let changes = node.children();
                let changes = changes.filter(|it| it.has_tag_name_of("lvlOverride"));
                let begins = changes.filter_map(|change| {
                    let level = attribute(change, "ilvl")?.parse().ok()?;
                    let number = value(change, "startOverride")?.parse().ok()?;
                    Some((level, number))
                });
                let list = List {
                    form: form.to_owned(),
                    begins: begins.collect(),
                };
                read.lists.insert(name.to_owned(), list);
            }
        }
        read
    }

    /// The mark of the next point. `None` if there is no such list.
    pub(super) fn next(&mut self, list: &str, level: usize) -> Option<Mark> {
        let list = self.lists.get_mut(list)?;
        let counter = self.counters.get_mut(&list.form)?;
        for (level, number) in list.begins.drain(..) {
            counter.set(level, number);
        }
        Some(counter.next(level))
    }
}

fn forms(list: Node<'_, '_>) -> Vec<Form> {
    let mut forms = vec![Form::Dot; LEVELS];
    for level in list.children().filter(|it| it.has_tag_name_of("lvl")) {
        let number = attribute(level, "ilvl").and_then(|it| it.parse::<usize>().ok());
        let Some(form) = number.and_then(|number| forms.get_mut(number)) else {
            continue;
        };
        // Newer forms stand where only newer programs find them, beside the usual one.
        let format = child(level, "numFmt").and_then(|it| attribute(it, "val"));
        let digits = match format.unwrap_or("decimal") {
            "bullet" => continue,
            "decimalZero" => Digits::Two,
            "lowerLetter" => Digits::SmallLetters,
            "upperLetter" => Digits::Letters,
            "lowerRoman" => Digits::SmallRoman,
            "upperRoman" => Digits::Roman,
            "none" => Digits::None,
            _ => Digits::Usual,
        };
        let start = value(level, "start").and_then(|it| it.parse().ok());
        *form = Form::Counted {
            digits,
            start: start.unwrap_or(1),
            words: value(level, "lvlText").unwrap_or_default().to_owned(),
        };
    }
    forms
}
