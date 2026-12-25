//! Turns a key into the bytes that programs in a terminal expect.
//!
//! These are the codes of `xterm`, which every program knows.

/// The keys that are held while another one is pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    /// Shift.
    pub shift: bool,
    /// Alt, or Option on macOS.
    pub alt: bool,
    /// Control, also on macOS.
    pub control: bool,
}

impl Held {
    /// The number that stands for them in a code, or `None` without any.
    fn number(self) -> Option<u8> {
        let number = u8::from(self.shift) + 2 * u8::from(self.alt) + 4 * u8::from(self.control);
        (number > 0).then_some(number + 1)
    }
}

/// A key that is pressed.
#[derive(Clone, Copy, Debug)]
pub struct Press<'a> {
    /// What is on the key: `a`, `enter`, `f5`.
    pub key: &'a str,
    /// What is held with it.
    pub held: Held,
}

impl Press<'_> {
    /// The bytes for the program. `None` for keys that only type a character,
    /// since what they type depends on the layout and on other keys before.
    /// `application` is a mode in which arrows have other codes.
    pub(crate) fn bytes(self, application: bool) -> Option<Vec<u8>> {
        let Held {
            shift,
            alt,
            control,
        } = self.held;
        // Alt puts an escape before whatever comes.
        let simple = |bytes: &[u8]| {
            let escape: &[u8] = if alt { b"\x1b" } else { b"" };
            Some([escape, bytes].concat())
        };
        let letter = |end: char| {
            let code = match self.held.number() {
                Some(held) => format!("\x1b[1;{held}{end}"),
                None if application => format!("\x1bO{end}"),
                None => format!("\x1b[{end}"),
            };
            Some(code.into_bytes())
        };
        let number = |number: u8| {
            let code = match self.held.number() {
                Some(held) => format!("\x1b[{number};{held}~"),
                None => format!("\x1b[{number}~"),
            };
            Some(code.into_bytes())
        };
        // The first four are older than the rest.
        let early = |end: char| match self.held.number() {
            Some(held) => Some(format!("\x1b[1;{held}{end}").into_bytes()),
            None => Some(format!("\x1bO{end}").into_bytes()),
        };
        match self.key {
            "enter" => simple(b"\r"),
            "tab" if shift => simple(b"\x1b[Z"),
            "tab" => simple(b"\t"),
            "escape" => simple(b"\x1b"),
            "backspace" if control => simple(b"\x08"),
            "backspace" => simple(b"\x7f"),
            "up" => letter('A'),
            "down" => letter('B'),
            "right" => letter('C'),
            "left" => letter('D'),
            "home" => letter('H'),
            "end" => letter('F'),
            "insert" => number(2),
            "delete" => number(3),
            "pageup" => number(5),
            "pagedown" => number(6),
            "f1" => early('P'),
            "f2" => early('Q'),
            "f3" => early('R'),
            "f4" => early('S'),
            "f5" => number(15),
            "f6" => number(17),
            "f7" => number(18),
            "f8" => number(19),
            "f9" => number(20),
            "f10" => number(21),
            "f11" => number(23),
            "f12" => number(24),
            "space" if control => simple(b"\0"),
            "space" if alt => simple(b" "),
            key if control => simple(&[control_code(key)?]),
            key if alt && key.chars().count() == 1 => {
                let typed = if shift {
                    key.to_uppercase()
                } else {
                    key.to_owned()
                };
                simple(typed.as_bytes())
            }
            _ => None,
        }
    }
}

/// Control takes the upper bits away from a character.
fn control_code(key: &str) -> Option<u8> {
    let &[byte] = key.as_bytes() else {
        return None;
    };
    Some(match byte.to_ascii_uppercase() {
        letter @ (b'@'..=b'_') => letter & 0x1f,
        b'2' => 0,
        digit @ b'3'..=b'7' => digit - b'3' + 0x1b,
        b'8' => 0x7f,
        b'/' | b'-' => 0x1f,
        _ => return None,
    })
}

/// Prepares a text for a program, as if it was typed. `marked` programs want to
/// know where it begins and ends, so that they do not run its lines.
pub(crate) fn pasted(text: &str, marked: bool) -> Vec<u8> {
    if marked {
        // Without escapes, a text cannot pretend that it ends early.
        let text = text.replace(['\x1b', '\u{9b}'], "");
        format!("\x1b[200~{text}\x1b[201~").into_bytes()
    } else {
        text.replace("\r\n", "\r").replace('\n', "\r").into_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads `ctrl-alt-a`.
    fn bytes(keys: &str, application: bool) -> Option<String> {
        let mut held = Held::default();
        let mut key = "";
        for part in keys.split('+') {
            match part {
                "shift" => held.shift = true,
                "alt" => held.alt = true,
                "ctrl" => held.control = true,
                other => key = other,
            }
        }
        let bytes = Press { key, held }.bytes(application)?;
        Some(String::from_utf8(bytes).unwrap())
    }

    #[test]
    fn keys_have_the_codes_of_xterm() {
        for (keys, wanted) in [
            ("enter", "\r"),
            ("alt+enter", "\x1b\r"),
            ("backspace", "\x7f"),
            ("alt+backspace", "\x1b\x7f"),
            ("shift+tab", "\x1b[Z"),
            ("up", "\x1b[A"),
            ("ctrl+right", "\x1b[1;5C"),
            ("shift+alt+home", "\x1b[1;4H"),
            ("delete", "\x1b[3~"),
            ("ctrl+delete", "\x1b[3;5~"),
            ("f1", "\x1bOP"),
            ("shift+f1", "\x1b[1;2P"),
            ("f12", "\x1b[24~"),
            ("ctrl+c", "\x03"),
            ("ctrl+alt+c", "\x1b\x03"),
            ("ctrl+space", "\0"),
            ("ctrl+[", "\x1b"),
            ("ctrl+\\", "\x1c"),
            ("ctrl+/", "\x1f"),
            ("alt+b", "\x1bb"),
            ("shift+alt+b", "\x1bB"),
        ] {
            assert_eq!(bytes(keys, false).as_deref(), Some(wanted), "{keys}");
        }
        assert_eq!(bytes("up", true).unwrap(), "\x1bOA");
        assert_eq!(bytes("ctrl+up", true).unwrap(), "\x1b[1;5A");
        for typed in ["a", "shift+a", "é", "ctrl+é", "space"] {
            assert_eq!(bytes(typed, false), None, "{typed}");
        }
    }

    #[test]
    fn a_pasted_text_cannot_run_itself_where_programs_look_out() {
        assert_eq!(pasted("a\r\nb\n", false), b"a\rb\r");
        let tricky = "a\x1b[201~\nrm";
        assert_eq!(pasted(tricky, true), b"\x1b[200~a[201~\nrm\x1b[201~");
    }
}
