//! Paints what was drawn on a slide, large or small.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Bounds, Hsla, LineCap, LineJoin, Path, PathBuilder, PathStyle, Pixels, Point, Role,
    SharedString, StrokeOptions, black, canvas, div, hsla, point, px, relative, white,
};
use onyx_preview::{Hue, LINE, Mark, Marks, Pen, Spot};

/// The lines on slides in the form that the graphics card needs. To work them out takes
/// longer than anything else here, and nearly always they are as they were.
#[derive(Clone, Default)]
pub(super) struct Painted(Rc<RefCell<BTreeMap<usize, Lines>>>);

type Paths = Vec<(Path, Hsla)>;

struct Lines {
    marks: Marks,
    place: Bounds<Pixels>,
    /// Of each mark. Those that stay as they were are kept while a line beside them grows.
    paths: Vec<(Arc<Mark>, Paths)>,
}

pub(super) fn color(hue: Hue) -> Hsla {
    match hue {
        Hue::Red => hsla(0.99, 0.9, 0.55, 1.0),
        Hue::Yellow => hsla(0.125, 1.0, 0.5, 1.0),
        Hue::Green => hsla(0.39, 0.75, 0.4, 1.0),
        Hue::Blue => hsla(0.585, 0.95, 0.52, 1.0),
        Hue::Black => black(),
        Hue::White => white(),
    }
}

/// Everything on a slide. `scale` counts our pixels for each point.
pub(super) fn drawing(marks: &Marks, slide: usize, painted: &Painted, scale: f32) -> AnyElement {
    let words = marks.iter().enumerate();
    let words = words.filter_map(|(number, mark)| text(number, mark, scale));
    let words: Vec<_> = words.collect();
    let (marks, painted) = (Arc::clone(marks), painted.clone());
    let lines = canvas(
        |_, _, _| (),
        move |place, (), window, _| {
            let mut kept = painted.0.borrow_mut();
            let fits = |it: &Lines| it.place == place && Arc::ptr_eq(&it.marks, &marks);
            if !kept.get(&slide).is_some_and(fits) {
                let before = kept.remove(&slide).filter(|it| it.place == place);
                let before = before.map_or_else(Vec::new, |it| it.paths);
                let mut before = before.into_iter();
                let paths = marks.iter().map(|mark| {
                    let same = before.find(|(old, _)| Arc::ptr_eq(old, mark));
                    let new = || (Arc::clone(mark), paths(mark, place.origin, scale));
                    same.unwrap_or_else(new)
                });
                let lines = Lines {
                    paths: paths.collect(),
                    marks: Arc::clone(&marks),
                    place,
                };
                kept.insert(slide, lines);
            }
            let lines = kept.get(&slide).into_iter().flat_map(|it| &it.paths);
            for (path, color) in lines.flat_map(|(_, paths)| paths) {
                window.paint_path(path.clone(), *color);
            }
        },
    );
    div()
        .absolute()
        .size_full()
        .child(lines.absolute().size_full())
        .children(words)
        .into_any_element()
}

/// One mark that still grows.
pub(super) fn draft(mark: &Mark, scale: f32) -> AnyElement {
    let mark = mark.clone();
    canvas(
        |_, _, _| (),
        move |place, (), window, _| {
            for (path, color) in paths(&mark, place.origin, scale) {
                window.paint_path(path, color);
            }
        },
    )
    .absolute()
    .size_full()
    .into_any_element()
}

fn text(number: usize, mark: &Mark, scale: f32) -> Option<AnyElement> {
    let Mark::Text {
        at,
        words,
        hue,
        height,
        ..
    } = mark
    else {
        return None;
    };
    let words = SharedString::from(words.clone());
    let text = div()
        .id(("written", number))
        .role(Role::Label)
        .aria_label(words.clone())
        .test_support()
        .absolute()
        .left(px(at.x * scale))
        .top(px(at.y * scale))
        .text_size(px(height * scale))
        .line_height(relative(LINE))
        .whitespace_nowrap()
        .text_color(color(*hue))
        .child(words);
    Some(text.into_any_element())
}

fn paths(mark: &Mark, origin: Point<Pixels>, scale: f32) -> Vec<(Path, Hsla)> {
    let (pen, is_by_hand) = match mark {
        Mark::Stroke { pen, .. } => (*pen, true),
        Mark::Shape { pen, .. } => (*pen, false),
        Mark::Text { .. } => return Vec::new(),
    };
    let on_screen = |spot: &Spot| origin + point(px(spot.x * scale), px(spot.y * scale));
    let lines = mark.lines().into_iter().filter_map(|line| {
        let line: Vec<_> = line.iter().map(on_screen).collect();
        let path = if is_by_hand {
            by_hand(&line, pen, scale)
        } else {
            straight(&line, pen, scale)
        };
        path.map(|path| (path, color(pen.hue)))
    });
    lines.collect()
}

fn round(pen: Pen, scale: f32) -> PathBuilder {
    PathBuilder::fill().with_style(PathStyle::Stroke(StrokeOptions {
        // Thinner ones fall apart in small pictures.
        line_width: (pen.width * scale).max(1.0),
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..StrokeOptions::default()
    }))
}

fn straight(line: &[Point<Pixels>], pen: Pen, scale: f32) -> Option<Path> {
    let (first, others) = line.split_first()?;
    let mut path = round(pen, scale);
    path.move_to(*first);
    for place in others {
        path.line_to(*place);
    }
    path.build().ok()
}

/// Goes through the middle between each two places, and is round at the places themselves.
fn by_hand(line: &[Point<Pixels>], pen: Pen, scale: f32) -> Option<Path> {
    let mut path = round(pen, scale);
    let (first, last) = (line.first()?, line.last()?);
    path.move_to(*first);
    for ends in line.windows(2) {
        let middle = (ends[0] + ends[1]) / 2.0;
        path.curve_to(middle, ends[0]);
    }
    // A line without a length would not be drawn, and a dot is meant.
    path.line_to(*last + point(px(0.01), px(0.0)));
    path.build().ok()
}
