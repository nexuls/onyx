//! The letters on a page of a PDF, with the place of each.
//!
//! A PDF knows no words and lines, only letters at places. They come in the order of the
//! file, which is nearly always the order for reading. Spaces and ends of lines are
//! guessed from the gaps.

use hayro::hayro_interpret::font::{Glyph, GlyphRun};
use hayro::hayro_interpret::hayro_cmap::BfString;
use hayro::hayro_interpret::{
    BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps,
    InterpreterCache, InterpreterSettings, SoftMask, TransformExt as _, interpret_page,
};
use hayro::hayro_syntax::page::Page;
use hayro::kurbo::{Affine, BezPath, Point, Rect, Vec2};

use crate::document::{Area, Words};

/// More on one page would be a hostile file.
const MOST: usize = 400_000;
/// The size of a letter in its own units.
const UNIT: f64 = 1000.0;
/// How far letters reach above and below their line, for a size of 1.
const ABOVE: f64 = 0.9;
const BELOW: f64 = 0.22;
/// A gap of this much of the size is a space.
const SPACE: f64 = 0.17;
/// This far beside the line, or back on it, another line begins.
const ASIDE: f64 = 0.55;

pub(super) fn read(page: &Page<'_>) -> Words {
    let (width, height) = page.render_dimensions();
    let cache = InterpreterCache::new();
    let mut context = Context::new(
        page.initial_transform(true).to_kurbo(),
        Rect::new(0.0, 0.0, width.into(), height.into()),
        &cache,
        page.xref(),
        InterpreterSettings::default(),
    );
    let mut reader = Reader::default();
    interpret_page(page, &mut context, &mut reader);
    reader.words
}

/// The letter before, for the gap to the next one.
struct Before {
    letter: BfString,
    start: Point,
    end: Point,
    /// The way of the line, with a length of 1.
    way: Vec2,
    size: f64,
}

enum Gap {
    None,
    Space,
    NewLine,
    /// The same letter again, which makes it look bold.
    Again,
}

impl Before {
    fn gap(&self, start: Point, letter: &BfString) -> Gap {
        let near = self.size * 0.1;
        if *letter == self.letter && (start - self.start).hypot() < near {
            return Gap::Again;
        }
        let away = start - self.end;
        let (along, aside) = (away.dot(self.way), away.cross(self.way).abs());
        if aside > self.size * ASIDE || along < -self.size * ASIDE {
            Gap::NewLine
        } else if along > self.size * SPACE {
            Gap::Space
        } else {
            Gap::None
        }
    }
}

#[derive(Default)]
struct Reader {
    words: Words,
    before: Option<Before>,
}

impl Reader {
    fn note(&mut self, glyph: &Glyph<'_>, seen: Affine) {
        if self.words.areas.len() >= MOST {
            return;
        }
        let wide = match glyph {
            Glyph::Outline(outline) => outline.advance_width(),
            Glyph::Type3(drawn) => drawn.advance_width(),
        };
        let wide = wide.map_or(UNIT / 2.0, f64::from);
        let (start, end) = (seen * Point::ZERO, seen * Point::new(wide, 0.0));
        let size = (seen * Point::new(0.0, UNIT) - start).hypot();
        if !(size.is_finite() && size > 0.0 && end.is_finite()) {
            return;
        }
        let unknown = BfString::Char(char::REPLACEMENT_CHARACTER);
        let letter = glyph.as_unicode().unwrap_or(unknown);
        if let Some(before) = &self.before {
            let ends = self.words.text.ends_with(char::is_whitespace);
            match before.gap(start, &letter) {
                Gap::Again => return,
                Gap::Space if !ends => {
                    let gap = Rect::from_points(before.end, start);
                    self.words.push(' ', area(gap.inflate(0.0, 0.1)));
                }
                Gap::NewLine if !self.words.text.ends_with('\n') => {
                    let end = Rect::from_points(before.end, before.end);
                    self.words.push('\n', area(end));
                }
                Gap::Space | Gap::NewLine | Gap::None => {}
            }
        }
        // Some letters stand for several, such as "ffi".
        let all: Vec<char> = match &letter {
            BfString::Char(one) => vec![*one],
            BfString::String(several) => several.chars().collect(),
        };
        let all: Vec<_> = all.into_iter().filter(|it| !it.is_control()).collect();
        let mut left = 0.0;
        for one in &all {
            #[expect(clippy::cast_precision_loss, reason = "there are only a few")]
            let part = wide / all.len() as f64;
            let own = Rect::new(left, -BELOW * UNIT, left + part, ABOVE * UNIT);
            self.words.push(*one, area(seen.transform_rect_bbox(own)));
            left += part;
        }
        let way = end - start;
        let way = if way.hypot() > 0.0 {
            way.normalize()
        } else {
            Vec2::new(1.0, 0.0)
        };
        self.before = Some(Before {
            letter,
            start,
            end,
            way,
            size,
        });
    }
}

/// To a hundredth, which is far less than anybody can see.
#[expect(clippy::cast_possible_truncation, reason = "pages are not that large")]
fn area(place: Rect) -> Area {
    let [left, top, right, bottom] =
        [place.x0, place.y0, place.x1, place.y1].map(|it| ((it * 100.0).round() / 100.0) as f32);
    Area {
        left,
        top,
        right,
        bottom,
    }
}

impl<'a> Device<'a> for Reader {
    /// Also what cannot be seen: scans have their text there.
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, _: &DrawMode) {
        for glyph in run.glyphs() {
            self.note(glyph, props.transform * glyph.transform());
        }
    }

    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(
        &mut self,
        _: f32,
        _: Option<SoftMask<'a>>,
        _: BlendMode,
        _: bool,
        _: bool,
    ) {
    }
    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}
