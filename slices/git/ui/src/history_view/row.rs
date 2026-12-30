//! One commit in the list: its graph, names, subject, author, date and id.
//!
//! What is placed depends only on the width, so it is done by hand in one element. In
//! the sidebar everything is in one line, and a narrow list leaves out columns from the
//! right. In a tab the author and the date have a line of their own.

use std::sync::Arc;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, Corners, Hsla, Pixels, Point, RenderImage, ShapedLine, SharedString, TextAlign,
    TruncateFrom, Window, canvas, fill, point, px, size,
};
use onyx_git::{Commit, GraphRow, Reference};
use onyx_ui::tokens::{Palette, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _, figures, fitted_line, shaped_line};

use super::badges::Badges;
use super::graph::{self, Dot, Graph};
use crate::Ground;
use crate::faces::initial;

/// A column is shown in lists that are at least this wide, and has this width.
struct Column {
    from: Pixels,
    width: Pixels,
}

const DATE: Column = Column {
    from: px(480.0),
    width: px(124.0),
};
const AUTHOR: Column = Column {
    from: px(640.0),
    width: px(132.0),
};
/// The picture of the author, in lists that have a second line for them.
const FACE: Pixels = px(14.0);
const ID: Column = Column {
    from: px(800.0),
    width: px(64.0),
};

/// The graph gets at most this part of a row, and so do the names.
const SHARE: f32 = 0.4;

/// What is drawn.
pub(super) struct Row {
    pub(super) subject: SharedString,
    pub(super) author: SharedString,
    pub(super) date: SharedString,
    pub(super) id: SharedString,
    references: Vec<Reference>,
    graph: Option<GraphRow>,
    dot: Dot,
    picture: Option<Arc<RenderImage>>,
}

/// The author, drawn in a circle.
enum Face {
    Picture(Arc<RenderImage>),
    /// The first letter, with where it stands in the circle.
    Letter(Box<ShapedLine>),
}

struct Placed {
    palette: Arc<Palette>,
    /// At the middle of the first line.
    badges: (Point<Pixels>, Badges),
    /// Each with its upper left corner.
    lines: Vec<(Point<Pixels>, ShapedLine)>,
    line_height: Pixels,
    face: Option<(Bounds<Pixels>, Face)>,
    /// How many columns of the graph there is room for.
    most: usize,
}

impl Row {
    pub(super) fn new(commit: &Commit, date: SharedString, graph: Option<GraphRow>) -> Self {
        let checked_out = |reference: &Reference| {
            matches!(reference, Reference::Detached | Reference::Current(_))
        };
        let dot = if commit.references.iter().any(checked_out) {
            Dot::CheckedOut
        } else if commit.parents.len() > 1 {
            Dot::Merge
        } else {
            Dot::Ordinary
        };
        Self {
            subject: Arc::clone(&commit.subject).into(),
            author: Arc::clone(&commit.author).into(),
            date,
            id: SharedString::from(commit.id.short().to_owned()),
            references: commit.references.clone(),
            graph,
            dot,
            picture: None,
        }
    }

    /// With a picture of the author, if there is one by now.
    pub(super) fn with_picture(mut self, picture: Option<Arc<RenderImage>>) -> Self {
        self.picture = picture;
        self
    }

    /// Fills the row.
    pub(super) fn draw(self, ground: Ground) -> impl IntoElement {
        let (graph, dot) = (self.graph.clone(), self.dot);
        canvas(
            move |bounds, window, cx| self.place(ground, bounds, window, cx),
            move |bounds, placed, window, cx| {
                if let Some(row) = &graph {
                    let (most, palette) = (placed.most, &*placed.palette);
                    Graph {
                        row,
                        dot,
                        most,
                        palette,
                        ground,
                    }
                    .paint(bounds, window);
                }
                placed.paint(window, cx);
            },
        )
        .size_full()
    }

