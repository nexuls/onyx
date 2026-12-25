//! [`FilePart`]: one file on the page.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::Task;
use onyx_git::{Area, Colors, Columns, Content, Diff, FileDiff, Row, Sheet, Side};

/// Files with more lines are not shown at once. Such a file was mostly written by a
/// program, and hides those that somebody wants to read.
pub(super) const LARGE: usize = 3_000;

/// What to do with a large file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Large {
    Folded,
    Shown,
}

/// A file whose lines were prepared, off the UI thread.
pub(super) struct Prepared {
    pub(super) area: Area,
    pub(super) file: Arc<FileDiff>,
    /// Missing if there are no lines, or too many.
    pub(super) sheet: Option<Arc<Sheet>>,
}

impl Prepared {
    /// Prepares every file. Those that are `known` already are taken over.
    pub(super) fn all(
        diff: Diff,
        known: &[(Arc<FileDiff>, Arc<Sheet>)],
        large: Large,
    ) -> Vec<Self> {
        let known: HashMap<_, _> = known.iter().map(|known| (&known.0.path, known)).collect();
        let areas: Vec<_> = (0..diff.files.len()).map(|file| diff.area(file)).collect();
        let prepare = |(file, area): (Arc<FileDiff>, Area)| {
            let known = known.get(&file.path).filter(|(known, _)| **known == *file);
            if let Some((known, sheet)) = known {
                return Self {
                    area,
                    file: Arc::clone(known),
                    sheet: Some(Arc::clone(sheet)),
                };
            }
            let sheet = match &file.content {
                Content::Text(patch) if large == Large::Shown || lines(&file) <= LARGE => {
                    Some(Arc::new(Sheet::new(patch)))
                }
                Content::Text(_)
                | Content::Same
                | Content::Binary
                | Content::Conflict
                | Content::TooLarge
                | Content::Submodule { .. } => None,
            };
            Self { area, file, sheet }
        };
        diff.files.into_iter().zip(areas).map(prepare).collect()
    }
}

/// How many lines a file has in the diff.
pub(super) fn lines(file: &FileDiff) -> usize {
    match &file.content {
        Content::Text(patch) => patch.hunks().iter().map(|hunk| hunk.lines.len()).sum(),
        Content::Same
        | Content::Binary
        | Content::Conflict
        | Content::TooLarge
        | Content::Submodule { .. } => 0,
    }
}

/// One file on the page.
pub(super) struct FilePart {
    pub(super) area: Area,
    pub(super) file: Arc<FileDiff>,
    pub(super) folded: bool,
    pub(super) body: Body,
}

/// What stands below the name of a file.
pub(super) enum Body {
    /// There are no lines, and the file says why.
    Note,
    /// There are too many lines. They are being prepared if the user wants them.
    Large(Option<Task<()>>),
    Lines(Lines),
}

pub(super) struct Lines {
    pub(super) sheet: Arc<Sheet>,
    pub(super) rows: Rc<[Row]>,
    /// Those of the first lines, until all are known.
    pub(super) colors: Vec<Rc<Colors>>,
    pub(super) coloring: Coloring,
}

/// Whether the colours of the code were looked for.
pub(super) enum Coloring {
    /// The file was not in sight yet.
    NotYet,
    Running(#[expect(dead_code, reason = "ends the work when it is dropped")] Task<()>),
    Done,
}

impl FilePart {
    /// `old` is the same file in an older version of the diff.
    pub(super) fn new(prepared: &Prepared, old: Option<Self>, columns: Columns) -> Self {
        let file = Arc::clone(&prepared.file);
        let folded = old.as_ref().is_some_and(|old| old.folded);
        let body = match (&prepared.sheet, old.map(|old| old.body)) {
            (Some(sheet), Some(Body::Lines(lines))) if Arc::ptr_eq(sheet, &lines.sheet) => {
                Body::Lines(lines)
            }
            (Some(sheet), _) => Body::Lines(Lines {
                sheet: Arc::clone(sheet),
                rows: sheet.rows(columns).into(),
                colors: Vec::new(),
                coloring: Coloring::NotYet,
            }),
            (None, _) if lines(&file) > 0 => Body::Large(None),
            (None, _) => Body::Note,
        };
        Self {
            area: prepared.area,
            file,
            folded,
            body,
        }
    }

    pub(super) fn prepare(&mut self, task: Task<()>) {
        self.body = Body::Large(Some(task));
    }

    pub(super) fn lay_out(&mut self, columns: Columns) {
        if let Body::Lines(lines) = &mut self.body {
            lines.rows = lines.sheet.rows(columns).into();
        }
    }

    /// The rows in sight, if there are any.
    pub(super) const fn lines(&self) -> Option<&Lines> {
        match &self.body {
            Body::Lines(lines) if !self.folded => Some(lines),
            Body::Lines(_) | Body::Note | Body::Large(_) => None,
        }
    }
}

impl Lines {
    /// The highest number of a line, and the length of the longest line.
    pub(super) fn extent(&self) -> (u32, usize) {
        let lines = self.sheet.lines.iter();
        lines.fold((0, 0), |(number, length), line| {
            let last = match line.side {
                Side::Old(number) | Side::New(number) => number,
                Side::Both { old, new } => old.max(new),
            };
            (number.max(last), length.max(width(&line.text)))
        })
    }
}

/// How many letters of code fit into the same space. Signs of East Asia take two.
fn width(text: &str) -> usize {
    text.chars()
        .map(|sign| if sign < '\u{1100}' { 1 } else { 2 })
        .sum()
}
