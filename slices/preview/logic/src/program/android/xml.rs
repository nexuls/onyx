//! XML as Android packs it: the manifest, and drawings.

use super::super::numbers::{u16_at, u32_at};
use super::attributes::Name;
use super::chunks::{Chunk, STRINGS, Strings};

const FILE: u16 = 0x0003;
const NUMBERS: u16 = 0x0180;
const BEGIN: u16 = 0x0102;
const END: u16 = 0x0103;

/// Elements in elements. No real file comes near this.
const DEEPEST: usize = 64;

/// The value of an attribute or of a resource.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Value {
    /// The number of a resource.
    Reference(u32),
    Text(String),
    /// Also a length, in points of the screen.
    Number(f32),
    /// A part of the whole, where 1 is all of it.
    Part(f32),
    /// Opacity, red, green and blue.
    Color(u32),
    /// Something that has no meaning here, such as a part of a theme.
    Other,
}

impl Value {
    pub(super) fn new(kind: u8, data: u32, strings: &Strings<'_>) -> Self {
        match kind {
            0x01 | 0x07 => Self::Reference(data),
            0x03 => strings.get(data).map_or(Self::Other, Self::Text),
            0x04 => Self::Number(f32::from_bits(data)),
            0x05 => Self::Number(packed(data)),
            0x06 => Self::Part(packed(data)),
            #[allow(
                clippy::cast_possible_wrap,
                clippy::cast_precision_loss,
                reason = "small"
            )]
            0x10..=0x12 => Self::Number(data as i32 as f32),
            0x1c..=0x1f => Self::Color(data),
            _ => Self::Other,
        }
    }
}

/// 24 bits of a number, and where its point is.
#[allow(
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    reason = "24 bits fit"
)]
fn packed(data: u32) -> f32 {
    let digits = ((data & 0xffff_ff00) as i32 >> 8) as f32;
    let below: [f32; 4] = [1.0, 128.0, 32_768.0, 8_388_608.0];
    digits / below[(data >> 4 & 3) as usize]
}

#[derive(Debug)]
struct Attribute {
    name: String,
    /// Zero if it has none.
    number: u32,
    value: Value,
}

#[derive(Debug)]
pub(super) struct Element {
    pub(super) name: String,
    attributes: Vec<Attribute>,
    pub(super) children: Vec<Self>,
}

impl Element {
    /// Reads a file. `None` if it is no XML of Android, or a broken one.
    pub(super) fn parse(bytes: &[u8]) -> Option<Self> {
        let file = Chunk::first(bytes).filter(|it| it.kind == FILE)?;
        let (mut strings, mut numbers) = (Strings::default(), &[][..]);
        let mut open: Vec<Self> = Vec::new();
        for chunk in file.inside() {
            match chunk.kind {
                STRINGS => strings = Strings::parse(&chunk)?,
                NUMBERS => numbers = chunk.bytes.get(chunk.head..)?,
                BEGIN if open.len() < DEEPEST => {
                    open.push(Self::begin(&chunk, &strings, numbers)?);
                }
                BEGIN => return None,
                END => {
                    let done = open.pop()?;
                    match open.last_mut() {
                        Some(around) => around.children.push(done),
                        None => return Some(done),
                    }
                }
                _ => {}
            }
        }
        None
    }

    fn begin(chunk: &Chunk<'_>, strings: &Strings<'_>, numbers: &[u8]) -> Option<Self> {
        let body = chunk.bytes.get(chunk.head..)?;
        let (start, size) = (
            usize::from(u16_at(body, 8)?),
            usize::from(u16_at(body, 10)?),
        );
        let count = usize::from(u16_at(body, 12)?);
        let list = body.get(start..)?;
        // The size could be zero, and so has to be checked.
        let attributes = list.chunks(size.max(20)).take(count).filter_map(|it| {
            let name = u32_at(it, 4)?;
            let number = usize::try_from(name).ok().and_then(|at| at.checked_mul(4));
            Some(Attribute {
                name: strings.get(name).unwrap_or_default(),
                number: number.and_then(|at| u32_at(numbers, at)).unwrap_or(0),
                value: Value::new(*it.get(15)?, u32_at(it, 16)?, strings),
            })
        });
        Some(Self {
            name: strings.get(u32_at(body, 4)?)?,
            attributes: attributes.collect(),
            children: Vec::new(),
        })
    }

    pub(super) fn get(&self, name: Name) -> Option<&Value> {
        let Name(name, number) = name;
        let mut attributes = self.attributes.iter();
        let found = attributes.find(|it| it.number == number || it.number == 0 && it.name == name);
        found.map(|it| &it.value)
    }

    /// A number that can be used, or `usual`.
    pub(super) fn number(&self, name: Name, usual: f32) -> f32 {
        match self.get(name) {
            Some(Value::Number(number) | Value::Part(number)) if number.is_finite() => *number,
            _ => usual,
        }
    }

    pub(super) fn child(&self, name: &str) -> Option<&Self> {
        self.children.iter().find(|it| it.name == name)
    }
}