    fn place(self, ground: Ground, bounds: Bounds<Pixels>, window: &Window, cx: &App) -> Placed {
        let palette = cx.strata().palette();
        let width = bounds.size.width;
        let mut style = window.text_style();
        let line_height = style.line_height_in_pixels(window.rem_size());
        let mut lines = Vec::with_capacity(4);

        let middle = bounds.top() + (bounds.size.height / 2.0).floor();
        let top = match ground {
            Ground::Sheet => middle - line_height,
            Ground::Base => middle - line_height / 2.0,
        };
        let most = graph::most(width * SHARE);
        let graph = self.graph.as_ref().map(|row| graph::width(row, most));
        let mut start = bounds.left() + graph.unwrap_or(space::SMALL - space::TIGHT) + space::TIGHT;

        // The columns take their room from the right, and the subject gets the rest.
        let mut end = bounds.right() - space::SMALL;
        style.color = palette.muted.hsla();
        style.font_features = figures();
        let mut code = style.clone();
        code.font_family = cx.theme().mono_font_family.clone();
        let mut face = None;
        if ground == Ground::Sheet {
            let at = point(start, middle + (line_height - FACE) / 2.0);
            let picture = self.picture.map(Face::Picture);
            let picture = picture.unwrap_or_else(|| {
                let mut style = style.clone();
                style.font_size = px(9.0).into();
                style.color = palette.text.hsla();
                Face::Letter(shaped_line(initial(&self.author), &style, window).into())
            });
            face = Some((Bounds::new(at, size(FACE, FACE)), picture));
            let start = start + FACE + px(6.0);
            style.font_size = text::SMALL.into();
            let words = format!("{} • {}", self.author, self.date).into();
            let line = fitted_line(words, end - start, TruncateFrom::End, &style, window, cx);
            lines.push((point(start, middle), line));
        }
        for (column, text, style) in [
            (ID, self.id, &code),
            (DATE, self.date, &style),
            (AUTHOR, self.author, &style),
        ] {
            if ground == Ground::Base && width >= column.from {
                let start = end - column.width;
                let line = fitted_line(text, column.width, TruncateFrom::End, style, window, cx);
                lines.push((point(start, top), line));
                end = start - space::MEDIUM;
            }
        }

        let badges = Badges::new(
            &self.references,
            (end - start) * SHARE,
            &palette,
            window,
            cx,
        );
        let badges_start = point(start, top + line_height / 2.0);
        start += badges.width();
        let style = window.text_style();
        let subject = if self.subject.is_empty() {
            "No message".into()
        } else {
            self.subject
        };
        let subject = fitted_line(subject, end - start, TruncateFrom::End, &style, window, cx);
        lines.push((point(start, top), subject));
        Placed {
            palette,
            badges: (badges_start, badges),
            lines,
            line_height,
            face,
            most,
        }
    }
}

impl Placed {
    fn paint(self, window: &mut Window, cx: &mut App) {
        let (start, badges) = self.badges;
        badges.paint(start, window, cx);
        if let Some((bounds, face)) = self.face {
            face.paint(bounds, self.palette.selection.hsla(), window, cx);
        }
        for (origin, line) in self.lines {
            let painted = line.paint(origin, self.line_height, TextAlign::Left, None, window, cx);
            if let Err(error) = painted {
                log::debug!("could not draw a text: {error:#}");
            }
        }
    }
}

impl Face {
    fn paint(self, bounds: Bounds<Pixels>, ground: Hsla, window: &mut Window, cx: &mut App) {
        let round = bounds.size.width / 2.0;
        let painted = match self {
            Self::Picture(picture) => {
                window.paint_image(bounds, bounds, Corners::all(round), picture, 0, false)
            }
            Self::Letter(letter) => {
                window.paint_quad(fill(bounds, ground).corner_radii(round));
                let start = bounds.left() + (bounds.size.width - letter.width()) / 2.0;
                let at = point(start, bounds.top());
                let height = bounds.size.height;
                letter.paint(at, height, TextAlign::Left, None, window, cx)
            }
        };
        if let Err(error) = painted {
            log::debug!("could not draw the author of a commit: {error:#}");
        }
    }
}
