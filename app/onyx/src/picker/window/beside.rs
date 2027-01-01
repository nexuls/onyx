//! [`Beside`]: the preview at the right of the files in a dialog (PRV-01, APP-23).
//!
//! It is off at first, since the window is small, and nobody keeps whether it was on: the
//! settings belong to Onyx. Like the card, it is only to look at.

use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, EventEmitter, Pixels, Role, Subscription, Task, Window, div, px};
use onyx_browse_ui::{BrowseEvent, BrowseView, Tool, ToolPlace};
use onyx_core::AbsPath;
use onyx_preview::Panel;
use onyx_preview_ui::{GlanceEvent, GlanceView, TogglePreview};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::page::{Page, in_question};
use crate::thumbnails;

/// While an arrow key is held, only the file where it stops is read.
const REST: Duration = Duration::from_millis(100);

/// The user wants to change the file, which cannot be done here.
pub(super) struct ChangeWanted;

pub(super) struct Beside {
    files: Entity<BrowseView>,
    page: Entity<Page>,
    /// The file on the page.
    shown: Option<AbsPath>,
    panel: Panel,
    /// `None` while it is off, or while the window is too narrow for it.
    width: Option<Pixels>,
    reading: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<ChangeWanted> for Beside {}

impl Beside {
    /// Lays itself beside these files, with a button to show it.
    pub(super) fn new(files: Entity<BrowseView>, cx: &mut Context<Self>) -> Self {
        let this = cx.entity();
        files.update(cx, |files, cx| {
            files.set_beside(this.into(), cx);
            files.set_tools(vec![Tool {
                icon: IconName::PanelRight.into(),
                words: "Preview sidebar".into(),
                action: Box::new(TogglePreview),
                place: ToolPlace::Everywhere,
                is_on: BrowseView::shares_room,
            }]);
        });
        let pictures = thumbnails::model(cx);
        let glance = cx.new(|_| GlanceView::new(pictures));
        let mut panel = Panel::default();
        panel.close();
        Self {
            _subscriptions: [
                cx.subscribe(&files, |beside, _, event, cx| beside.hear(event, cx)),
                cx.subscribe(&glance, |_, _, event, cx| match event {
                    GlanceEvent::TextWanted(_) => cx.emit(ChangeWanted),
                    // Those are given from tabs only.
                    GlanceEvent::Talk(_) => {}
                }),
            ],
            page: cx.new(|cx| Page::new(glance, cx)),
            files,
            shown: None,
            panel,
            width: None,
            reading: None,
        }
    }

    pub(super) fn toggle(&mut self, cx: &mut Context<Self>) {
        if self.panel.is_open() {
            self.panel.close();
        } else {
            self.panel.open();
        }
        self.fit(cx);
    }

    /// The file that is shown, if it is there at all.
    #[cfg(test)]
    fn shown(&self) -> Option<AbsPath> {
        self.shown.clone().filter(|_| self.width.is_some())
    }

    fn hear(&mut self, event: &BrowseEvent, cx: &mut Context<Self>) {
        match event {
            BrowseEvent::Chosen(_) | BrowseEvent::FilesChanged | BrowseEvent::FolderChanged => {
                self.read_soon(cx);
            }
            BrowseEvent::Resized => self.fit(cx),
            BrowseEvent::Refreshed
            | BrowseEvent::FileOpened(_)
            | BrowseEvent::NewTabWanted(_)
            | BrowseEvent::FileOpenedBehind(_)
            | BrowseEvent::LookWanted
            | BrowseEvent::SettingsChanged
            | BrowseEvent::FilesDropped { .. }
            | BrowseEvent::RenameWanted { .. } => {}
        }
    }

    /// Takes the room that it needs, or none.
    fn fit(&mut self, cx: &mut Context<Self>) {
        let both = self.files.read(cx).whole_width();
        let panel = Some(self.panel).filter(|panel| panel.is_open());
        let width = panel.and_then(|panel| panel.fitting(both.into()));
        let comes = self.width.is_none() && width.is_some();
        self.width = width.map(|width| px(width.into()));
        let room = self.width.unwrap_or_default();
        self.files.update(cx, |files, cx| files.set_room(room, cx));
        if comes {
            self.read(cx);
        }
        cx.notify();
    }

    fn read_soon(&mut self, cx: &mut Context<Self>) {
        if self.width.is_none() {
            return;
        }
        self.reading = Some(cx.spawn(async move |beside, cx| {
            cx.background_executor().timer(REST).await;
            // Fails when the dialog was closed.
            let _ = beside.update(cx, Self::read);
        }));
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        self.reading = None;
        let looked = in_question(self.files.read(cx));
        self.page.update(cx, |page, cx| match &looked {
            Some(looked) => page.show(looked, cx),
            None => page.forget(cx),
        });
        self.shown = looked.map(|looked| looked.path);
        cx.notify();
    }
}

impl Render for Beside {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let muted = palette.muted.hsla();
        let content = if self.shown.is_some() {
            self.page.clone().into_any_element()
        } else {
            let hint = div().p(space::LARGE).text_sm().text_color(muted);
            hint.child("Choose a file to see it here")
                .into_any_element()
        };
        let place = div().h_full();
        place.when_some(self.width, |place, width| {
            place.child(
                div()
                    .id("preview")
                    .role(Role::Complementary)
                    .aria_label("Preview")
                    .test_support()
                    .w(width)
                    .h_full()
                    .overflow_hidden()
                    .border_l_1()
                    .border_color(palette.hairline.hsla())
                    .child(content),
            )
        })
    }
}

#[cfg(test)]
impl super::PickerWindow {
    /// The file beside the others.
    pub(in crate::picker) fn previewed(&self, cx: &gpui_kit::App) -> Option<AbsPath> {
        self.beside.read(cx).shown()
    }
}
