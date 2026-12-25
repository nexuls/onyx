//! [`Indent`]: what a file uses in front of its lines, so that new lines fit in.

/// Enough lines to know, and few enough to look at while a file opens.
const LINES: usize = 2000;
/// Usual where a file gives no hint.
const USUAL: Indent = Indent::Spaces(4);

/// One step to the right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Indent {
    /// A tab.
    Tab,
    /// This many spaces.
    Spaces(usize),
}

impl Indent {
    /// What most of the indented lines use.
    #[must_use]
    pub fn of(text: &str, language: Option<&str>) -> Self {
        let (mut tabs, mut others) = (0, 0);
        // How often a line begins this much further right than the one above.
        let mut steps = [0; 9];
        let mut before = 0;
        for line in text
            .lines()
            .take(LINES)
            .filter(|line| !line.trim().is_empty())
        {
            if line.starts_with('\t') {
                tabs += 1;
                continue;
            }
            let spaces = line.len() - line.trim_start_matches(' ').len();
            // One space is the edge of a comment, not a step.
            if spaces > 1 {
                others += 1;
            }
            if let Some(count) = spaces.checked_sub(before).and_then(|by| steps.get_mut(by)) {
                *count += 1;
            }
            before = spaces;
        }
        if tabs > others {
            return Self::Tab;
        }
        let most = (2..steps.len()).max_by_key(|by| (steps[*by], usize::MAX - by));
        match most {
            Some(by) if steps[by] > 0 => Self::Spaces(by),
            // These two do not work with spaces, or are never written with them.
            _ if matches!(language, Some("makefile" | "mk" | "go")) => Self::Tab,
            _ => USUAL,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_itself_decides() {
        for (text, language, wanted) in [
            ("a:\n  b:\n    c: 1\n  d: 2\n", None, Indent::Spaces(2)),
            (
                "fn a() {\n    b(\n        c,\n    );\n}\n",
                None,
                Indent::Spaces(4),
            ),
            ("all:\n\tcc a.c\n\tcc b.c\n", None, Indent::Tab),
            ("/*\n * text\n */\nint a;\n", None, USUAL),
            ("", Some("makefile"), Indent::Tab),
            ("a:\n  b\n", Some("go"), Indent::Spaces(2)),
            ("", None, USUAL),
        ] {
            assert_eq!(Indent::of(text, language), wanted, "{text:?}");
        }
    }
}
