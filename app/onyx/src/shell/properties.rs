//! Shows everything about files, and changes their permissions.
//!
//! The `properties` slice says what is to be changed. The `transfer` slice does it, so
//! it can be stopped and undone like any other change.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Window};
use onyx_apps_ui::Purpose;
use onyx_core::{AbsPath, NonEmpty};
use onyx_properties_ui::{Page, PropertiesEvent, PropertiesView, ShowProperties};
use onyx_transfer::Request;

use super::Shell;
use super::dialog::Content;

/// Where the properties are shown that led to a choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Back {
    /// They were on a card, which made room for the choice.
    ToTheDialog,
    /// They are still there, beside the files.
    ToTheFiles,
}

impl Shell {
    /// About the chosen files, or about the folder on screen.
    pub(super) fn ask_for_properties(
        &mut self,
        _: &ShowProperties,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let items = self.looked_at(window, cx).or_else(|| self.chosen(cx));
        let items = items.or_else(|| self.target(cx).map(NonEmpty::one));
        if let Some(items) = items.filter(|_| !self.questions.read(cx).asks()) {
            self.show_properties(items, Page::General, window, cx);
        }
    }

    pub(super) fn show_properties(
        &mut self,
        items: NonEmpty<AbsPath>,
        page: Page,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let apps = self.apps.service();
        let view = cx.new(|cx| PropertiesView::new(items, page, apps, window, cx));
        view.update(cx, |view, cx| view.focus(window, cx));
        let events = cx.subscribe_in(&view, window, |shell, _, event, window, cx| {
            shell.change_properties(event, Back::ToTheDialog, window, cx);
        });
        self.show_dialog(Content::Properties(view), events, window, cx);
    }

    /// Does what was asked for in the dialog, or beside the files.
    pub(super) fn change_properties(
        &mut self,
        wanted: &PropertiesEvent,
        back: Back,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match wanted {
            PropertiesEvent::Closed => self.close_dialog(window, cx),
            PropertiesEvent::AppWanted(files) => {
                self.show_apps(files.clone(), Purpose::MakeUsual, back, window, cx);
            }
            PropertiesEvent::AccessWanted { items, edit } => {
                let (items, edit) = (items.clone(), *edit);
                self.transfers.update(cx, |model, cx| {
                    model.run(Request::ChangeAccess { items, edit }, cx);
                });
            }
        }
    }

    /// The properties must be read again after files were changed.
    pub(super) fn refresh_properties(&self, window: &Window, cx: &mut Context<Self>) {
        if let Some(Content::Properties(view)) = self.content() {
            view.update(cx, |view, cx| view.refresh(window, cx));
        }
    }
}
