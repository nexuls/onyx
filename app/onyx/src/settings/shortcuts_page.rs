//! The page with every key and what it does.
//!
//! The keys come from the bindings in use, so the page is always right. A line opens to give
//! its commands other keys.

use gpui_kit::assets::IconName;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, ScrollHandle, SharedString, div};
use onyx_settings::KeyChoices;
use onyx_ui::components::{KeyCaps, Room, SettingsGroup, SettingsRow, icon_button, word_button};
use onyx_ui::tokens::{radius, space, text};
use onyx_ui::{
    ActiveSettings as _, ActiveStrata as _, Shortcut, ShortcutGroup, ToHsla as _, change_settings,
};

use super::key_editor::{KeyEditor, Line, State, bring_into_sight, keys_now};
use super::{Page, SettingsView};

impl SettingsView {
    /// Leaves only what is searched for, unless the search is for the page.
    pub(super) fn shortcuts_page(&self, scroll: &ScrollHandle, cx: &Context<Self>) -> Div {
        let query = self.query(cx);
        let whole = Page::Shortcuts.is_about(&query);
        let groups = self.shortcuts.iter().filter_map(|group| {
            let whole = whole || group.title.to_lowercase().contains(&query);
            let shortcuts = group.shortcuts.iter();
            let rows: Vec<_> = shortcuts
                .filter(|shortcut| whole || shortcut.is_about(&query, cx))
                .map(|shortcut| self.shortcut(group.title, shortcut, scroll, cx))
                .collect();
            let ShortcutGroup { title, .. } = group;
            (!rows.is_empty()).then(|| SettingsGroup::new(*title).children(rows))
        });
        div()
            .flex()
            .flex_col()
            .gap(space::LARGE)
            .children(groups.collect::<Vec<_>>())
    }

    fn shortcut(
        &self,
        group: &'static str,
        shortcut: &Shortcut,
        scroll: &ScrollHandle,
        cx: &Context<Self>,
    ) -> AnyElement {
        let muted = cx.strata().palette().muted.hsla();
        let mut keys = shortcut.keys(cx).into_iter();
        let row = SettingsRow::new(shortcut.title).children(keys.next());
        if shortcut.is_row() {
            return row
                .child(div().text_size(text::SMALL).text_color(muted).child("to"))
                .children(keys)
                .into_any_element();
        }
        let (title, commands) = (shortcut.title, shortcut.commands().collect::<Vec<_>>());
        let row = row.children(keys);
        // Some lines are about no command, and have no keys to change.
        if commands.is_empty() {
            return row.into_any_element();
        }
        let line = Line { group, title };
        let name = SharedString::from(format!("Change the keys of “{title}”"));
        let change = icon_button(name.clone(), IconName::Pencil, Room::Row)
            .tooltip(name)
            .on_click(cx.listener(move |view, _, _, cx| view.edit_line(line, cx)));
        let editor = self.editor.as_ref().filter(|editor| editor.line == line);
        let editor = editor.map(|editor| self.key_editor(editor, &commands, scroll, cx));
        div()
            .id(line.id())
            .child(row.child(change))
            .children(editor)
            .into_any_element()
    }

    fn key_editor(
        &self,
        editor: &KeyEditor,
        commands: &[&'static str],
        scroll: &ScrollHandle,
        cx: &Context<Self>,
    ) -> Div {
        let state = &editor.state;
        let palette = cx.strata().palette();
        let commands = commands.iter().map(|command| {
            div()
                .flex()
                .flex_col()
                .gap(space::SMALL)
                .child(self.command(state, command, cx))
                .children(self.trouble(state, command, cx))
        });
        let card = div()
            .p(space::MEDIUM)
            .flex()
            .flex_col()
            .gap(space::MEDIUM)
            .rounded(radius::CONTROL)
            .bg(palette.raised.hsla())
            .children(commands.collect::<Vec<_>>());
        div()
            .relative()
            .pb(space::SMALL)
            .child(bring_into_sight(&editor.seen, scroll))
            .child(card)
    }

    /// The keys of one command, each with a way to take it away.
    fn command(&self, state: &State, command: &'static str, cx: &Context<Self>) -> Div {
        let is_changed = cx.settings::<KeyChoices>().get(command).is_some();
        let listens = matches!(state, State::Listening { command: it, .. } if *it == command);
        let keys = keys_now(command, cx).into_iter().map(|key| {
            let caps = KeyCaps::written(&key);
            let name = SharedString::from(format!("Remove {}", caps.text()));
            let remove = icon_button(name.clone(), IconName::X, Room::Row)
                .tooltip(name)
                .on_click(cx.listener(move |_, _, _, cx| Self::drop_key(command, &key, cx)));
            div().flex().items_center().child(caps).child(remove)
        });
        let keys: Vec<_> = keys.collect();
        let add = if listens {
            word_button(command, "Press the keys… (Esc stops)", Room::Row)
                .on_click(cx.listener(|view, _, _, cx| view.stop_listening(cx)))
        } else {
            word_button(command, "Add a key", Room::Row)
                .on_click(cx.listener(move |view, _, _, cx| view.listen(command, cx)))
        };
        let usual = is_changed.then(|| {
            let id = SharedString::from(format!("usual {command}"));
            word_button(id, "Usual keys", Room::Row).on_click(cx.listener(move |_, _, _, cx| {
                change_settings(cx, |choices: &mut KeyChoices| choices.reset(command));
                cx.notify();
            }))
        });
        let name = div().text_sm().child(self.called(command));
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(space::SMALL)
            .child(name.flex_1().min_w_0())
            .children(keys)
            .child(add)
            .children(usual)
    }

    /// Why a key was not given to the command.
    fn trouble(&self, state: &State, command: &str, cx: &Context<Self>) -> Option<Div> {
        let line = div().flex().flex_wrap().items_center().gap(space::SMALL);
        let line = line.text_sm();
        let danger = cx.strata().palette().danger.hsla();
        match state {
            State::Refused { command: it, key } if *it == command => {
                let key = KeyCaps::written(key).text();
                let text = format!("{key} is needed for typing. Hold Ctrl or Alt as well.");
                Some(line.text_color(danger).child(SharedString::from(text)))
            }
            State::Taken {
                command: it,
                key,
                others,
            } if *it == command => {
                let others: Vec<_> = others
                    .iter()
                    .map(|other| format!("“{}”", self.called(other)))
                    .collect();
                let key = KeyCaps::written(key).text();
                let text = format!("{key} belongs to {}.", others.join(" and "));
                let take = word_button("take-key", "Take it", Room::Row)
                    .on_click(cx.listener(|view, _, _, cx| view.take_key(cx)));
                let stay = word_button("leave-key", "Cancel", Room::Row)
                    .on_click(cx.listener(|view, _, _, cx| view.stop_listening(cx)));
                Some(line.child(SharedString::from(text)).child(take).child(stay))
            }
            State::Idle | State::Listening { .. } | State::Refused { .. } | State::Taken { .. } => {
                None
            }
        }
    }
}
