//! Keys as Chromium wants to hear of them: by name, by place and by an old number.

use serde_json::{Value, json};

use crate::browsing::{Held, Key};

/// The keys that are held, as one number.
pub(super) fn held_number(held: Held) -> u8 {
    u8::from(held.alt)
        | u8::from(held.control) << 1
        | u8::from(held.meta) << 2
        | u8::from(held.shift) << 3
}

/// What to send for a key.
pub(super) fn event(key: &Key, down: bool, held: Held) -> Value {
    let (name, writes, number, code) = match key {
        Key::Writes(letter) => {
            let (number, code) = place_of(*letter);
            (letter.to_string(), Some(letter.to_string()), number, code)
        }
        Key::Named(name) => {
            let writes = (name == "Enter").then(|| "\r".to_owned());
            (name.clone(), writes, number_of(name), name.clone())
        }
    };
    // With these it is a command and writes nothing.
    let writes = writes.filter(|_| down && !held.control && !held.meta);
    let kind = match (down, &writes) {
        (false, _) => "keyUp",
        (true, Some(_)) => "keyDown",
        (true, None) => "rawKeyDown",
    };
    let mut event = json!({
        "type": kind,
        "key": name,
        "code": code,
        "modifiers": held_number(held),
        "windowsVirtualKeyCode": number,
        "nativeVirtualKeyCode": number,
    });
    if let Some(text) = writes {
        event["text"] = text.into();
    }
    event
}

/// The number and the place of a letter on a keyboard of the USA. Others have them
/// elsewhere, but pages that look at the place mean this one.
fn place_of(letter: char) -> (u32, String) {
    let upper = letter.to_ascii_uppercase();
    match upper {
        'A'..='Z' => (upper.into(), format!("Key{upper}")),
        '0'..='9' => (upper.into(), format!("Digit{upper}")),
        ' ' => (32, "Space".into()),
        _ => {
            let (number, code) = match letter {
                ';' | ':' => (186, "Semicolon"),
                '=' | '+' => (187, "Equal"),
                ',' | '<' => (188, "Comma"),
                '-' | '_' => (189, "Minus"),
                '.' | '>' => (190, "Period"),
                '/' | '?' => (191, "Slash"),
                '`' | '~' => (192, "Backquote"),
                '[' | '{' => (219, "BracketLeft"),
                '\\' | '|' => (220, "Backslash"),
                ']' | '}' => (221, "BracketRight"),
                '\'' | '"' => (222, "Quote"),
                _ => (0, ""),
            };
            (number, code.into())
        }
    }
}

fn number_of(name: &str) -> u32 {
    match name {
        "Backspace" => 8,
        "Tab" => 9,
        "Enter" => 13,
        "Shift" => 16,
        "Control" => 17,
        "Alt" => 18,
        "Escape" => 27,
        "PageUp" => 33,
        "PageDown" => 34,
        "End" => 35,
        "Home" => 36,
        "ArrowLeft" => 37,
        "ArrowUp" => 38,
        "ArrowRight" => 39,
        "ArrowDown" => 40,
        "Insert" => 45,
        "Delete" => 46,
        "Meta" => 91,
        _ => {
            let number = name.strip_prefix('F').and_then(|it| it.parse::<u32>().ok());
            number
                .filter(|it| (1..=24).contains(it))
                .map_or(0, |it| 111 + it)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_write_and_commands_do_not() {
        let plain = event(&Key::Writes('é'), true, Held::default());
        assert_eq!(
            (&plain["type"], &plain["text"]),
            (&json!("keyDown"), &json!("é"))
        );
        let control = Held {
            control: true,
            ..Held::default()
        };
        let command = event(&Key::Writes('a'), true, control);
        assert_eq!(command["type"], "rawKeyDown");
        assert_eq!(command["windowsVirtualKeyCode"], 65);
        assert_eq!(
            (&command["modifiers"], command.get("text")),
            (&json!(2), None)
        );
        let enter = event(&Key::Named("Enter".into()), true, Held::default());
        assert_eq!(enter["text"], "\r");
        let up = event(&Key::Named("F5".into()), false, Held::default());
        assert_eq!(
            (&up["type"], &up["windowsVirtualKeyCode"]),
            (&json!("keyUp"), &json!(116))
        );
    }
}
