//! [`FileList`]: changed files below each other, as a way to their diffs.
//!
//! The same list stands above the history of a repository and beside a diff. It only
//! says what the user chose, since each of the two does something else with it.

use gpui_kit::{
    App, Context, EventEmitter, FocusHandle, Focusable, ScrollStrategy, UniformListScrollHandle,
};
use onyx_core::Mark;
use onyx_git::{Area, Changed, Extent, RepoPath};

use crate::diff_view::FileKey;
use crate::{Choice, Ground};

mod render;

/// What the user did in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FileListEvent {
    /// They chose a file.
    Chosen(FileKey, Choice),
    /// Its change belongs into the next commit, or no longer. Without a path, all of them
    /// in this area do.
    StagingWanted(Area, Option<RepoPath>),
    /// Its change is to be thrown away, or without a path, all that are not staged.
    DiscardWanted(Option<RepoPath>),
}

/// What the list is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// Only to look at the changes.
    Look,
    /// To choose what will be in the next commit as well.
    Stage,
}

pub(crate) struct FileList {
    files: Vec<Changed>,
    lines: Vec<Line>,
    chosen: Option<FileKey>,
    scroll: UniformListScrollHandle,
    focus: FocusHandle,
    ground: Ground,
    purpose: Purpose,
}

/// A line of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    /// Above so many files that have their changes there.
    Heading(Area, usize),
    /// A file, by its place among all.
    File(usize),
}

impl EventEmitter<FileListEvent> for FileList {}

impl Focusable for FileList {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl FileList {
    pub(crate) fn new(ground: Ground, purpose: Purpose, cx: &Context<Self>) -> Self {
        Self {
            ground,
            purpose,
            files: Vec::new(),
            lines: Vec::new(),
            chosen: None,
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle().tab_stop(true),
        }
    }

    /// Shows these files. Those of one area stand together already.
    pub(crate) fn set(&mut self, files: &[Changed], cx: &mut Context<Self>) {
        if self.files == files {
            return;
        }
        self.files = files.to_vec();
        self.lines.clear();
        let mut place = 0;
        for group in self.files.chunk_by(|one, next| one.area == next.area) {
            // In a commit there is only one kind.
            if let Some(first) = group.first().filter(|first| first.area != Area::Commit) {
                self.lines.push(Line::Heading(first.area, group.len()));
            }
            let end = place + group.len();
            self.lines.extend((place..end).map(Line::File));
            place = end;
        }
        cx.notify();
    }

    /// Marks a file. The list says nothing about it.
    pub(crate) fn choose(&mut self, file: Option<FileKey>, cx: &mut Context<Self>) {
        if self.chosen != file {
            self.chosen = file;
            self.show_chosen();
            cx.notify();
        }
    }

    pub(crate) const fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// Whether a file can be staged or taken back here. A conflict has to be solved first.
    fn stages(&self, file: &Changed) -> bool {
        self.purpose == Purpose::Stage && file.mark != Some(Mark::Conflict)
    }

    /// Whether a button for all files of an area would do something. Another repository is
    /// only staged by itself.
    pub(crate) fn acts_on_all(&self, area: Area) -> bool {
        self.files
            .iter()
            .any(|file| file.area == area && self.stages(file) && file.extent != Extent::Folder)
    }

    /// Stages the chosen file, or takes it back.
    fn stage_chosen(&self, cx: &mut Context<Self>) {
        let file = self.chosen_file().filter(|file| self.stages(file));
        if let Some(file) = file {
            let (area, path) = (file.area, file.path.clone());
            cx.emit(FileListEvent::StagingWanted(area, Some(path)));
        }
    }

    /// Whether the change of a file can be thrown away here. What is staged has to be taken
    /// back first, and another repository is more than a change.
    fn discards(&self, file: &Changed) -> bool {
        self.stages(file) && file.area == Area::Files && file.extent != Extent::Folder
    }

    fn discard_chosen(&self, cx: &mut Context<Self>) {
        let file = self.chosen_file().filter(|file| self.discards(file));
        if let Some(file) = file {
            cx.emit(FileListEvent::DiscardWanted(Some(file.path.clone())));
        }
    }

    fn chosen_file(&self) -> Option<&Changed> {
        match self.lines.get(self.position()?)? {
            Line::Heading(..) => None,
            Line::File(file) => self.files.get(*file),
        }
    }

    fn key(&self, line: usize) -> Option<FileKey> {
        match self.lines.get(line)? {
            Line::Heading(..) => None,
            Line::File(file) => {
                let file = self.files.get(*file)?;
                Some((file.area, file.path.clone()))
            }
        }
    }

    /// The line of the chosen file.
    fn position(&self) -> Option<usize> {
        let (area, path) = self.chosen.as_ref()?;
        let is_chosen = |line: &Line| match line {
            Line::Heading(..) => false,
            Line::File(file) => {
                let file = self.files.get(*file);
                file.is_some_and(|file| file.area == *area && file.path == *path)
            }
        };
        self.lines.iter().position(is_chosen)
    }

    fn show_chosen(&self) {
        if let Some(line) = self.position() {
            self.scroll.scroll_to_item(line, ScrollStrategy::Nearest);
        }
    }

    /// Goes on by so many files, or to the first one.
    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let files: Vec<_> = (0..self.lines.len())
            .filter(|line| matches!(self.lines[*line], Line::File(_)))
            .collect();
        let now = self.position();
        let now = now.and_then(|line| files.iter().position(|file| *file == line));
        let next = now.map_or(0, |now| now.saturating_add_signed(by));
        let next = next.min(files.len().saturating_sub(1));
        let key = files.get(next).and_then(|line| self.key(*line));
        if let Some(key) = key {
            self.choose(Some(key.clone()), cx);
            cx.emit(FileListEvent::Chosen(key, Choice::Moved));
        }
    }

    fn enter(&self, cx: &mut Context<Self>) {
        if let Some(key) = self.position().and_then(|line| self.key(line)) {
            cx.emit(FileListEvent::Chosen(key, Choice::Opened));
        }
    }
}
