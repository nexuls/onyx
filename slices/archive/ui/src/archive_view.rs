//! [`ArchiveView`]: what is in an archive, as folders and files (ARC-03).
//!
//! It fills a tab, or stands beside the files with less in it. Everything is there to look
//! at only. To take something out it asks the app, except for a single file to look at,
//! which becomes a temporary copy that is gone with the view.

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::{
    App, Context, EventEmitter, FocusHandle, Focusable, Pixels, ScrollStrategy, SharedString,
    Subscription, Task, UniformListScrollHandle, Window, px,
};
use onyx_archive::{
    About, Choice, Copies, Encoding, End, Id, LeftOut, Order, Password, Stamp, Tree,
};
use onyx_core::{AbsPath, ByteSize, EntryName};

use self::choosing::Chosen;
use self::finding::Find;
use self::locked::Locked;
use self::taking::Taking;
use onyx_ui::sentence;

mod bar;
mod choosing;
mod finding;
mod foot;
mod locked;
mod reading;
mod render;
mod rows;
mod taking;

/// Where the view is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Around {
    /// It fills a tab.
    Tab,
    /// In the sidebar or on the card of the quick preview, where nothing is taken out.
    Files,
}

/// What the user wants to have out of an archive.
#[derive(Clone)]
pub struct Wanted {
    /// The file.
    pub archive: AbsPath,
    /// `None` for everything.
    pub choice: Option<Choice>,
    /// What the user has typed here already.
    pub password: Option<Password>,
    /// How names are read, if the user has chosen that.
    pub encoding: Option<Encoding>,
}

/// Without the password.
impl std::fmt::Debug for Wanted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut words = f.debug_struct("Wanted");
        words.field("archive", &self.archive);
        words.field("choice", &self.choice).finish_non_exhaustive()
    }
}

/// What the view cannot do on its own.
#[derive(Clone, Debug)]
pub enum ArchiveEvent {
    /// It should be unpacked beside the archive.
    ExtractWanted(Wanted),
    /// It should be unpacked where the user pastes it.
    CopyWanted(Wanted),
    /// A copy of a file is ready to be shown.
    FileTaken(AbsPath),
}

enum State {
    /// Dropping it ends that.
    Reading {
        _task: Task<()>,
    },
    /// Everything that could be read is here.
    Ready(End),
    /// Even the names are locked.
    Locked,
    Failed(SharedString),
}

/// Shows one archive.
pub struct ArchiveView {
    archive: AbsPath,
    around: Around,
    password: Option<Password>,
    encoding: Option<Encoding>,
    /// To notice that the file has changed.
    stamp: Option<Stamp>,
    about: Option<About>,
    read: ByteSize,
    tree: Tree,
    left_out: Vec<LeftOut>,
    state: State,
    folder: Id,
    /// The folder that was shown before the archive was read again.
    awaited: Vec<EntryName>,
    order: Order,
    rows: Vec<Id>,
    /// How many things there were when the rows were sorted last.
    arranged: usize,
    chosen: Chosen,
    find: Option<Find>,
    locked: Option<Locked>,
    taking: Option<Taking>,
    copies: Option<Arc<Copies>>,
    /// Those that were made already.
    taken: HashMap<Id, AbsPath>,
    /// The last thing worth telling.
    note: Option<Note>,
    width: Pixels,
    scroll: UniformListScrollHandle,
    focus: FocusHandle,
    _quitting: Subscription,
}

#[derive(Clone)]
struct Note {
    words: SharedString,
    is_trouble: bool,
}

impl EventEmitter<ArchiveEvent> for ArchiveView {}

