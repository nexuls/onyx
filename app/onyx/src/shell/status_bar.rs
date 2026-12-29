//! [`StatusBar`]: one line at the bottom of each pane about what is in it.
//!
//! From left to right: the branch, how it stands to its server and what can be done
//! about that; then the folder and the text. The slices draw their own parts, and here
//! is decided which of them matter most, for panes that are too narrow for all. A bar is
//! a view of its own, so that a moving cursor draws only this line again.

use std::collections::HashMap;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, EntityId, Role, SharedString, Subscription, Window, div};
use onyx_browse_ui::BrowseView;
use onyx_core::{Entry, Permissions};
use onyx_editor_ui::StatusLine as TextLine;
use onyx_geode_ui::TreeView;
use onyx_git_ui::{Remote, Repositories, StatusLine as GitLine};
use onyx_guests_ui::Sharing;
use onyx_transfer_ui::TransferView;
use onyx_ui::components::FittedRow;
use onyx_ui::tokens::text;
use onyx_ui::{ActiveStrata as _, ToHsla as _};
use onyx_workbench::PaneId;

use crate::files::{Files, Place};
use crate::sharing;
use crate::tab::TabView;

/// What matters most in a bar. The last ones are left out first.
///
/// The first few are what people look for all the time. Then comes what can also be
/// found elsewhere, and at the end what hardly ever changes.
#[derive(Clone, Copy)]
#[repr(u8)]
enum Rank {
    /// How much is there or chosen, where the cursor is, or how guests are connected.
    Here,
    /// Whether the text is on the disk.
    Saved,
    Branch,
    /// Who sees the slides from another place.
    People,
    /// Something is running, and can be stopped.
    Working,
    Counts,
    Permissions,
    /// Fetch, pull and push.
    Remote,
    Encoding,
    Indentation,
    Endings,
}

/// The bars of the panes on screen, and the bell beside the last of them.
pub(super) struct Bars {
    repositories: Entity<Repositories>,
    panes: HashMap<PaneId, Entity<StatusBar>>,
    /// Those of the tabs that are leaving the screen, which number their panes anew.
    left: Option<(Place, HashMap<PaneId, Entity<StatusBar>>)>,
    pub(super) bell: Entity<Bell>,
}

impl Bars {
    pub(super) fn new(
        repositories: Entity<Repositories>,
        notices: Entity<TransferView>,
        cx: &mut App,
    ) -> Self {
        let bell = cx.new(|cx| Bell {
            _changes: cx.observe(&notices, |_, _, cx| cx.notify()),
            notices,
        });
        Self {
            repositories,
            panes: HashMap::new(),
            left: None,
            bell,
        }
    }

    /// Other panes or tabs may be on screen, or the same show something else. `tree` is
    /// the one beside the tabs, and belongs to the pane that has the focus.
    pub(super) fn follow(&mut self, files: &Files, tree: Option<&Entity<TreeView>>, cx: &mut App) {
        let workspace = files.workspace().read(cx).workspace();
        let focused = workspace.focused().id();
        let shown = workspace.panes().map(|pane| {
            let tab = pane.tabs.current().clone();
            (pane.id(), tab)
        });
        let shown: Vec<_> = shown.collect();
        self.panes
            .retain(|id, _| shown.iter().any(|(pane, _)| pane == id));
        for (pane, tab) in shown {
            let tree = tree.filter(|_| pane == focused).cloned();
            let repositories = &self.repositories;
            let bar = self.panes.entry(pane);
            let bar = bar.or_insert_with(|| cx.new(|cx| StatusBar::new(repositories.clone(), cx)));
            bar.update(cx, |bar, cx| bar.follow(&tab, tree, cx));
        }
    }

    /// The tabs of this place leave the screen, and take their bars along.
    pub(super) fn leave(&mut self, place: Place) {
        self.left = Some((place, std::mem::take(&mut self.panes)));
    }

    /// They are gone.
    pub(super) fn forget_left(&mut self) {
        self.left = None;
    }

    pub(super) fn of(&self, place: &Place, pane: PaneId) -> Option<&Entity<StatusBar>> {
        let left = self.left.as_ref().filter(|(left, _)| left == place);
        left.map_or(&self.panes, |(_, panes)| panes).get(&pane)
    }
}

/// The bell of the window. The slice draws it together with the list that it opens, and
/// this is only its place.
pub(super) struct Bell {
    notices: Entity<TransferView>,
    _changes: Subscription,
}

impl Render for Bell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.notices.update(cx, |view, cx| view.bell(cx))
    }
}

/// The line of one pane.
pub(super) struct StatusBar {
    git: Entity<GitLine>,
    text: Entity<TextLine>,
    files: Option<Watched>,
    /// While the speaker view is in front.
    guests: Option<(Entity<Sharing>, Subscription)>,
    _lines: [Subscription; 2],
}

/// The files that the bar tells about.
struct Watched {
    source: Source,
    _changes: Subscription,
}

