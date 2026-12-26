//! [`StatusBar`]: one line at the bottom of the window about what is in front.
//!
//! From left to right: the branch, how it stands to its server and what can be done
//! about that; then the folder, the text, and the bell. The slices draw their own parts.
//! The bar is a view of its own, so that a moving cursor draws only this line again.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, EntityId, Role, SharedString, Subscription, Window, div};
use onyx_browse_ui::BrowseView;
use onyx_core::{Entry, Permissions};
use onyx_editor_ui::StatusLine as TextLine;
use onyx_geode_ui::TreeView;
use onyx_git_ui::{Repositories, StatusLine as GitLine};
use onyx_transfer_ui::TransferView;
use onyx_ui::tokens::{bar, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::tab::TabView;

/// The line. The shell tells it what is in front.
pub(super) struct StatusBar {
    git: Entity<GitLine>,
    text: Entity<TextLine>,
    /// Has the bell, and the list that it opens.
    notices: Entity<TransferView>,
    files: Option<Watched>,
    _notices: Subscription,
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
    pub(super) fn new(
        repositories: Entity<Repositories>,
        notices: Entity<TransferView>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            _notices: cx.observe(&notices, |_, _, cx| cx.notify()),
            git: cx.new(|_| GitLine::new(repositories)),
            text: cx.new(|_| TextLine::default()),
            notices,
            files: None,
        }
    }

    /// Another tab may be in front, or the same shows something else. `tree` is the one
    /// beside the tabs.
    pub(super) fn follow(
        &mut self,
        tab: &Entity<TabView>,
        tree: Option<Entity<TreeView>>,
        cx: &mut Context<Self>,
    ) {
        let tab = tab.read(cx);
        let (folder, editor) = (tab.folder(cx), tab.editor().cloned());
        let source = tab.files().cloned().map(Source::Folder);
        let source = source.or(tree.map(Source::Tree));
        self.git.update(cx, |git, cx| git.go_to(folder, cx));
        self.text.update(cx, |text, cx| text.show(editor, cx));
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
        let palette = cx.strata().palette();
        let (files, permissions) = self.about_files(cx);
        let permissions = permissions.map(|permissions| {
            let permissions = SharedString::from(permissions.to_string());
            part("permissions", "Permissions", permissions)
        });
        let text = (!self.text.read(cx).is_empty()).then(|| self.text.clone());
        let bell = self.notices.update(cx, |view, cx| view.bell(cx));
        div()
            .id("status-bar")
            .role(Role::Group)
            .aria_label("Status bar")
            .test_support()
            .flex_none()
            .h(bar::FOOTER)
            .w_full()
            .px(space::SMALL)
            .flex()
            .items_center()
            .gap(space::MEDIUM)
            .overflow_hidden()
            .whitespace_nowrap()
            .text_size(text::SMALL)
            .text_color(palette.muted.hsla())
            .child(self.git.clone())
            .child(div().flex_1())
            .child(part("status", "Status", files))
            .children(permissions)
            .children(text)
            .child(bell)
    }
}

/// Words that say something about what is in front.
fn part(id: &'static str, label: &'static str, words: SharedString) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Status)
        .aria_label(label)
        .aria_value(words.clone())
        .test_support()
        .min_w_0()
        .truncate()
        .child(words)
}
