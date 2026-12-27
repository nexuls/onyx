//! What is different in the sidebar beside the files (PRV-01). There the files stay in
//! reach: other ones are chosen at any time, so nothing that takes long begins by itself,
//! and the keys stay with them.

use std::sync::Arc;

use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::prelude::*;
use gpui_kit::{AnyView, Context, Div, Window, div};
use onyx_core::{AbsPath, NonEmpty};
use onyx_properties::{AppService, Facts};
use onyx_ui::components::{Available as _, Room, word_button};
use onyx_ui::tokens::space;

use super::folder_size::FolderSize;
use super::{Page, PropertiesView};

/// Where the pages are shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Form {
    /// On a card, with tabs, and with buttons that close it.
    Dialog,
    /// Narrow, and below tabs of the app.
    Sidebar,
}

impl PropertiesView {
    /// Begins to read about these files, for a place beside them. Whoever shows it has the
    /// tabs, and says which page is in front.
    #[must_use]
    pub fn beside(
        items: NonEmpty<AbsPath>,
        page: Page,
        apps: Arc<dyn AppService>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut view = Self::new(items, page, apps, window, cx);
        view.form = Form::Sidebar;
        view
    }

    /// Shows this on top of the general page.
    pub fn set_above(&mut self, view: AnyView) {
        self.above = Some(view);
    }

    /// Adds up the folders, which reads everything in them.
    pub(super) fn measure(&mut self, cx: &mut Context<Self>) {
        let items = self.facts().map(Facts::paths);
        self.size = items.map(|items| cx.new(|cx| FolderSize::new(items, cx)));
        cx.notify();
    }

    /// Only there while something is set up that was not applied.
    pub(super) fn apply_or_reset(&self, cx: &Context<Self>) -> Option<Div> {
        let is_typing = self.is_typing(cx);
        if self.handed_over || (self.draft.edit().is_none() && !is_typing) {
            return None;
        }
        let reset = word_button("reset", "Reset", Room::Bar)
            .on_click(cx.listener(|view, _, window, cx| view.reset(window, cx)));
        let apply = word_button("apply", "Apply", Room::Bar)
            .primary()
            .available(!is_typing)
            .on_click(cx.listener(|view, _, _, cx| view.finish(cx)));
        Some(
            self.warnings(cx).p(space::MEDIUM).child(
                div()
                    .flex()
                    .justify_end()
                    .gap(space::SMALL)
                    .child(reset)
                    .child(apply),
            ),
        )
    }
}
