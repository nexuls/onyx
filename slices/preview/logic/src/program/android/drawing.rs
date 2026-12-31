//! [`Drawing`]: an icon that is made of layers, as SVG.
//!
//! Since Android 8 an icon is a background and something in front of it. Both can be a
//! picture, a colour or a drawing, and may lie in other files. They are larger than what is
//! seen of them, since each phone cuts another shape out of it.

use std::fmt::Write as _;
use std::io::{Read, Seek};
use std::sync::Arc;

use super::apk::{App, is_picture};
use super::attributes as name;
use super::xml::{Element, Value};

/// How large each layer is, and how much around it is never seen.
const LAYER: f32 = 108.0;

/// Files that name files. No real icon has nearly as many steps, or parts.
const DEEPEST: usize = 12;
const MOST_PARTS: usize = 4000;
const LONGEST: usize = 4 << 20;

pub(super) struct Drawing<'a, 'b, R> {
    pub(super) app: &'a mut App<'b, R>,
    /// The drawing names them by their place.
    pictures: Vec<Arc<Vec<u8>>>,
    /// Gradients, which stand before everything else.
    pub(super) definitions: String,
    depth: usize,
    /// How many elements there are, also to give each a name of its own.
    pub(super) parts: usize,
    /// One colour in place of all others.
    pub(super) tint: Option<String>,
}

impl<'a, 'b, R: Read + Seek> Drawing<'a, 'b, R> {
    pub(super) const fn new(app: &'a mut App<'b, R>) -> Self {
        Self {
            app,
            pictures: Vec::new(),
            definitions: String::new(),
            depth: 0,
            parts: 0,
            tint: None,
        }
    }

    pub(super) fn into_pictures(self) -> Vec<Arc<Vec<u8>>> {
        self.pictures
    }

    /// The whole icon, if this value is a drawing.
    pub(super) fn icon(&mut self, value: &Value) -> Option<String> {
        const HEAD: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"512\" height=\"512\"";
        let Value::Text(file) = value else {
            return None;
        };
        let root = Element::parse(&self.app.content(file)?)?;
        let body = self.element(&root)?;
        let body = format!("<defs>{}</defs>{body}", self.definitions);
        if root.name != "adaptive-icon" {
            return Some(format!("{HEAD} viewBox=\"0 0 108 108\">{body}</svg>"));
        }
        // Between a circle and a square, as most phones have it.
        Some(format!(
            "{HEAD} viewBox=\"18 18 72 72\"><clipPath id=\"shape\">\
             <rect x=\"18\" y=\"18\" width=\"72\" height=\"72\" rx=\"18\"/></clipPath>\
             <g clip-path=\"url(#shape)\">{body}</g></svg>"
        ))
    }

    /// Something that fills a layer.
    fn value(&mut self, value: &Value) -> Option<String> {
        if self.depth == DEEPEST {
            return None;
        }
        self.depth += 1;
        let drawn = match value {
            Value::Color(_) => self.fill(value),
            Value::Text(name) => self.file(name),
            Value::Reference(resource) => {
                let choices = self.app.choices(*resource);
                let mut choices = choices.iter().map(|it| &it.value);
                if choices.len() == 0 {
                    // One of Android's own colours.
                    self.fill(value)
                } else {
                    choices.find_map(|value| self.value(value))
                }
            }
            Value::Number(_) | Value::Part(_) | Value::Other => None,
        };
        self.depth -= 1;
        drawn
    }

    fn fill(&mut self, value: &Value) -> Option<String> {
        let paint = self.paint(value)?;
        Some(format!(
            "<rect width=\"108\" height=\"108\" {}/>",
            paint.as_fill(1.0)
        ))
    }

    fn file(&mut self, name: &str) -> Option<String> {
        let content = self.app.content(name)?;
        if is_picture(&content) {
            self.pictures.push(Arc::new(content));
            let number = self.pictures.len() - 1;
            return Some(format!(
                "<image width=\"108\" height=\"108\" preserveAspectRatio=\"none\" href=\"{number}\"/>"
            ));
        }
        self.element(&Element::parse(&content)?)
    }

    fn element(&mut self, element: &Element) -> Option<String> {
        self.parts += 1;
        if self.parts > MOST_PARTS {
            return None;
        }
        match &*element.name {
            "adaptive-icon" => {
                let layers = ["background", "foreground"].map(|name| element.child(name));
                self.all(layers.into_iter().flatten())
            }
            "layer-list" => self.all(element.children.iter()),
            "vector" => self.vector(element),
            "shape" => self.shape(element),
            "color" => self.fill(element.get(name::COLOR)?),
            "inset" | "item" => {
                let drawn = self.within(element)?;
                Some(inset(element, &drawn))
            }
            _ => self.within(element),
        }
    }

