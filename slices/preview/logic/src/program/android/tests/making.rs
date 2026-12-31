//! Writes the packed XML and the table of resources, as the tools of Android do.
#![allow(clippy::cast_possible_truncation, reason = "everything is small here")]

use std::fmt::Write as _;

use super::super::attributes;

/// All words that the tests use. Their place is their number.
const WORDS: [&str; 13] = [
    "icon",
    "drawable",
    "viewportWidth",
    "viewportHeight",
    "pathData",
    "fillColor",
    "translateX",
    "endX",
    "startColor",
    "endColor",
    "insetLeft",
    "manifest",
    "application",
];

pub(super) struct Attribute(&'static str, u8, u32, Option<&'static str>);

impl Attribute {
    pub(super) const fn reference(name: &'static str, to: u32) -> Self {
        Self(name, 0x01, to, None)
    }

    pub(super) const fn number(name: &'static str, number: f32) -> Self {
        Self(name, 0x04, number.to_bits(), None)
    }

    pub(super) const fn color(name: &'static str, color: u32) -> Self {
        Self(name, 0x1c, color, None)
    }

    pub(super) const fn text(name: &'static str, text: &'static str) -> Self {
        Self(name, 0x03, 0, Some(text))
    }
}

/// Everything begins with what it is, how long its head is, and how long it is.
fn chunk(kind: u16, head: &[u8], body: &[u8]) -> Vec<u8> {
    let head_length = 8 + head.len();
    let mut bytes = kind.to_le_bytes().to_vec();
    bytes.extend((head_length as u16).to_le_bytes());
    bytes.extend(((head_length + body.len()) as u32).to_le_bytes());
    bytes.extend(head);
    bytes.extend(body);
    bytes
}

fn numbers(numbers: &[u32]) -> Vec<u8> {
    numbers.iter().flat_map(|it| it.to_le_bytes()).collect()
}

/// In UTF-8 or UTF-16, as both are used.
fn strings(texts: &[String], utf8: bool) -> Vec<u8> {
    let (mut places, mut content) = (Vec::new(), Vec::new());
    for text in texts {
        places.push(content.len() as u32);
        if utf8 {
            content.extend([text.len() as u8, text.len() as u8]);
            content.extend(text.as_bytes());
            content.push(0);
        } else {
            content.extend((text.len() as u16).to_le_bytes());
            content.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
            content.extend([0; 2]);
        }
    }
    let count = texts.len() as u32;
    let head = numbers(&[count, 0, u32::from(utf8) << 8, 28 + 4 * count, 0]);
    chunk(1, &head, &[numbers(&places), content].concat())
}

/// The names stand in the file itself here: a kind, a word, and attributes with theirs.
pub(super) fn begin(name: &str, attributes: &[Attribute]) -> Vec<u8> {
    let mut line = format!("+{name}");
    for Attribute(name, kind, data, text) in attributes {
        let text = text.unwrap_or_default();
        let _ = write!(line, "\n{name}\n{kind}\n{data}\n{text}");
    }
    line.into_bytes()
}

pub(super) fn end(name: &str) -> Vec<u8> {
    format!("-{name}").into_bytes()
}

pub(super) fn xml(elements: &[Vec<u8>]) -> Vec<u8> {
    let mut texts: Vec<_> = WORDS.map(str::to_owned).to_vec();
    let mut number = |text: &str| {
        let found = texts.iter().position(|it| it == text);
        let place = found.unwrap_or_else(|| {
            texts.push(text.to_owned());
            texts.len() - 1
        });
        place as u32
    };
    let mut body = Vec::new();
    for element in elements {
        let element = std::str::from_utf8(element).unwrap();
        let mut lines = element[1..].split('\n');
        let name = number(lines.next().unwrap());
        let mut content = numbers(&[u32::MAX, name]);
        let lines: Vec<_> = lines.collect();
        let (attributes, _) = lines.as_chunks::<4>();
        if element.starts_with('+') {
            for part in [20, 20, attributes.len() as u16, 0, 0, 0] {
                content.extend(part.to_le_bytes());
            }
            for [name, kind, data, text] in attributes {
                let (kind, data): (u8, u32) = (kind.parse().unwrap(), data.parse().unwrap());
                let data = if kind == 3 { number(text) } else { data };
                content.extend(numbers(&[u32::MAX, number(name), u32::MAX]));
                content.extend([8, 0, 0, kind]);
                content.extend(data.to_le_bytes());
            }
        }
        let kind = if element.starts_with('+') {
            0x102
        } else {
            0x103
        };
        body.extend(chunk(kind, &[0; 8], &content));
    }
    // Only the first has a number here. The others are known by their names.
    let known = chunk(0x180, &[], &numbers(&[attributes::ICON.1]));
    chunk(3, &[], &[strings(&texts, false), known, body].concat())
}

pub(super) fn manifest(icon: u32) -> Vec<u8> {
    xml(&[
        begin("manifest", &[]),
        begin("application", &[Attribute::reference("icon", icon)]),
        end("application"),
        end("manifest"),
    ])
}

pub(super) struct Resource {
    id: u32,
    density: u16,
    kind: u8,
    data: u32,
    text: Option<&'static str>,
}

impl Resource {
    pub(super) const fn text(id: u32, density: u16, text: &'static str) -> Self {
        Self {
            id,
            density,
            kind: 3,
            data: 0,
            text: Some(text),
        }
    }

    pub(super) const fn color(id: u32, density: u16, color: u32) -> Self {
        Self {
            id,
            density,
            kind: 0x1c,
            data: color,
            text: None,
        }
    }

    pub(super) const fn reference(id: u32, density: u16, to: u32) -> Self {
        Self {
            id,
            density,
            kind: 1,
            data: to,
            text: None,
        }
    }
}

/// Each in a list of its own, as the only entry.
pub(super) fn table(resources: &[Resource]) -> Vec<u8> {
    let (mut texts, mut lists) = (Vec::new(), Vec::new());
    for resource in resources {
        let data = resource.text.map_or(resource.data, |text| {
            texts.push(text.to_owned());
            texts.len() as u32 - 1
        });
        let mut head = vec![(resource.id >> 16) as u8, 0, 0, 0];
        head.extend(numbers(&[1, 20 + 32 + 4]));
        let mut device = vec![0; 32];
        device[0] = 32;
        device[14..16].copy_from_slice(&resource.density.to_le_bytes());
        head.extend(device);
        let mut entry = numbers(&[0, 8, 0]);
        entry.extend([8, 0, 0, resource.kind]);
        entry.extend(data.to_le_bytes());
        lists.extend(chunk(0x201, &head, &entry));
    }
    let package = [numbers(&[0x7f]), vec![0; 256 + 20]].concat();
    let body = [strings(&texts, true), chunk(0x200, &package, &lists)].concat();
    chunk(2, &numbers(&[1]), &body)
}
