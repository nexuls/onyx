//! [`SettingsView`]: the settings of all slices in one dialog.
//!
//! Slices do not know each other, so the place where their settings meet is
//! here. Every change acts at once and is remembered, so there is nothing to
//! confirm: closing the dialog is all that is left to do.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Entity, EventEmitter, FocusHandle, SharedString, Subscription, Task, WeakEntity,
    Window,
};
use onyx_appearance_ui::AppearanceModel;
use onyx_git_ui::Repositories;
use onyx_ui::ShortcutGroup;
use onyx_updates_ui::UpdateModel;
use onyx_web_ui::WebModel;

use crate::files::Files;
use crate::memory::Memory;
use crate::own_app::OwnApp;

mod accent;
mod actions;
mod asking;
mod choices;
mod font_lists;
mod inputs;
mod key_editor;
mod navigation;
mod page;
mod pages;
mod render;
mod roles;
mod setting;
mod shelves;
mod shortcuts_page;
mod signals;

pub(crate) use self::actions::{OpenSettings, ShowShortcuts, init};
use self::font_lists::FontLists;
use self::inputs::Inputs;
use self::key_editor::KeyEditor;
pub(crate) use self::page::Page;
use self::roles::Roles;

/// What the dialog cannot do on its own.
#[derive(Clone, Copy, Debug)]
pub(crate) enum SettingsEvent {
    /// The user is done.
    Closed,
    /// The sidebar should open, or close.
    SidebarToggled,
}

/// Whose settings these are, where more than the value itself has to change.
pub(crate) struct Owners {
    pub(crate) appearance: Entity<AppearanceModel>,
    pub(crate) files: Entity<Files>,
    pub(crate) memory: Entity<Memory>,
    pub(crate) apps: OwnApp,
    pub(crate) repositories: Entity<Repositories>,
    pub(crate) updates: Entity<UpdateModel>,
}

/// What came of something that took a moment.
enum Said {
    Done(SharedString),
    Problem(SharedString),
}

/// The dialog, as long as it is open.
pub(crate) struct SettingsView {
    this: WeakEntity<Self>,
    appearance: Entity<AppearanceModel>,
    files: Entity<Files>,
    memory: Entity<Memory>,
    apps: OwnApp,
    repositories: Entity<Repositories>,
    updates: Entity<UpdateModel>,
    web: Entity<WebModel>,
    /// The page the user chose. While they search, another may be on screen; see
    /// [`Self::page`].
    chosen: Page,
    search: Entity<InputState>,
    inputs: Inputs,
    fonts: FontLists,
    shortcuts: Vec<ShortcutGroup>,
    /// The line of the shortcuts that is being changed.
    editor: Option<KeyEditor>,
    /// The user has pressed the button that resets everything once.
    is_sure: bool,
    /// The same for the button that deletes what websites have stored.
    clears_web: bool,
    said: Option<Said>,
    /// `None` until the desktop was asked, or if it cannot be.
    roles: Option<Roles>,
    waiting: Task<()>,
    focus: FocusHandle,
    navigation: FocusHandle,
    _subscriptions: [Subscription; 7],
}

impl EventEmitter<SettingsEvent> for SettingsView {}

impl SettingsView {
    pub(crate) fn new(
        page: Page,
        owners: Owners,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let Owners {
            appearance,
            files,
            memory,
            apps,
            repositories,
            updates,
        } = owners;
        // Themes may have been installed since the last time.
        appearance.update(cx, AppearanceModel::list);
        // The same for browsers.
        let web = WebModel::shared(cx);
        web.update(cx, WebModel::look);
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
        let view = Self {
            _subscriptions: [
                on_search,
                cx.observe(&appearance, |_, _, cx| cx.notify()),
                cx.observe(&files, |_, _, cx| cx.notify()),
                cx.observe(&memory, |_, _, cx| cx.notify()),
                cx.observe(&repositories, |_, _, cx| cx.notify()),
                cx.observe(&updates, |_, _, cx| cx.notify()),
                cx.observe(&web, |_, _, cx| cx.notify()),
            ],
            this: cx.weak_entity(),
            inputs: Inputs::new(&appearance, window, cx),
            fonts: FontLists::new(&appearance, window, cx),
            appearance,
            files,
            memory,
            apps,
            repositories,
            updates,
            web,
            chosen: page,
            search,
            shortcuts: actions::all_shortcuts(),
            editor: None,
            is_sure: false,
            clears_web: false,
            said: None,
            roles: None,
            waiting: Task::ready(()),
            focus: cx.focus_handle(),
            navigation: cx.focus_handle(),
        };
        view.look_at_roles(cx);
        view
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
        self.search
            .update(cx, |search, cx| search.set_value("", window, cx));
        self.choose(page, cx);
    }

    /// Goes to a page of those that were found.
    fn choose(&mut self, page: Page, cx: &mut Context<Self>) {
        self.chosen = page;
        // What was asked or said belongs to the page before.
        (self.editor, self.said) = (None, None);
        (self.is_sure, self.clears_web) = (false, false);
        cx.notify();
    }
}

#[cfg(test)]
mod tests;
