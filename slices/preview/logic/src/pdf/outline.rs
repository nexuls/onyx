//! The outline of a PDF, and what its places are called.

use std::collections::{HashMap, HashSet};

use hayro::hayro_syntax::Pdf;
use hayro::hayro_syntax::object::{
    Array, Dict, MaybeRef, Name, Object, ObjectIdentifier, String as Text,
};

use crate::document::{Heading, Place};

/// More would be a hostile file.
const MOST: usize = 20_000;
/// Deeper ones are left out.
const DEEPEST: u8 = 16;

pub(super) fn read(pdf: &Pdf) -> Vec<Heading> {
    let places = Places::of(pdf);
    let outlines = root(pdf).and_then(|root| root.get::<Dict<'_>>("Outlines"));
    let mut headings = Vec::new();
    let mut seen = HashSet::new();
    // What still has to be looked at, the next one last.
    let mut waiting: Vec<_> = outlines
        .and_then(|it| it.get::<Dict<'_>>("First"))
        .map(|first| (first, 0))
        .into_iter()
        .collect();
    while let Some((item, depth)) = waiting.pop() {
        // Hostile files go round in circles.
        if item.obj_id().is_some_and(|id| !seen.insert(id)) {
            continue;
        }
        if headings.len() >= MOST {
            break;
        }
        if let Some(next) = item.get::<Dict<'_>>("Next") {
            waiting.push((next, depth));
        }
        if depth < DEEPEST
            && let Some(first) = item.get::<Dict<'_>>("First")
        {
            waiting.push((first, depth + 1));
        }
        let title = item.get::<Text<'_>>("Title");
        let title = title.map_or_else(String::new, |title| text(title.as_bytes()));
        let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
        if !title.is_empty() {
            let place = places.of_item(&item);
            headings.push(Heading {
                title,
                depth,
                place,
            });
        }
    }
    headings
}

fn root(pdf: &Pdf) -> Option<Dict<'_>> {
    pdf.xref().get::<Dict<'_>>(pdf.xref().root_id())
}

/// Finds where something in the document leads.
pub(super) struct Places<'a> {
    pdf: &'a Pdf,
    pages: HashMap<ObjectIdentifier, usize>,
}

impl<'a> Places<'a> {
    pub(super) fn of(pdf: &'a Pdf) -> Self {
        let pages = pdf.pages().iter().enumerate();
        let pages = pages.filter_map(|(number, page)| Some((page.raw().obj_id()?, number)));
        Self {
            pdf,
            pages: pages.collect(),
        }
    }

    /// Where a heading or a link leads, if that is in this document.
    pub(super) fn of_item(&self, item: &Dict<'a>) -> Option<Place> {
        let target = item.get::<Object<'_>>("Dest").or_else(|| {
            let action = item.get::<Dict<'_>>("A")?;
            let kind = action.get::<Name<'_>>("S")?;
            (&*kind == b"GoTo").then(|| action.get::<Object<'_>>("D"))?
        })?;
        self.of_target(target, 0)
    }

    fn of_target(&self, target: Object<'a>, steps: u8) -> Option<Place> {
        if steps > 4 {
            return None;
        }
        match target {
            Object::Array(place) => self.of_array(&place),
            Object::Dict(holder) => self.of_target(holder.get("D")?, steps + 1),
            Object::String(name) => self.of_target(self.named(name.as_bytes())?, steps + 1),
            Object::Name(name) => self.of_target(self.named(&name)?, steps + 1),
            Object::Null(_) | Object::Boolean(_) | Object::Number(_) | Object::Stream(_) => None,
        }
    }

    fn of_array(&self, place: &Array<'a>) -> Option<Place> {
        let number = match place.raw_iter().next()? {
            MaybeRef::Ref(page) => *self.pages.get(&page.into())?,
            // Not allowed within a file, but there are some.
            MaybeRef::NotRef(number) => usize::try_from(number.into_i32()?).ok()?,
        };
        let page = self.pdf.pages().get(number)?;
        let rest: Vec<_> = place.iter::<Object<'_>>().skip(1).collect();
        let kind = rest.first().cloned().and_then(Object::into_name);
        let number_at = |at: usize| rest.get(at).cloned().and_then(Object::into_f32);
        let (left, top) = match kind.as_deref() {
            Some(b"XYZ") => (number_at(1), number_at(2)),
            Some(b"FitH" | b"FitBH") => (None, number_at(1)),
            Some(b"FitR") => (number_at(1), number_at(4)),
            _ => (None, None),
        };
        let top = top.map(|top| {
            let corner = (f64::from(left.unwrap_or_default()), f64::from(top));
            super::links::seen(page, corner).1
        });
        Some(Place {
            page: number,
            top: top.unwrap_or_default().max(0.0),
        })
    }

    /// Looks up a name, in the old list or in the tree of the newer versions.
    fn named(&self, name: &[u8]) -> Option<Object<'a>> {
        let root = root(self.pdf)?;
        let old = root.get::<Dict<'_>>("Dests");
        if let Some(found) = old.and_then(|names| names.get::<Object<'_>>(name)) {
            return Some(found);
        }
        let mut waiting = vec![root.get::<Dict<'_>>("Names")?.get::<Dict<'_>>("Dests")?];
        let mut looked = 0;
        while let Some(node) = waiting.pop() {
            looked += 1;
            if looked > MOST {
                return None;
            }
            if let Some(names) = node.get::<Array<'_>>("Names") {
                let mut pairs = names.iter::<Object<'_>>();
                while let Some((key, value)) = pairs.next().zip(pairs.next()) {
                    if key.into_string().is_some_and(|key| key.as_bytes() == name) {
                        return Some(value);
                    }
                }
            }
            let kids = node.get::<Array<'_>>("Kids");
            let kids = kids.iter().flat_map(Array::iter::<Dict<'_>>);
            // The limits spare us most of the tree.
            waiting.extend(kids.filter(|kid| may_have(kid, name)));
        }
        None
    }
}

fn may_have(node: &Dict<'_>, name: &[u8]) -> bool {
    let Some(limits) = node.get::<Array<'_>>("Limits") else {
        return true;
    };
    let mut limits = limits.iter::<Text<'_>>();
    match (limits.next(), limits.next()) {
        (Some(first), Some(last)) => first.as_bytes() <= name && name <= last.as_bytes(),
        _ => true,
    }
}

/// Text outside of pages: UTF-16 or UTF-8 with a mark before it, or nearly Latin-1.
pub(super) fn text(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xfe, 0xff]) {
        let units = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|it| u16::from_be_bytes(*it));
        return char::decode_utf16(units)
            .map(|letter| letter.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect();
    }
    if let Some(rest) = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]) {
        return String::from_utf8_lossy(rest).into_owned();
    }
    let letters = bytes.iter().map(|byte| match byte {
        0x80 => '•',
        0x84 => '—',
        0x85 => '–',
        0x8d => '“',
        0x8e => '”',
        0x8f => '‘',
        0x90 => '’',
        0x92 => '™',
        0x93 => 'ﬁ',
        0x94 => 'ﬂ',
        0xa0 => '€',
        _ => char::from(*byte),
    });
    letters.collect()
}
