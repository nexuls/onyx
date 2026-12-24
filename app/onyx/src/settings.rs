//! [`SettingsView`]: the settings of all slices in one dialog.
//!
//! Slices do not know each other, so the place where their settings meet is
//! here. Every change acts at once and is remembered, so there is nothing to
//! confirm: closing the dialog is all that is left to do.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, EventEmitter, FocusHandle, Subscription, Window};
use onyx_appearance_ui::AppearanceModel;
use onyx_ui::ShortcutGroup;

use crate::files::Files;
use crate::memory::Memory;

mod actions;
mod files_page;
mod navigation;
mod page;
mod render;
mod shortcuts_page;

pub(crate) use self::actions::{OpenSettings, ShowShortcuts, init};
pub(crate) use self::page::Page;

/// What the dialog cannot do on its own.
#[derive(Clone, Copy, Debug)]
pub(crate) enum SettingsEvent {
    /// The user is done.
    Closed,
    /// The sidebar should open, or close.
    SidebarToggled,
}

/// The dialog, as long as it is open.
pub(crate) struct SettingsView {
    appearance: Entity<AppearanceModel>,
    files: Entity<Files>,
    memory: Entity<Memory>,
    /// The page the user chose. While they search, another may be on screen; see
    /// [`Self::page`].
    chosen: Page,
    search: Entity<InputState>,
    shortcuts: Vec<ShortcutGroup>,
    focus: FocusHandle,
    navigation: FocusHandle,
    _subscriptions: [Subscription; 4],
}

impl EventEmitter<SettingsEvent> for SettingsView {}

impl SettingsView {
    pub(crate) fn new(
        page: Page,
        appearance: Entity<AppearanceModel>,
        files: Entity<Files>,
        memory: Entity<Memory>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // Themes may have been installed since the last time.
        appearance.update(cx, AppearanceModel::list);
        let search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Search")
                .clean_on_escape()
        });
        let on_search = cx.subscribe_in(&search, window, |view, _, event, window, cx| {
            match event {
                InputEvent::Change => cx.notify(),
                // On to the results.
                InputEvent::PressEnter { .. } => window.focus(&view.navigation, cx),
                InputEvent::Focus | InputEvent::Blur => {}
            }
        });
        Self {
            _subscriptions: [
                on_search,
                cx.observe(&appearance, |_, _, cx| cx.notify()),
                cx.observe(&files, |_, _, cx| cx.notify()),
                cx.observe(&memory, |_, _, cx| cx.notify()),
            ],
            appearance,
            files,
            memory,
            chosen: page,
            search,
            shortcuts: actions::all_shortcuts(),
            focus: cx.focus_handle(),
            navigation: cx.focus_handle(),
        }
    }

    /// The page to open next time.
    pub(crate) const fn chosen(&self) -> Page {
        self.chosen
    }

    /// Takes the keys back, for when whatever had them is gone.
    pub(crate) fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    /// Typing finds a setting right away.
    pub(crate) fn focus_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |search, cx| search.focus(window, cx));
    }

    /// Goes to a page, whatever was searched for.
    pub(crate) fn show(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.chosen = page;
        self.search
            .update(cx, |search, cx| search.set_value("", window, cx));
        cx.notify();
    }
}

#[cfg(test)]
mod tests;
