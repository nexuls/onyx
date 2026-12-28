//! [`FilePart`]: one file on the page.

use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::Task;
use onyx_git::{Area, Colors, Columns, Content, Diff, FileDiff, Pair, Row, Sheet, Side};

use super::FileKey;

/// Files with more lines are not shown at once. Such a file was mostly written by a
/// program, and hides those that somebody wants to read.
pub(super) const LARGE: usize = 3_000;

/// How the lines of all files are laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Lay {
    pub(super) columns: Columns,
    /// How many letters of code fit into a row, if longer lines are broken there.
    pub(super) wrap: Option<usize>,
}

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
        tab: usize,
    ) -> Vec<Self> {
        // The same path can be there twice, with a part that is staged.
        let mut by_path: HashMap<_, Vec<_>> = HashMap::new();
        for known in known {
            by_path.entry(&known.0.path).or_default().push(known);
        }
        let areas: Vec<_> = (0..diff.files.len()).map(|file| diff.area(file)).collect();
        let prepare = |(file, area): (Arc<FileDiff>, Area)| {
            let known = by_path.get(&file.path).into_iter().flatten();
            let known = known
                .copied()
                .find(|(known, sheet)| *known == file && sheet.tab == tab);
            if let Some((known, sheet)) = known {
                return Self {
                    area,
                    file: Arc::clone(known),
                    sheet: Some(Arc::clone(sheet)),
                };
            }
            let sheet = match &file.content {
                Content::Text(patch) if large == Large::Shown || lines(&file) <= LARGE => {
                    Some(Arc::new(Sheet::with_tab(patch, tab)))
                }
                Content::Text(_)
                | Content::Same
                | Content::Binary
                | Content::Conflict
                | Content::TooLarge
                | Content::Unreadable
                | Content::Submodule { .. } => None,
            };
            Self { area, file, sheet }
        };
        diff.files.into_iter().zip(areas).map(prepare).collect()
    }

    pub(super) fn key(&self) -> FileKey {
        (self.area, self.file.path.clone())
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
        | Content::Unreadable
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
    /// Which piece of its line each row shows, if long lines are broken. Empty if not.
    pieces: Vec<usize>,
    /// The row at which each hunk begins.
    pub(super) hunks: Rc<[usize]>,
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
    pub(super) fn new(prepared: &Prepared, old: Option<Self>, lay: Lay) -> Self {
        let file = Arc::clone(&prepared.file);
        let folded = old.as_ref().is_some_and(|old| old.folded);
        let body = match (&prepared.sheet, old.map(|old| old.body)) {
            (Some(sheet), Some(Body::Lines(lines))) if Arc::ptr_eq(sheet, &lines.sheet) => {
                Body::Lines(lines)
            }
            (Some(sheet), _) => Body::Lines(Lines::new(Arc::clone(sheet), lay)),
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

    pub(super) fn lay_out(&mut self, lay: Lay) {
        if let Body::Lines(lines) = &mut self.body {
            lines.lay_out(lay);
        }
    }

    pub(super) fn key(&self) -> FileKey {
        (self.area, self.file.path.clone())
    }

    pub(super) fn is(&self, (area, path): &FileKey) -> bool {
        self.area == *area && self.file.path == *path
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
    fn new(sheet: Arc<Sheet>, lay: Lay) -> Self {
        let mut lines = Self {
            sheet,
            rows: [].into(),
            pieces: Vec::new(),
            hunks: [].into(),
            colors: Vec::new(),
            coloring: Coloring::NotYet,
        };
        lines.lay_out(lay);
        lines
    }

    fn lay_out(&mut self, lay: Lay) {
        let rows = self.sheet.rows(lay.columns);
        self.pieces.clear();
        self.rows = match lay.wrap {
            None => rows.into(),
            Some(room) => {
                let mut broken = Vec::with_capacity(rows.len());
                for row in rows {
                    let pieces = self.length(row).div_ceil(room.max(1)).max(1);
                    broken.extend(std::iter::repeat_n(row, pieces));
                    self.pieces.extend(0..pieces);
                }
                broken.into()
            }
        };
        let rows = self.rows.iter().enumerate().skip(1);
        let later = rows.filter_map(|(place, row)| match row {
            Row::Hunk(_) => Some(place),
            Row::Line(_) | Row::Pair(_) => None,
        });
        // The first one can lack its own row.
        self.hunks = std::iter::once(0).chain(later).collect();
    }

    /// How many letters the longer line of a row has.
    fn length(&self, row: Row) -> usize {
        let of = |line: usize| {
            let line = self.sheet.lines.get(line);
            line.map_or(0, |line| width(&line.text))
        };
        match row {
            Row::Hunk(_) => 0,
            Row::Line(line) | Row::Pair(Pair::Old(line) | Pair::New(line)) => of(line),
            Row::Pair(Pair::Both { old, new }) => of(old).max(of(new)),
        }
    }

    /// Which piece of its line a row shows. The first one has the number.
    pub(super) fn piece(&self, row: usize) -> usize {
        self.pieces.get(row).copied().unwrap_or(0)
    }

    /// All rows with pieces of the same line.
    pub(super) fn rows_of_line(&self, row: usize) -> Range<usize> {
        let first = row - self.piece(row);
        let mut next = row + 1;
        while self.piece(next) > 0 {
            next += 1;
        }
        first..next
    }

    /// The rows at which hunks begin, except for the first one, which is where the file
    /// begins.
    pub(super) fn later_hunks(&self) -> impl DoubleEndedIterator<Item = usize> {
        self.hunks.iter().copied().skip(1)
    }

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
