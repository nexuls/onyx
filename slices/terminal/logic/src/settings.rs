//! [`Settings`]: how terminals behave, and its JSON form.

use onyx_core::{CommandLine, Within};

use crate::{CursorShape, Program};

/// What a command opens that wants a terminal in a folder.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OpenHere {
    /// A tab in Onyx.
    #[default]
    Tab,
    /// The terminal app, see [`Settings::other_terminal`].
    Other,
}

onyx_fs::words!(OpenHere {
    OpenHere::Tab => "tab",
    OpenHere::Other => "other",
});

onyx_fs::words!(CursorShape {
    CursorShape::Block => "block",
    CursorShape::Beam => "beam",
    CursorShape::Underline => "underline",
});

onyx_fs::stored! {
    /// The choices of the user about terminals.
    pub struct Settings in "terminal.json", "The settings of the terminal" {
        /// The program in a new terminal. `None` for the shell of the user.
        shell: Option<CommandLine> = None, "shell";
        /// How many lines can be looked back at.
        history: Within<0, 200_000> = Within::nearest(10_000), "history";
        /// The cursor, unless a program wants another.
        cursor: CursorShape = CursorShape::Block, "cursor";
        /// Whether it blinks.
        blinks: bool = false, "blinks";
        /// Whether text is copied as soon as it is chosen.
        copies_chosen: bool = false, "copy chosen text";
        /// Whether a tab with a program in it asks before it closes.
        asks_before_closing: bool = true, "ask before closing";
        /// What opens a folder in a terminal.
        open_here: OpenHere = OpenHere::Tab, "open here";
        /// The terminal app of the user. `None` for that of the desktop.
        other_terminal: Option<CommandLine> = None, "other terminal";
    }
}

impl Settings {
    /// What runs in a new terminal.
    #[must_use]
    pub fn program(&self) -> Program {
        match &self.shell {
            None => Program::UsersShell,
            Some(line) => Program::Other(line.program().into(), line.arguments().into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use onyx_fs::Stored as _;

    use super::*;

    #[test]
    fn a_shell_with_arguments_comes_back() {
        let settings = Settings {
            shell: CommandLine::parse("fish --private"),
            open_here: OpenHere::Other,
            ..Settings::default()
        };
        let (read, understood) = Settings::parse(&settings.to_text());
        assert_eq!((&read, understood), (&settings, true));
        let wanted = Program::Other("fish".into(), vec!["--private".into()]);
        assert_eq!(read.program(), wanted);
        assert_eq!(Settings::default().program(), Program::UsersShell);
    }
}
