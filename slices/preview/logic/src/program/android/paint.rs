//! [`Paint`]: a colour or a gradient that something in a drawing is filled with.

use std::fmt::Write as _;
use std::io::{Read, Seek};

use super::attributes::{self as name, Name};
use super::drawing::Drawing;
use super::xml::{Element, Value};

/// A few colours that Android has itself. They have no place in the table of the app.
const OWN: [(u32, u32); 3] = [
    (0x0106_000b, 0xffff_ffff),
    (0x0106_000c, 0xff00_0000),
    (0x0106_000d, 0x0000_0000),
];

/// What to paint with, in the words of SVG.
pub(super) struct Paint {
    pub(super) color: String,
    opacity: f32,
}

impl Paint {
    fn color(color: u32) -> Self {
        let [opacity, ..] = color.to_be_bytes();
        Self {
            color: format!("#{:06x}", color & 0x00ff_ffff),
            opacity: f32::from(opacity) / 255.0,
        }
    }

    pub(super) fn as_fill(&self, alpha: f32) -> String {
        format!(
            "fill=\"{}\" fill-opacity=\"{}\"",
            self.color,
            self.opacity * alpha
        )
    }

    pub(super) fn as_stroke(&self, alpha: f32) -> String {
        format!(
            "stroke=\"{}\" stroke-opacity=\"{}\"",
            self.color,
            self.opacity * alpha
        )
    }
}

impl<R: Read + Seek> Drawing<'_, '_, R> {
    /// `None` if there is nothing to paint with. References were followed already.
    pub(super) fn paint(&mut self, value: &Value) -> Option<Paint> {
        let mut paint = match value {
            Value::Color(color) => Paint::color(*color),
            Value::Reference(resource) => {
                let own = OWN.iter().find(|(number, _)| number == resource);
                if let Some((_, color)) = own {
                    Paint::color(*color)
                } else {
                    let choices = self.app.choices(*resource);
                    choices.iter().find_map(|it| self.paint_of(&it.value))?
                }
            }
            Value::Text(_) | Value::Number(_) | Value::Part(_) | Value::Other => return None,
        };
        if let Some(tint) = &self.tint {
            paint.color.clone_from(tint);
        }
        Some(paint)
    }

    fn paint_of(&mut self, value: &Value) -> Option<Paint> {
        if let Value::Color(color) = value {
            return Some(Paint::color(*color));
        }
        let Value::Text(file) = value else {
            return None;
        };
        let root = Element::parse(&self.app.content(file)?)?;
        if root.name == "gradient" {
            return self.gradient(&root, false);
        }
        // One for each state of a button. The last is for all others.
        let last = root.children.last().filter(|_| root.name == "selector")?;
        match last.get(name::COLOR) {
            Some(Value::Color(color)) => Some(Paint::color(*color)),
            _ => None,
        }
    }

    /// Describes it, and says how to name it. With `whole` it reaches from one side of what is
    /// painted to the other, otherwise it says itself from where to where.
    fn gradient(&mut self, element: &Element, whole: bool) -> Option<Paint> {
        const RADIAL: f32 = 1.0;
        const LINEAR: f32 = 0.0;
        let mut stops = Vec::new();
        for item in &element.children {
            let color = item.get(name::COLOR).and_then(|it| self.paint(it));
            stops.extend(color.map(|color| (item.number(name::OFFSET, 0.0), color)));
        }
        if stops.is_empty() {
            for (name, offset) in [
                (name::START_COLOR, 0.0),
                (name::CENTER_COLOR, 0.5),
                (name::END_COLOR, 1.0),
            ] {
                let color = element.get(name).and_then(|it| self.paint(it));
                stops.extend(color.map(|color| (offset, color)));
            }
        }
        let kind = element.number(name::TYPE, LINEAR);
        let number = |name: Name| element.number(name, 0.0);
        let radius = number(name::RADIUS);
        let shape = match kind {
            LINEAR if whole => format!(
                "<linearGradient x1=\"0\" x2=\"1\" gradientTransform=\"rotate({} .5 .5)\"",
                // Android counts against the clock.
                -number(name::ANGLE)
            ),
            LINEAR => format!(
                "<linearGradient gradientUnits=\"userSpaceOnUse\" \
                 x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"",
                number(name::START_X),
                number(name::START_Y),
                number(name::END_X),
                number(name::END_Y),
            ),
            RADIAL if whole => "<radialGradient".to_owned(),
            RADIAL if radius > 0.0 => format!(
                "<radialGradient gradientUnits=\"userSpaceOnUse\" \
                 cx=\"{}\" cy=\"{}\" r=\"{radius}\"",
                number(name::CENTER_X),
                number(name::CENTER_Y),
            ),
            // Around a point, which SVG does not know. One colour has to do.
            _ => return stops.into_iter().next().map(|(_, color)| color),
        };
        let place = self.parts;
        self.parts += 1;
        let _ = write!(self.definitions, "{shape} id=\"p{place}\">");
        for (offset, Paint { color, opacity }) in stops {
            let _ = write!(
                self.definitions,
                "<stop offset=\"{offset}\" stop-color=\"{color}\" stop-opacity=\"{opacity}\"/>"
            );
        }
        let end = if kind == RADIAL { "radial" } else { "linear" };
        let _ = write!(self.definitions, "</{end}Gradient>");
        Some(Paint {
            color: format!("url(#p{place})"),
            opacity: 1.0,
        })
    }

    /// A rectangle, which is what nearly all backgrounds are.
    pub(super) fn shape(&mut self, element: &Element) -> Option<String> {
        let gradient = element.child("gradient");
        let paint = gradient.and_then(|it| self.gradient(it, true));
        let paint = paint.or_else(|| {
            let solid = element.child("solid")?;
            self.paint(solid.get(name::COLOR)?)
        })?;
        let fill = paint.as_fill(1.0);
        Some(format!("<rect width=\"108\" height=\"108\" {fill}/>"))
    }
}
