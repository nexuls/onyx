//! Keys to press, each drawn as a small key cap.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    App, IntoElement, KeyBinding, Keystroke, Modifiers, OperatingSystem, RenderOnce, Role,
    SharedString, Window, div, px,
};

use crate::tokens::{space, text};
use crate::{ActiveStrata as _, ToHsla as _};

/// The keys that are pressed together, such as Ctrl and T.
#[derive(Clone, Debug, IntoElement, PartialEq, Eq)]
pub struct KeyCaps(Vec<SharedString>);

impl KeyCaps {
    /// The keys of a binding, with the names that are printed on them.
    #[must_use]
    pub fn of(binding: &KeyBinding) -> Self {
        let keys = binding.keystrokes().iter();
        let apple = cfg!(target_os = "macos");
        Self(
            keys.flat_map(|stroke| caps(*stroke.modifiers(), stroke.key(), apple))
                .collect(),
        )
    }

    /// The keys as they are written in the settings, such as `ctrl-t`.
    #[must_use]
    pub fn written(keys: &str) -> Self {
        let apple = cfg!(target_os = "macos");
        let strokes = keys.split_whitespace().map(|key| {
            let stroke = Keystroke::parse_with_os(key, OperatingSystem::Unknown);
            stroke.map_or_else(
                |_| vec![key.to_owned().into()],
                |stroke| caps(stroke.modifiers, &stroke.key, apple),
            )
        });
        Self(strokes.flatten().collect())
    }

    /// A word instead of a key, for what has no binding.
    pub fn word(word: impl Into<SharedString>) -> Self {
        Self(vec![word.into()])
    }

    /// The keys as people write them: `Ctrl+T`.
    #[must_use]
    pub fn text(&self) -> String {
        self.0.join("+")
    }
}

impl RenderOnce for KeyCaps {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = cx.strata().palette();
        let text = SharedString::from(self.text());
        div()
            .id(text.clone())
            .role(Role::Label)
            .aria_label(text)
            .flex()
            .flex_none()
            .gap(space::TIGHT)
            .children(self.0.into_iter().map(|cap| {
                div()
                    .min_w(px(22.0))
                    .h(px(22.0))
                    .px(px(6.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(5.0))
                    .bg(palette.raised.hsla())
                    .border_1()
                    // Thicker below, like a key seen from the front.
                    .border_b_2()
                    .border_color(palette.hairline.hsla())
                    .text_size(text::SMALL)
                    .text_color(palette.muted.hsla())
                    .child(cap)
            }))
            .test_support()
    }
}

/// The names of keys. Apple prints symbols where others print words.
fn caps(held: Modifiers, key: &str, apple: bool) -> Vec<SharedString> {
    let either = |symbol: &'static str, word: &'static str| if apple { symbol } else { word };
    let modifiers = [
        (held.control, either("⌃", "Ctrl")),
        (held.alt, either("⌥", "Alt")),
        (held.shift, either("⇧", "Shift")),
        (held.platform, either("⌘", "Super")),
    ];
    let key = match key {
        "up" => "↑".into(),
        "down" => "↓".into(),
        "left" => "←".into(),
        "right" => "→".into(),
        "enter" => either("↩", "Enter").into(),
        "escape" => "Esc".into(),
        "backspace" => either("⌫", "Backspace").into(),
        "pageup" => "Page Up".into(),
        "pagedown" => "Page Down".into(),
        // A minus sign is easier to see than a hyphen.
        "-" => "−".into(),
        key => {
            let mut letters = key.chars();
            let first = letters.next().map(char::to_uppercase);
            let name: String = first.into_iter().flatten().chain(letters).collect();
            name.into()
        }
    };
    let held = modifiers.into_iter().filter(|(held, _)| *held);
    held.map(|(_, name)| name.into()).chain([key]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_have_the_names_that_are_printed_on_them() {
        let held = Modifiers {
            control: true,
            shift: true,
            ..Modifiers::default()
        };
        assert_eq!(caps(held, "pageup", false), ["Ctrl", "Shift", "Page Up"]);
        assert_eq!(caps(held, "t", true), ["⌃", "⇧", "T"]);
        assert_eq!(caps(Modifiers::default(), "f9", false), ["F9"]);
        assert_eq!(caps(Modifiers::default(), "=", false), ["="]);
    }
}