impl ArchiveView {
    /// Begins to read an archive.
    pub fn new(
        archive: AbsPath,
        around: Around,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let quitting = cx.on_app_quit(|view, _| {
            let copies = view.copies.take();
            async move { drop(copies) }
        });
        let mut view = Self {
            archive,
            around,
            password: None,
            encoding: None,
            stamp: None,
            about: None,
            read: ByteSize::new(0),
            tree: Tree::default(),
            left_out: Vec::new(),
            state: State::Ready(End::Whole),
            folder: Tree::TOP,
            awaited: Vec::new(),
            order: Order::default(),
            rows: Vec::new(),
            arranged: 0,
            chosen: Chosen::default(),
            find: None,
            locked: None,
            taking: None,
            copies: None,
            taken: HashMap::new(),
            note: None,
            width: px(0.0),
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle(),
            _quitting: quitting,
        };
        view.read_again(window, cx);
        view
    }

    /// The file.
    #[must_use]
    pub const fn path(&self) -> &AbsPath {
        &self.archive
    }

    /// Whether there is something to see, even if more comes.
    #[must_use]
    pub const fn is_settled(&self) -> bool {
        self.about.is_some() || !matches!(self.state, State::Reading { .. })
    }

    /// Whether it turned out that there is nothing to look into.
    #[must_use]
    pub const fn has_failed(&self) -> bool {
        matches!(self.state, State::Failed(_))
    }

    /// Whether letters go into a field here.
    #[must_use]
    pub fn is_typing(&self, window: &Window, cx: &App) -> bool {
        let find = self.find.as_ref().map(|it| it.input.focus_handle(cx));
        let locked = self.locked.as_ref().map(|it| it.input.focus_handle(cx));
        let mut fields = find.into_iter().chain(locked);
        fields.any(|field| field.is_focused(window))
    }

    fn say(&mut self, words: impl Into<SharedString>, is_trouble: bool, cx: &mut Context<Self>) {
        self.note = Some(Note {
            words: words.into(),
            is_trouble,
        });
        cx.notify();
    }

    /// Shows another folder. What was chosen lies in the one before.
    fn enter(&mut self, folder: Id, cx: &mut Context<Self>) {
        let before = std::mem::replace(&mut self.folder, folder);
        (self.find, self.note) = (None, None);
        self.chosen = Chosen::default();
        self.arrange();
        // On the way up, the cursor stays on the folder that was left.
        let place = self.rows.iter().position(|id| *id == before);
        if let Some(place) = place {
            self.chosen.put_cursor(before);
            self.scroll.scroll_to_item(place, ScrollStrategy::Center);
        } else {
            self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        }
        cx.notify();
    }

    fn leave_folder(&mut self, cx: &mut Context<Self>) {
        if self.folder != Tree::TOP {
            self.enter(self.tree.around(self.folder), cx);
        }
    }

    /// Finds out which rows there are.
    fn arrange(&mut self) {
        let words = self.find.as_ref().map(|find| &find.words);
        self.rows = match words.filter(|words| !words.trim().is_empty()) {
            Some(words) => self.tree.find(self.folder, words, self.order),
            None => self.tree.rows(self.folder, self.order),
        };
        self.arranged = self.tree.count();
    }

    /// What is chosen, or all of it.
    fn wanted(&self) -> Wanted {
        let ids = self.chosen.in_order(&self.rows);
        Wanted {
            archive: self.archive.clone(),
            choice: self.tree.choose(ids),
            password: self.password.clone(),
            encoding: self.encoding,
        }
    }

    fn extract(&self, cx: &mut Context<Self>) {
        if self.around == Around::Tab && !self.has_failed() {
            cx.emit(ArchiveEvent::ExtractWanted(self.wanted()));
        }
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        let wanted = self.wanted();
        if self.around == Around::Tab && wanted.choice.is_some() {
            cx.emit(ArchiveEvent::CopyWanted(wanted));
            self.say("Paste it into a folder to extract it there", false, cx);
        }
    }
}

impl Focusable for ArchiveView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        let locked = self.locked.as_ref();
        locked.map_or_else(|| self.focus.clone(), |it| it.input.focus_handle(cx))
    }
}

impl Drop for ArchiveView {
    fn drop(&mut self) {
        // Removing them may take a moment.
        if let Some(copies) = self.copies.take() {
            std::thread::spawn(move || drop(copies));
        }
    }
}
