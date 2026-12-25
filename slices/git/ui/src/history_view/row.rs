//! One commit in the list: its graph, names, subject, author, date and id.
//!
//! What is placed depends only on the width, so it is done by hand in one element. A
//! narrow list leaves out columns from the right.

use std::sync::Arc;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, Pixels, ShapedLine, SharedString, TextAlign, TruncateFrom, Window, canvas, point,
    px,
};
use onyx_git::{Commit, GraphRow, Reference};
use onyx_ui::tokens::{Palette, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _, figures, fitted_line};

use super::badges::Badges;
use super::graph::{self, Dot, Graph};
use crate::Ground;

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
}

struct Placed {
    palette: Arc<Palette>,
    badges: (Pixels, Badges),
    lines: Vec<(Pixels, ShapedLine)>,
    line_height: Pixels,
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
        }
    }

    /// Fills the row.
    pub(super) fn draw(self, ground: Ground) -> impl IntoElement {
        let (graph, dot) = (self.graph.clone(), self.dot);
        canvas(
            move |bounds, window, cx| self.place(bounds, window, cx),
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
                placed.paint(bounds, window, cx);
            },
        )
        .size_full()
    }

    fn place(self, bounds: Bounds<Pixels>, window: &Window, cx: &App) -> Placed {
        let palette = cx.strata().palette();
        let width = bounds.size.width;
        let mut style = window.text_style();
        let line_height = style.line_height_in_pixels(window.rem_size());
        let mut lines = Vec::with_capacity(4);

        // The columns take their room from the right, and the subject gets the rest.
        let mut end = bounds.right() - space::SMALL;
        style.color = palette.muted.hsla();
        style.font_features = figures();
        let mut code = style.clone();
        code.font_family = cx.theme().mono_font_family.clone();
        for (column, text, style) in [
            (ID, self.id, &code),
            (DATE, self.date, &style),
            (AUTHOR, self.author, &style),
        ] {
            if width >= column.from {
                let start = end - column.width;
                let line = fitted_line(text, column.width, TruncateFrom::End, style, window, cx);
                lines.push((start, line));
                end = start - space::MEDIUM;
            }
        }

        let most = graph::most(width * SHARE);
        let graph = self.graph.as_ref().map(|row| graph::width(row, most));
        let mut start = bounds.left() + graph.unwrap_or(space::SMALL - space::TIGHT) + space::TIGHT;
        let badges = Badges::new(
            &self.references,
            (end - start) * SHARE,
            &palette,
            window,
            cx,
        );
        let badges_start = start;
        start += badges.width();
        let style = window.text_style();
        let subject = if self.subject.is_empty() {
            "No message".into()
        } else {
            self.subject
        };
        let subject = fitted_line(subject, end - start, TruncateFrom::End, &style, window, cx);
        lines.push((start, subject));
        Placed {
            palette,
            badges: (badges_start, badges),
            lines,
            line_height,
            most,
        }
    }
}

impl Placed {
    fn paint(self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let middle = bounds.top() + (bounds.size.height / 2.0).floor();
        let (start, badges) = self.badges;
        badges.paint(point(start, middle), window, cx);
        let top = middle - self.line_height / 2.0;
        for (left, line) in self.lines {
            let origin = point(left, top);
            let painted = line.paint(origin, self.line_height, TextAlign::Left, None, window, cx);
            if let Err(error) = painted {
                log::debug!("could not draw a text: {error:#}");
            }
        }
    }
}
