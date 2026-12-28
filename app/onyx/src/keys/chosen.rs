//! The keys that the user has chosen, in place of the usual ones.
//!
//! The usual keys are noted once, after everybody has bound theirs. After each change all of
//! them are bound again, except for commands with keys of their own. Those get them in the
//! same places of the interface.

use std::collections::HashSet;

use gpui_kit::{App, Global, KeyBinding, Keystroke, OperatingSystem};
use onyx_settings::KeyChoices;

use super::nesting::meet;

/// The keys as Onyx and the Kit bind them.
struct Usual(Vec<KeyBinding>);

impl Global for Usual {}

/// Why a key cannot be given to a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Problem {
    /// It writes a letter, and the command works everywhere, also in text fields.
    Types,
}

pub(super) fn note_usual(cx: &mut App) {
    let usual = cx.key_bindings().borrow().bindings().cloned().collect();
    cx.set_global(Usual(usual));
}

/// Binds the usual keys, except where the user has others.
pub(crate) fn choose(choices: &KeyChoices, cx: &mut App) {
    let usual = cx.global::<Usual>().0.clone();
    let mut done = HashSet::new();
    let mut all = Vec::with_capacity(usual.len());
    for binding in usual {
        let command = binding.action().name();
        let Some(keys) = choices.get(command) else {
            all.push(binding);
            continue;
        };
        let place = binding.predicate();
        if !done.insert((command, place.as_ref().map(ToString::to_string))) {
            continue;
        }
        for key in keys {
            let action = binding.action().boxed_clone();
            match KeyBinding::load(key, action, place.clone(), false, None, cx) {
                Ok(binding) => all.push(binding),
                Err(error) => log::warn!("{command} cannot have the key {key:?}: {error}"),
            }
        }
    }
    cx.clear_key_bindings();
    cx.bind_keys(all);
}

/// The keys of a command as long as nobody chooses others.
pub(crate) fn usual_keys(command: &str, cx: &App) -> Vec<String> {
    let usual = cx.global::<Usual>().0.iter();
    keys_of(command, usual)
}

fn keys_of<'a>(command: &str, bindings: impl Iterator<Item = &'a KeyBinding>) -> Vec<String> {
    let mut keys = Vec::new();
    for binding in bindings.filter(|binding| binding.action().name() == command) {
        let strokes = binding.keystrokes().iter();
        let strokes: Vec<_> = strokes.map(|key| written(key.inner())).collect();
        let key = strokes.join(" ");
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys
}

/// Decides whether the key with the logo is called `cmd`, `win` or `super`.
const SYSTEM: OperatingSystem = if cfg!(target_os = "macos") {
    OperatingSystem::Mac
} else if cfg!(target_os = "windows") {
    OperatingSystem::Windows
} else {
    OperatingSystem::Linux
};

/// How a key is written in the settings.
pub(crate) fn written(key: &Keystroke) -> String {
    key.unparse(SYSTEM)
}

/// Whether a command may have this key.
pub(crate) fn check(command: &str, key: &Keystroke, cx: &App) -> Result<(), Problem> {
    let held = &key.modifiers;
    let types = !(held.control || held.alt || held.platform || held.function)
        && (key.key.chars().count() == 1 || key.key == "space");
    let mut usual = cx.global::<Usual>().0.iter();
    let is_everywhere =
        usual.any(|binding| binding.action().name() == command && binding.predicate().is_none());
    if types && is_everywhere {
        Err(Problem::Types)
    } else {
        Ok(())
    }
}

/// Other commands that have this key now, where it would get in their way.
pub(crate) fn commands_with(command: &str, key: &str, cx: &App) -> Vec<&'static str> {
    let bindings = cx.key_bindings();
    let bindings = bindings.borrow();
    let own: Vec<_> = {
        let usual = cx.global::<Usual>().0.iter();
        let own = usual.filter(|binding| binding.action().name() == command);
        own.map(KeyBinding::predicate).collect()
    };
    let mut others = Vec::new();
    for binding in bindings.bindings() {
        let name = binding.action().name();
        let is_free = name == command || name.ends_with("NoAction") || others.contains(&name);
        let strokes = binding.keystrokes();
        if is_free || strokes.len() != 1 || written(strokes[0].inner()) != key {
            continue;
        }
        let place = binding.predicate();
        if own.iter().any(|own| meet(own.as_deref(), place.as_deref())) {
            others.push(name);
        }
    }
    others
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;
    use onyx_workbench_ui::{NewTab, ReopenTab};

    use super::*;

    #[gpui_kit::test]
    fn commands_get_other_keys_and_their_own_again(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::keys::init(cx);
            let command = gpui_kit::Action::name(&NewTab);
            let now = |cx: &App| {
                let bindings = cx.key_bindings();
                let bindings = bindings.borrow();
                (
                    keys_of(command, bindings.bindings()),
                    bindings.bindings().len(),
                )
            };
            let before = now(cx);
            assert_eq!(before.0, usual_keys(command, cx));
            let mut choices = KeyChoices::default();
            choices.set(command, vec!["f12".into(), "nonsense-key-".into()]);
            choose(&choices, cx);
            assert_eq!(now(cx).0, ["f12"]);
            // The key it had is free now.
            let other = gpui_kit::Action::name(&ReopenTab);
            assert!(!commands_with(other, &before.0[0], cx).contains(&command));
            assert_eq!(commands_with(other, "f12", cx), [command]);
            choices.reset(command);
            choose(&choices, cx);
            assert_eq!(now(cx), before);
        });
    }

    #[gpui_kit::test]
    fn a_key_of_what_lies_around_is_taken_as_well(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::keys::init(cx);
            let rename = gpui_kit::Action::name(&onyx_browse_ui::Rename);
            let refresh = gpui_kit::Action::name(&onyx_browse_ui::Refresh);
            assert_eq!(commands_with(rename, "f5", cx), [refresh]);
            assert_eq!(commands_with(refresh, "f2", cx), [rename]);
        });
    }

    #[gpui_kit::test]
    fn letters_stay_for_typing(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::keys::init(cx);
            let command = gpui_kit::Action::name(&NewTab);
            let check = |key: &'static str| check(command, &Keystroke::parse(key).unwrap(), cx);
            assert_eq!(check("t"), Err(Problem::Types));
            assert_eq!(check("shift-t"), Err(Problem::Types));
            assert!(check("ctrl-t").is_ok() && check("f7").is_ok());
        });
    }
}