/// Where files are chosen.
#[derive(Clone)]
pub(super) enum Source {
    Folder(Entity<BrowseView>),
    /// In Geode.
    Tree(Entity<TreeView>),
}

impl Source {
    fn id(&self) -> EntityId {
        match self {
            Self::Folder(view) => view.entity_id(),
            Self::Tree(view) => view.entity_id(),
        }
    }
}

impl StatusBar {
    fn new(repositories: Entity<Repositories>, cx: &mut Context<Self>) -> Self {
        let git = cx.new(|_| GitLine::new(repositories));
        let text = cx.new(|_| TextLine::default());
        Self {
            _lines: [
                cx.observe(&git, |_, _, cx| cx.notify()),
                cx.observe(&text, |_, _, cx| cx.notify()),
            ],
            git,
            text,
            files: None,
            guests: None,
        }
    }

    /// Another tab may be in front, or the same shows something else. `tree` is the one
    /// beside the tabs.
    fn follow(
        &mut self,
        tab: &Entity<TabView>,
        tree: Option<Entity<TreeView>>,
        cx: &mut Context<Self>,
    ) {
        let tab = tab.read(cx);
        let (folder, editor) = (tab.folder(cx), tab.editor().cloned());
        let guests = sharing::guests(cx).filter(|_| tab.is_presenting(cx));
        let source = tab.files().cloned().map(Source::Folder);
        let source = source.or(tree.map(Source::Tree));
        self.git.update(cx, |git, cx| git.go_to(folder, cx));
        self.text.update(cx, |text, cx| text.show(editor, cx));
        self.follow_guests(guests, cx);
        let known = self.files.as_ref().map(|files| files.source.id());
        if known != source.as_ref().map(Source::id) {
            self.files = source.map(|source| Watched {
                _changes: match &source {
                    Source::Folder(view) => cx.observe(view, |_, _, cx| cx.notify()),
                    Source::Tree(view) => cx.observe(view, |_, _, cx| cx.notify()),
                },
                source,
            });
            cx.notify();
        }
    }

    fn follow_guests(&mut self, guests: Option<Entity<Sharing>>, cx: &mut Context<Self>) {
        if self.guests.as_ref().map(|(it, _)| it) == guests.as_ref() {
            return;
        }
        self.guests = guests.map(|it| {
            let changes = cx.observe(&it, |_, _, cx| cx.notify());
            (it, changes)
        });
        cx.notify();
    }

    /// What is there or chosen, and who may do what with it.
    fn about_files(&self, cx: &Context<Self>) -> (SharedString, Option<Permissions>) {
        match self.files.as_ref().map(|files| &files.source) {
            Some(Source::Folder(view)) => {
                let view = view.read(cx);
                (view.status(), view.permissions())
            }
            Some(Source::Tree(view)) => {
                let chosen = view.read(cx).chosen_entry();
                let size = chosen.and_then(|entry| entry.kind.size());
                let size = size.map(|size| size.to_string().into());
                (
                    size.unwrap_or_default(),
                    chosen.and_then(|entry: &Entry| entry.permissions),
                )
            }
            None => (SharedString::default(), None),
        }
    }
}

impl Render for StatusBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut row = FittedRow::default();
        if let Some(git) = self.git.read(cx).parts(cx) {
            let (rank, remote) = match git.remote {
                Remote::Working(remote) => (Rank::Working, remote),
                Remote::Offered(remote) => (Rank::Remote, remote),
            };
            row = row
                .left(Rank::Branch as u8, git.branch)
                .left(Rank::Counts as u8, git.counts)
                .left(rank as u8, remote);
        }
        let (files, permissions) = self.about_files(cx);
        if !files.is_empty() {
            row = row.right(Rank::Here as u8, part("status", "Status", files));
        }
        if let Some(permissions) = permissions {
            let permissions = permissions.to_string().into();
            let permissions = part("permissions", "Permissions", permissions);
            row = row.right(Rank::Permissions as u8, permissions);
        }
        if let Some(text) = self.text.read(cx).parts(cx) {
            row = row
                .right(Rank::Here as u8, text.place)
                .right(Rank::Indentation as u8, text.indentation)
                .right(Rank::Encoding as u8, text.encoding)
                .right(Rank::Endings as u8, text.endings)
                .right(Rank::Saved as u8, text.saved);
        }
        let guests = self.guests.as_ref();
        if let Some(guests) = guests.and_then(|(it, _)| onyx_guests_ui::status_parts(it, cx)) {
            row = row
                .right(Rank::People as u8, guests.people)
                .right(Rank::Here as u8, guests.connection);
        }
        div()
            .id("status-bar")
            .role(Role::Group)
            .aria_label("Status bar")
            .test_support()
            .size_full()
            .whitespace_nowrap()
            .text_size(text::SMALL)
            .text_color(cx.strata().palette().muted.hsla())
            .child(row)
    }
}

/// Words that say something about what is in the pane.
fn part(id: &'static str, label: &'static str, words: SharedString) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Status)
        .aria_label(label)
        .aria_value(words.clone())
        .test_support()
        .truncate()
        .child(words)
}
