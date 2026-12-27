//! Opens the chosen files with an app that the user picks, once or from now on.
//!
//! The `browse` slice knows the files, the `apps` slice finds the app, and the
//! `transfer` slice shows what went wrong.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Window};
use onyx_apps::{App, make_usual};
use onyx_apps_ui::{AppsEvent, AppsView, OpenWith, Purpose};
use onyx_core::{AbsPath, NonEmpty};

use onyx_properties_ui::Page as PropertyPage;

use super::Shell;
use super::dialog::Content;
use super::properties::Back;

impl Shell {
    /// Asks which app shall open the chosen files.
    pub(super) fn choose_app(&mut self, _: &OpenWith, window: &mut Window, cx: &mut Context<Self>) {
        let Some(files) = self.chosen(cx).filter(|_| !self.questions.read(cx).asks()) else {
            return;
        };
        self.show_apps(files, Purpose::Open, Back::ToTheFiles, window, cx);
    }

    pub(super) fn show_apps(
        &mut self,
        files: NonEmpty<AbsPath>,
        purpose: Purpose,
        back: Back,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let service = self.apps.clone();
        let view = cx.new(|cx| AppsView::new(service, files, purpose, window, cx));
        view.update(cx, |view, cx| view.focus(window, cx));
        let events = cx.subscribe_in(&view, window, move |shell, _, event, window, cx| {
            shell.close_dialog(window, cx);
            match event {
                AppsEvent::Chosen {
                    purpose: Purpose::Open,
                    app,
                    files,
                } => shell.open_with(app.clone(), files.clone(), cx),
                AppsEvent::Chosen {
                    purpose: Purpose::MakeUsual,
                    app,
                    files,
                } => shell.make_usual(app.clone(), files.clone(), back, window, cx),
                AppsEvent::Closed => {}
            }
        });
        self.show_dialog(Content::Apps(view), events, window, cx);
    }

    /// Makes an app the usual one, and goes back to the properties, which show it.
    fn make_usual(
        &self,
        app: App,
        files: NonEmpty<AbsPath>,
        back: Back,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let title = format!("{} did not become the usual app", app.title);
        let service = self.apps.clone();
        let about = files.clone();
        let made = cx.background_spawn(async move { make_usual(&*service, &app, &about) });
        cx.spawn_in(window, async move |shell, cx| {
            let made = made.await;
            // Fails when the window has closed.
            let _ = shell.update_in(cx, |shell, window, cx| {
                if let Err(error) = made {
                    shell.transfers.update(cx, |model, cx| {
                        model.report(title, format!("{error}."), cx);
                    });
                }
                match back {
                    Back::ToTheDialog => {
                        shell.show_properties(files, PropertyPage::General, window, cx);
                    }
                    Back::ToTheFiles => {
                        for files in shell.all_files() {
                            files.update(cx, |files, cx| files.refresh_asides(window, cx));
                        }
                    }
                }
            });
        })
        .detach();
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
