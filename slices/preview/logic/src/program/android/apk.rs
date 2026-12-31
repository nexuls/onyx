//! The icon of a single APK: a ready picture if there is a large one, else its drawing.

use std::io::{Read, Seek};

use image::guess_format;
use zip::ZipArchive;

use super::attributes::{ICON, ROUND_ICON};
use super::drawing::Drawing;
use super::table::{ANY, Choice, Table};
use super::xml::{Element, Value};
use super::{MANIFEST, content, picture};
use crate::decode::svg;
use crate::picture::{Decoded, Side, Unreadable};

/// Points per inch. The icon has 144 pixels then.
const SHARP: u16 = 480;

/// References that lead to references.
const DEEPEST: usize = 8;

/// The files of an app, and what they are for.
pub(super) struct App<'a, R> {
    files: &'a mut ZipArchive<R>,
    table: Table<'a>,
}

pub(super) fn icon<R: Read + Seek>(
    files: &mut ZipArchive<R>,
    side: Side,
) -> Result<Decoded, Unreadable> {
    let manifest = content(files, MANIFEST).ok_or(Unreadable::Broken)?;
    let manifest = Element::parse(&manifest).ok_or(Unreadable::Broken)?;
    let about = manifest.child("application").ok_or(Unreadable::Unknown)?;
    // An app without resources has no table.
    let table = content(files, "resources.arsc").unwrap_or_default();
    let mut app = App {
        files,
        table: Table::parse(&table),
    };
    let mut found = Err(Unreadable::Unknown);
    for name in [ICON, ROUND_ICON] {
        let Some(Value::Reference(resource)) = about.get(name) else {
            continue;
        };
        found = app.icon(*resource, side);
        if found.is_ok() {
            break;
        }
    }
    found
}

impl<R: Read + Seek> App<'_, R> {
    fn icon(&mut self, resource: u32, side: Side) -> Result<Decoded, Unreadable> {
        let choices = self.choices(resource);
        let is_sharp = |choice: &&Choice| (SHARP..ANY).contains(&choice.density);
        let sharp = choices.iter().find(is_sharp);
        if let Some(Value::Text(name)) = sharp.map(|choice| &choice.value)
            && let Some(content) = self.content(name)
            && let Ok(found) = picture(content, side)
        {
            return Ok(found);
        }
        for choice in &choices {
            let mut drawing = Drawing::new(self);
            if let Some(whole) = drawing.icon(&choice.value) {
                return svg::draw(&whole, drawing.into_pictures(), side);
            }
        }
        // Small ones are better than none.
        let mut found = Err(Unreadable::Unknown);
        for choice in choices {
            if let Value::Text(name) = choice.value
                && let Some(content) = self.content(&name)
            {
                found = picture(content, side);
                if found.is_ok() {
                    break;
                }
            }
        }
        found
    }

    /// What a resource can be, the best first.
    pub(super) fn choices(&self, resource: u32) -> Vec<Choice> {
        let mut choices = Vec::new();
        self.collect(resource, 0, &mut choices);
        // Drawings are sharp in any size.
        choices.sort_by_key(|it| std::cmp::Reverse((it.density, it.version)));
        choices
    }

    fn collect(&self, resource: u32, depth: usize, choices: &mut Vec<Choice>) {
        for choice in self.table.find(resource) {
            match choice.value {
                Value::Reference(next) if depth < DEEPEST => {
                    self.collect(next, depth + 1, choices);
                }
                Value::Reference(_) | Value::Other => {}
                Value::Text(_) | Value::Number(_) | Value::Part(_) | Value::Color(_) => {
                    choices.push(choice);
                }
            }
        }
    }

    pub(super) fn content(&mut self, name: &str) -> Option<Vec<u8>> {
        content(self.files, name)
    }
}

/// Whether it is one of the pictures that a drawing can have in it.
pub(super) fn is_picture(content: &[u8]) -> bool {
    use image::ImageFormat::{Gif, Jpeg, Png, WebP};
    matches!(guess_format(content), Ok(Png | Jpeg | Gif | WebP))
}
