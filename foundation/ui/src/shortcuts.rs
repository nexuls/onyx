//! [`Shortcut`]: what the list of keyboard shortcuts says about a command.
//!
//! Each slice describes its own commands. The keys are not written down again
//! but asked from the key bindings in use, so the list cannot become wrong.

use gpui_kit::{Action, App, SharedString};

use crate::components::KeyCaps;

/// Commands that belong together.
#[derive(Debug)]
pub struct ShortcutGroup {
    /// The heading.
    pub title: &'static str,
    /// In the order to show.
    pub shortcuts: Vec<Shortcut>,
}

/// One line of the list.
#[derive(Debug)]
pub struct Shortcut {
    /// What it does.
    pub title: &'static str,
    keys: Keys,
}

#[derive(Debug)]
enum Keys {
    /// Every key of these commands.
    Of(Vec<Box<dyn Action>>),
    /// A row of keys, of which only the ends are shown.
    Through([Box<dyn Action>; 2]),
    /// Something that is no command.
    Words(&'static str),
}

impl Shortcut {
    /// The keys of a command.
    pub fn new(title: &'static str, action: impl Action) -> Self {
        let keys = Keys::Of(vec![Box::new(action)]);
        Self { title, keys }
    }

    /// Adds the keys of a command that belongs to the same line, such as the
    /// other direction.
    #[must_use]
    pub fn and(mut self, action: impl Action) -> Self {
        if let Keys::Of(actions) = &mut self.keys {
            actions.push(Box::new(action));
        }
        self
    }

    /// The keys from the first command to the last, as for the tabs 1 to 9.
    pub fn through(title: &'static str, first: impl Action, last: impl Action) -> Self {
        let keys = Keys::Through([Box::new(first), Box::new(last)]);
        Self { title, keys }
    }

    /// Words in place of keys.
    #[must_use]
    pub const fn words(title: &'static str, words: &'static str) -> Self {
        let keys = Keys::Words(words);
        Self { title, keys }
    }

    /// Whether the keys are the ends of a row.
    #[must_use]
    pub const fn is_row(&self) -> bool {
        matches!(self.keys, Keys::Through(_))
    }

    /// The keys that work now, each a way to do it.
    #[must_use]
    pub fn keys(&self, cx: &App) -> Vec<KeyCaps> {
        let actions = match &self.keys {
            Keys::Of(actions) => actions.as_slice(),
            Keys::Through(ends) => ends.as_slice(),
            Keys::Words(words) => return vec![KeyCaps::word(*words)],
        };
        let bindings = cx.key_bindings();
        let bindings = bindings.borrow();
        let mut all = Vec::new();
        for binding in actions
            .iter()
            .flat_map(|action| bindings.bindings_for_action(&**action))
        {
            let caps = KeyCaps::of(binding);
            // One key may be bound in several places.
            if !all.contains(&caps) {
                all.push(caps);
            }
        }
        all
    }

    /// Whether it is about a text that someone typed: part of what it does, or
    /// a key.
    #[must_use]
    pub fn is_about(&self, text: &str, cx: &App) -> bool {
        let text = text.trim().to_lowercase();
        let keys = || self.keys(cx).into_iter().map(|keys| keys.text());
        self.title.to_lowercase().contains(&text)
            || keys().any(|keys| keys.to_lowercase().contains(&text))
    }

    /// The commands it describes, by name. Tests use it to find forgotten ones.
    pub fn commands(&self) -> impl Iterator<Item = &'static str> {
        let actions = match &self.keys {
            Keys::Of(actions) => actions.as_slice(),
            Keys::Through(ends) => ends.as_slice(),
            Keys::Words(_) => &[],
        };
        actions.iter().map(|action| action.name())
    }
}

/// Words for a tooltip with the key of the command behind them: `Settings (Ctrl+,)`. The key
/// is asked from the bindings, so it stays right when the user takes another.
#[must_use]
pub fn with_key(words: &str, action: &dyn Action, cx: &App) -> SharedString {
    let bindings = cx.key_bindings();
    let bindings = bindings.borrow();
    // The one that was bound last is the one that people see elsewhere.
    let key = bindings.bindings_for_action(action).last();
    key.map_or_else(
        || words.to_owned().into(),
        |key| format!("{words} ({})", KeyCaps::of(key).text()).into(),
    )
}

#[cfg(test)]
mod tests {
    use gpui_kit::{KeyBinding, TestAppContext, actions};

    use super::*;

    actions!(shortcut_tests, [Forward, Back, Idle]);

    #[gpui_kit::test]
    fn keys_come_from_the_bindings_in_use(cx: &mut TestAppContext) {
        cx.update(|cx| {
            cx.bind_keys([
                KeyBinding::new("f5", Forward, None),
                KeyBinding::new("f5", Forward, Some("Elsewhere")),
                KeyBinding::new("alt-left", Back, None),
            ]);
            let shortcut = Shortcut::new("Walk", Forward).and(Back);
            let keys: Vec<_> = shortcut.keys(cx).iter().map(KeyCaps::text).collect();
            assert_eq!(keys.len(), 2, "{keys:?}");
            assert_eq!(keys[0], "F5");
            assert!(shortcut.is_about(" walk ", cx) && shortcut.is_about("f5", cx));
            assert!(!shortcut.is_about("run", cx));
            assert_eq!(Shortcut::new("Rest", Idle).keys(cx), []);
        });
    }
}
