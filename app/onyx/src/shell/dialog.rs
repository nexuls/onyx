//! The settings, the trash, properties, the choice of an app or a question, on a card over the dimmed window.
//!
//! The window stays visible behind it, so a theme can be judged by what it does
//! to real files, and a file that is put back can be seen to arrive.

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Entity, MouseButton, Pixels, Subscription, Window, div, px};
use onyx_apps_ui::AppsView;
use onyx_archive_ui::{AskView, CompressView};
use onyx_preview_ui::ViewerView;
use onyx_properties_ui::PropertiesView;
use onyx_transfer::Request;
use onyx_trash_ui::{TrashEvent, TrashView};
use onyx_ui::tokens::{motion, radius, space};
use onyx_ui::{ActiveStrata as _, Glide, ToHsla as _};

use super::Shell;
use crate::closing::ClosingView;
use crate::doubt::DoubtView;
use crate::reader::Reader;
use crate::settings::{Owners, Page, SettingsEvent, SettingsView};
use crate::trust::TrustView;
use crate::unlock::UnlockView;

/// What lies over the files, or is on its way out.
pub(super) struct Dialog {
    content: Content,
    leaving: bool,
    strength: Glide<f32>,
    _events: Subscription,
}

pub(super) enum Content {
    Settings(Entity<SettingsView>),
    Trash(Entity<TrashView>),
    Apps(Entity<AppsView>),
    Properties(Entity<PropertiesView>),
    /// With what shows the file on it.
    QuickPreview(Entity<ViewerView>, Entity<Reader>),
    Closing(Entity<ClosingView>),
    Trust(Entity<TrustView>),
    Doubt(Entity<DoubtView>),
    Unlock(Entity<UnlockView>),
    Archive(Entity<AskView>),
    Compress(Entity<CompressView>),
}

impl Content {
    fn focus(&self, window: &mut Window, cx: &mut Context<Shell>) {
        match self {
            Self::Settings(view) => view.update(cx, |view, cx| view.focus(window, cx)),
            Self::Trash(view) => view.update(cx, |view, cx| view.focus(window, cx)),
            Self::Apps(view) => view.update(cx, |view, cx| view.focus(window, cx)),
            Self::Properties(view) => view.update(cx, |view, cx| view.focus(window, cx)),
            Self::QuickPreview(view, reader) => match reader.read(cx).film().cloned() {
                Some(film) => film.update(cx, |film, cx| film.focus(window, cx)),
                None => view.update(cx, |view, cx| view.focus(window, cx)),
            },
            Self::Closing(view) => view.update(cx, |view, cx| view.focus(window, cx)),
            Self::Trust(view) => view.update(cx, |view, cx| view.focus(window, cx)),
            Self::Doubt(view) => view.update(cx, |view, cx| view.focus(window, cx)),
            Self::Unlock(view) => view.update(cx, |view, cx| view.focus(window, cx)),
            Self::Archive(view) => view.update(cx, |view, cx| view.focus(window, cx)),
            Self::Compress(view) => view.update(cx, |view, cx| view.focus(window, cx)),
        }
    }

    fn element(&self) -> AnyElement {
        match self {
            Self::Settings(view) => view.clone().into_any_element(),
            Self::Trash(view) => view.clone().into_any_element(),
            Self::Apps(view) => view.clone().into_any_element(),
            Self::Properties(view) => view.clone().into_any_element(),
            Self::QuickPreview(view, _) => view.clone().into_any_element(),
            Self::Closing(view) => view.clone().into_any_element(),
            Self::Trust(view) => view.clone().into_any_element(),
            Self::Doubt(view) => view.clone().into_any_element(),
            Self::Unlock(view) => view.clone().into_any_element(),
            Self::Archive(view) => view.clone().into_any_element(),
            Self::Compress(view) => view.clone().into_any_element(),
        }
    }

    /// How large the card is if the window has the room. Without a height it is as
    /// tall as its content.
    const fn size(&self) -> (Pixels, Option<Pixels>) {
        match self {
            Self::Settings(_) => (px(1120.0), Some(px(780.0))),
            Self::Trash(_) => (px(800.0), Some(px(640.0))),
            Self::Apps(_) => (px(440.0), Some(px(520.0))),
            Self::Properties(_) => (px(480.0), Some(px(540.0))),
            // Nearly all of the window, unless that is very large.
            Self::QuickPreview(..) => (px(1400.0), Some(px(1000.0))),
            Self::Closing(_) | Self::Trust(_) | Self::Doubt(_) | Self::Compress(_) => {
                (px(480.0), None)
            }
            Self::Unlock(_) | Self::Archive(_) => (px(400.0), None),
        }
    }
}

