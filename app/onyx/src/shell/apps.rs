//! Opens the chosen files with an app that the user picks.
//!
//! The `browse` slice knows the files, the `apps` slice finds the app, and the
//! `transfer` slice shows what went wrong.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Window};
use onyx_apps::App;
use onyx_apps_ui::{AppsEvent, AppsView, OpenWith};
use onyx_core::{AbsPath, NonEmpty};

use super::Shell;
use super::dialog::Content;

impl Shell {
    /// Asks which app shall open the chosen files.
    pub(super) fn choose_app(&mut self, _: &OpenWith, window: &mut Window, cx: &mut Context<Self>) {
        let view = self.files.read(cx).view(cx).map(|view| view.read(cx));
        let Some(view) = view else {
            return;
        };
        let files = view.chosen().filter(|_| !view.is_naming());
        let Some(files) = files.filter(|_| !self.questions.read(cx).asks()) else {
            return;
        };
        self.show_apps(files, window, cx);
    }

    pub(super) fn show_apps(
        &mut self,
        files: NonEmpty<AbsPath>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let service = self.apps.clone();
        let view = cx.new(|cx| AppsView::new(service, files, window, cx));
        view.update(cx, |view, cx| view.focus(window, cx));
        let events = cx.subscribe_in(&view, window, |shell, _, event, window, cx| {
            shell.close_dialog(window, cx);
            if let AppsEvent::Chosen { app, files } = event {
                shell.open_with(app.clone(), files.clone(), cx);
            }
        });
        self.show_dialog(Content::Apps(view), events, window, cx);
    }

    /// Finding and starting a program takes a moment, so it happens elsewhere.
    fn open_with(&self, app: App, files: NonEmpty<AbsPath>, cx: &mut Context<Self>) {
        let title = format!("{} could not be opened", app.title);
        let service = self.apps.clone();
        let opened = cx.background_spawn(async move { service.open(&app, &files) });
        let transfers = self.transfers.downgrade();
        cx.spawn(async move |_, cx| {
            if let Err(error) = opened.await {
                // Fails when the window has closed.
                let _ = transfers.update(cx, |model, cx| {
                    model.report(title, format!("{error}."), cx);
                });
            }
        })
        .detach();
    }
}
