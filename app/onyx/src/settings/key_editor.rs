//! [`KeyEditor`]: changes the keys of one line in the list of shortcuts.
//!
//! While it listens, every key goes to it and does nothing else. A key that another command
//! has where both work is not taken away without a word.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, Context, Keystroke, Pixels, ScrollHandle, SharedString, Subscription, Window,
    canvas, point, px,
};
use onyx_settings::KeyChoices;
use onyx_ui::{ActiveSettings as _, change_settings};

use super::SettingsView;
use super::setting::Reset;
use crate::keys;

pub(super) struct KeyEditor {
    pub(super) line: Line,
    pub(super) state: State,
    /// It was brought into sight as it is now. After that the user decides where the page is.
    pub(super) seen: Rc<Cell<bool>>,
}

/// One line of the list. Its title alone is not enough: files and branches are both renamed.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Line {
    pub(super) group: &'static str,
    pub(super) title: &'static str,
}

impl Line {
    pub(super) fn id(self) -> SharedString {
        format!("{}: {}", self.group, self.title).into()
    }
}

pub(super) enum State {
    Idle,
    /// The next key is for this command.
    Listening {
        command: &'static str,
        _keys: Subscription,
    },
    /// This key writes text, and would no longer do so.
    Refused {
        command: &'static str,
        key: String,
    },
    /// Others have this key.
    Taken {
        command: &'static str,
        key: String,
        others: Vec<&'static str>,
    },
}

impl SettingsView {
    /// Shows the keys of a line to change them, or puts them away.
    pub(super) fn edit_line(&mut self, line: Line, cx: &mut Context<Self>) {
        let is_open = self.editor.as_ref().is_some_and(|it| it.line == line);
        self.editor = (!is_open).then_some(KeyEditor {
            line,
            state: State::Idle,
            seen: Rc::default(),
        });
        cx.notify();
    }

    fn turn(&mut self, state: State, cx: &mut Context<Self>) {
        if let Some(editor) = &mut self.editor {
            editor.state = state;
            // A question or an answer below the keys has to be seen as well.
            editor.seen.set(false);
        }
        cx.notify();
    }

    pub(super) fn listen(&mut self, command: &'static str, cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        let keys = cx.intercept_keystrokes(move |event, _, cx| {
            cx.stop_propagation();
            // The interceptors are in use at this moment, and one of them is about to go.
            let (this, pressed) = (this.clone(), event.keystroke.clone());
            cx.defer(move |cx| {
                let _ = this.update(cx, |view, cx| view.hear(command, &pressed, cx));
            });
        });
        let state = State::Listening {
            command,
            _keys: keys,
        };
        self.turn(state, cx);
    }

    fn hear(&mut self, command: &'static str, pressed: &Keystroke, cx: &mut Context<Self>) {
        if pressed.key == "escape" && !pressed.modifiers.modified() {
            return self.turn(State::Idle, cx);
        }
        let key = keys::written(pressed);
        if keys::check(command, pressed, cx).is_err() {
            return self.turn(State::Refused { command, key }, cx);
        }
        let others = keys::commands_with(command, &key, cx);
        if others.is_empty() {
            Self::add_key(command, key, cx);
            self.turn(State::Idle, cx);
        } else {
            let state = State::Taken {
                command,
                key,
                others,
            };
            self.turn(state, cx);
        }
    }

    /// Gives the key to the command that wanted it, and to no other.
    pub(super) fn take_key(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.editor else {
            return;
        };
        let state = std::mem::replace(&mut editor.state, State::Idle);
        if let State::Taken {
            command,
            key,
            others,
        } = state
        {
            for other in others {
                Self::drop_key(other, &key, cx);
            }
            Self::add_key(command, key, cx);
        }
        cx.notify();
    }

    pub(super) fn stop_listening(&mut self, cx: &mut Context<Self>) {
        self.turn(State::Idle, cx);
    }

    fn add_key(command: &'static str, key: String, cx: &mut Context<Self>) {
        let mut keys = keys_now(command, cx);
        if !keys.contains(&key) {
            keys.push(key);
        }
        set_keys(command, keys, cx);
    }

    pub(super) fn drop_key(command: &'static str, key: &str, cx: &mut Context<Self>) {
        let mut keys = keys_now(command, cx);
        keys.retain(|other| other != key);
        set_keys(command, keys, cx);
    }

    /// What gives every command its usual keys, if some have others.
    pub(super) fn shortcut_resets(cx: &Context<Self>) -> Vec<Reset> {
        if cx.settings::<KeyChoices>().is_empty() {
            return Vec::new();
        }
        vec![std::rc::Rc::new(|_, cx| {
            change_settings(cx, |choices| *choices = KeyChoices::default());
        })]
    }

    /// What a command is called in the list.
    pub(super) fn called(&self, command: &str) -> SharedString {
        let mut lines = self.shortcuts.iter().flat_map(|group| &group.shortcuts);
        let only = lines.find(|line| {
            let mut commands = line.commands();
            commands.next() == Some(command) && commands.next().is_none()
        });
        only.map_or_else(|| in_words(command).into(), |line| line.title.into())
    }
}

/// Lies behind an editor that has just opened, and scrolls the page until all of it is in
/// sight. Its height is known only once it was laid out.
pub(super) fn bring_into_sight(
    seen: &Rc<Cell<bool>>,
    scroll: &ScrollHandle,
) -> impl IntoElement + use<> {
    let (seen, scroll) = (Rc::clone(seen), scroll.clone());
    let measure = move |bounds: Bounds<Pixels>, window: &mut Window, _: &mut App| {
        let below = bounds.bottom() - scroll.bounds().bottom();
        if !seen.replace(true) && below > px(0.0) {
            let offset = scroll.offset();
            scroll.set_offset(point(offset.x, offset.y - below));
            window.refresh();
        }
    };
    canvas(measure, |_, (), _, _| {}).absolute().size_full()
}

/// The keys of a command, chosen or usual.
pub(super) fn keys_now(command: &str, cx: &App) -> Vec<String> {
    let choices = cx.settings::<KeyChoices>();
    let chosen = choices.get(command).map(<[String]>::to_vec);
    chosen.unwrap_or_else(|| keys::usual_keys(command, cx))
}

fn set_keys(command: &str, keys: Vec<String>, cx: &mut Context<SettingsView>) {
    let is_usual = keys::usual_keys(command, cx) == keys;
    change_settings(cx, |choices: &mut KeyChoices| {
        if is_usual {
            choices.reset(command);
        } else {
            choices.set(command, keys);
        }
    });
}

/// `tabs::MoveTabBack` as "Move tab back".
fn in_words(command: &str) -> String {
    let name = command.rsplit("::").next().unwrap_or(command);
    let mut words = String::new();
    for letter in name.chars() {
        if letter.is_uppercase() && !words.is_empty() {
            words.push(' ');
            words.extend(letter.to_lowercase());
        } else {
            words.push(letter);
        }
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_has_a_name_that_people_can_read() {
        assert_eq!(in_words("tabs::MoveTabBack"), "Move tab back");
        assert_eq!(in_words("Undo"), "Undo");
    }
}