impl Shell {
    pub(super) fn toggle_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.content(), Some(Content::Settings(_))) {
            self.close_dialog(window, cx);
        } else {
            self.open_settings(None, window, cx);
        }
    }

    /// Opens the settings at a page, or where they were left.
    pub(super) fn open_settings(
        &mut self,
        page: Option<Page>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.questions.read(cx).asks() {
            return;
        }
        if let Some(Content::Settings(view)) = self.content() {
            view.clone().update(cx, |view, cx| {
                if let Some(page) = page {
                    view.show(page, window, cx);
                }
                view.focus_search(window, cx);
            });
            return;
        }
        let page = page.unwrap_or(self.settings_page);
        let view = cx.new(|cx| {
            let owners = Owners {
                appearance: self.appearance.clone(),
                files: self.explorer.clone(),
                memory: self.memory.clone(),
                apps: self.apps.clone(),
                repositories: self.repositories.clone(),
                updates: self.updates.model.clone(),
            };
            SettingsView::new(page, owners, window, cx)
        });
        view.update(cx, |view, cx| view.focus_search(window, cx));
        let events = cx.subscribe_in(&view, window, |shell, _, event, window, cx| match event {
            SettingsEvent::Closed => shell.close_dialog(window, cx),
            SettingsEvent::SidebarToggled => shell.toggle_sidebar(cx),
        });
        self.show_dialog(Content::Settings(view), events, window, cx);
    }

    pub(super) fn open_trash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.questions.read(cx).asks() {
            return;
        }
        if matches!(self.content(), Some(Content::Trash(_))) {
            return;
        }
        let view = cx.new(|cx| TrashView::new(&self.trash, self.home.clone(), cx));
        view.update(cx, |view, cx| view.focus(window, cx));
        let events = cx.subscribe_in(&view, window, |shell, _, event, window, cx| match event {
            TrashEvent::Closed => shell.close_dialog(window, cx),
            TrashEvent::RestoreWanted(items) => {
                let request = Request::Restore(items.clone());
                shell
                    .transfers
                    .update(cx, |model, cx| model.run(request, cx));
            }
            TrashEvent::EraseWanted(items) => {
                let items = items.clone();
                shell
                    .transfers
                    .update(cx, |model, cx| model.erase(items, cx));
            }
        });
        self.show_dialog(Content::Trash(view), events, window, cx);
    }

    /// In place of the one that is open, if there is one.
    pub(super) fn show_dialog(
        &mut self,
        content: Content,
        events: Subscription,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.leave_stage(window, cx);
        self.note_settings_page(cx);
        self.keep_text_of_card(window, cx);
        self.dialog = Some(Dialog {
            content,
            leaving: false,
            strength: Glide::from(0.0, window, cx),
            _events: events,
        });
        cx.notify();
    }

    /// What covers the files. One that fades out no longer does.
    pub(super) fn content(&self) -> Option<&Content> {
        let dialog = self.dialog.as_ref().filter(|dialog| !dialog.leaving);
        dialog.map(|dialog| &dialog.content)
    }

    /// The trash must look again after files were thrown away.
    pub(super) fn refresh_trash(&self, cx: &Context<Self>) {
        if let Some(Content::Trash(view)) = self.content() {
            view.read(cx).refresh();
        }
    }

    fn note_settings_page(&mut self, cx: &Context<Self>) {
        if let Some(Content::Settings(view)) = self.content() {
            self.settings_page = view.read(cx).chosen();
        }
    }

    /// Gives the keys to the dialog, if there is one.
    pub(super) fn focus_dialog(&self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let content = self.content();
        if let Some(content) = content {
            content.focus(window, cx);
        }
        content.is_some()
    }

    pub(super) fn has_dialog(&self) -> bool {
        self.content().is_some()
    }

    pub(super) fn close_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_stage(window, cx);
        if self.has_dialog() {
            self.note_settings_page(cx);
            self.keep_text_of_card(window, cx);
            if let Some(dialog) = &mut self.dialog {
                dialog.leaving = true;
            }
            self.files.update(cx, |files, cx| files.focus(window, cx));
            cx.notify();
        }
    }

    pub(super) fn dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let dialog = self.dialog.as_ref()?;
        let leaving = dialog.leaving;
        let target = if leaving { 0.0 } else { 1.0 };
        let strength = dialog.strength.to(target, motion::normal(), window, cx);
        if leaving && strength <= 0.0 {
            self.dialog = None;
            self.after_dialog(window, cx);
            return None;
        }
        let palette = cx.strata().palette();
        let (width, height) = dialog.content.size();
        let card = div()
            .relative()
            // Comes up a little while it appears.
            .top(px(12.0) * (1.0 - strength))
            .w_full()
            .max_w(width)
            .when_some(height, |card, height| card.h_full().max_h(height))
            .overflow_hidden()
            .rounded(radius::CARD)
            .border_1()
            .border_color(palette.hairline.hsla())
            .bg(palette.sheet.hsla())
            .shadow_lg()
            // Only a press beside the card closes it.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(dialog.content.element());
        let shade = div()
            .id("shade")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .p(space::LARGE)
            .bg(gpui_kit::black().opacity(0.4))
            .opacity(strength)
            .when(!leaving, |shade| {
                shade.occlude().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|shell, _, window, cx| shell.close_dialog(window, cx)),
                )
            })
            .child(card);
        Some(shade)
    }
}