    fn all<'e>(&mut self, elements: impl Iterator<Item = &'e Element>) -> Option<String> {
        let mut all = String::new();
        for element in elements {
            all.push_str(&self.element(element).unwrap_or_default());
            if all.len() > LONGEST {
                return None;
            }
        }
        (!all.is_empty()).then_some(all)
    }

    /// What an element names, or else has in it.
    fn within(&mut self, element: &Element) -> Option<String> {
        let named = element
            .get(name::DRAWABLE)
            .or_else(|| element.get(name::SOURCE));
        match named {
            Some(value) => self.value(value),
            None => self.element(element.children.first()?),
        }
    }

    fn vector(&mut self, element: &Element) -> Option<String> {
        let width = element.number(name::VIEWPORT_WIDTH, 0.0);
        let height = element.number(name::VIEWPORT_HEIGHT, 0.0);
        if width <= 0.0 || height <= 0.0 {
            return None;
        }
        let tint = element.get(name::TINT).and_then(|it| self.paint(it));
        let before = std::mem::replace(&mut self.tint, tint.map(|it| it.color));
        let body = self.group(element);
        self.tint = before;
        let alpha = element.number(name::ALPHA, 1.0);
        Some(format!(
            "<svg width=\"108\" height=\"108\" viewBox=\"0 0 {width} {height}\" \
             preserveAspectRatio=\"none\"><g opacity=\"{alpha}\">{}</g></svg>",
            body?
        ))
    }

    /// The paths and groups in a vector or a group. What cuts holds for all after it.
    fn group(&mut self, element: &Element) -> Option<String> {
        let (mut body, mut open) = (String::new(), 0);
        for child in &element.children {
            self.parts += 1;
            if self.parts > MOST_PARTS || body.len() > LONGEST {
                return None;
            }
            match &*child.name {
                "path" => body.push_str(&self.path(child).unwrap_or_default()),
                "group" => {
                    let inner = self.group(child)?;
                    let _ = write!(body, "<g transform=\"{}\">{inner}</g>", moved(child));
                }
                "clip-path" => {
                    if let Some(path) = path_data(child) {
                        let number = self.parts;
                        let _ = write!(
                            body,
                            "<clipPath id=\"c{number}\"><path d=\"{path}\"/></clipPath>\
                             <g clip-path=\"url(#c{number})\">"
                        );
                        open += 1;
                    }
                }
                _ => {}
            }
        }
        body.push_str(&"</g>".repeat(open));
        Some(body)
    }

    fn path(&mut self, element: &Element) -> Option<String> {
        let path = path_data(element)?;
        let fill = element.get(name::FILL_COLOR).and_then(|it| self.paint(it));
        let fill = fill.map_or("fill=\"none\"".into(), |paint| {
            paint.as_fill(element.number(name::FILL_ALPHA, 1.0))
        });
        // Numbers have no names in the file.
        let rule = if element.number(name::FILL_TYPE, 0.0) > 0.0 {
            "evenodd"
        } else {
            "nonzero"
        };
        let mut line = String::new();
        if let Some(paint) = element
            .get(name::STROKE_COLOR)
            .and_then(|it| self.paint(it))
        {
            let one_of = |name, words: [&'static str; 3]| match element.number(name, 0.0) {
                1.0 => words[1],
                2.0 => words[2],
                _ => words[0],
            };
            let _ = write!(
                line,
                " {} stroke-width=\"{}\" stroke-linecap=\"{}\" stroke-linejoin=\"{}\"",
                paint.as_stroke(element.number(name::STROKE_ALPHA, 1.0)),
                element.number(name::STROKE_WIDTH, 0.0),
                one_of(name::STROKE_CAP, ["butt", "round", "square"]),
                one_of(name::STROKE_JOIN, ["miter", "round", "bevel"]),
            );
        }
        Some(format!(
            "<path d=\"{path}\" {fill} fill-rule=\"{rule}\"{line}/>"
        ))
    }
}

/// The path, if it has only the letters of paths. So nothing else can get into the drawing.
fn path_data(element: &Element) -> Option<&str> {
    let Value::Text(path) = element.get(name::PATH_DATA)? else {
        return None;
    };
    let is_known = |letter: char| {
        letter.is_ascii_digit()
            || letter.is_ascii_whitespace()
            || "MmLlHhVvCcSsQqTtAaZzEe+-.,".contains(letter)
    };
    path.chars().all(is_known).then_some(path)
}

fn moved(group: &Element) -> String {
    let number = |name, usual| group.number(name, usual);
    let (x, y) = (number(name::PIVOT_X, 0.0), number(name::PIVOT_Y, 0.0));
    format!(
        "translate({} {}) rotate({}) scale({} {}) translate({} {})",
        number(name::TRANSLATE_X, 0.0) + x,
        number(name::TRANSLATE_Y, 0.0) + y,
        number(name::ROTATION, 0.0),
        number(name::SCALE_X, 1.0),
        number(name::SCALE_Y, 1.0),
        -x,
        -y,
    )
}

/// Room around something, as a length or as a part of the layer.
fn inset(element: &Element, drawn: &str) -> String {
    let all = room(element.get(name::INSET));
    let of = |name| element.get(name).map_or(all, |value| room(Some(value)));
    let (left, top) = (of(name::INSET_LEFT), of(name::INSET_TOP));
    let across = (LAYER - left - of(name::INSET_RIGHT)) / LAYER;
    let down = (LAYER - top - of(name::INSET_BOTTOM)) / LAYER;
    if across <= 0.0 || down <= 0.0 {
        return String::new();
    }
    format!("<g transform=\"translate({left} {top}) scale({across} {down})\">{drawn}</g>")
}

fn room(value: Option<&Value>) -> f32 {
    match value {
        Some(Value::Number(length)) if length.is_finite() => *length,
        Some(Value::Part(part)) if part.is_finite() => part * LAYER,
        _ => 0.0,
    }
}
