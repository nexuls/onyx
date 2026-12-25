//! Desktop entries: the small files in which apps describe themselves.

use super::command::CommandLine;

/// What Onyx needs to know from a desktop entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct DesktopEntry {
    pub(super) title: String,
    pub(super) command: CommandLine,
    pub(super) icon: Option<String>,
    /// The types of files the app opens.
    pub(super) types: Vec<String>,
    /// A program that must be there, or the app is not installed.
    pub(super) needs: Option<String>,
    /// The folder to start in.
    pub(super) folder: Option<String>,
    pub(super) in_terminal: bool,
    /// It should not appear in a list of all apps.
    pub(super) unlisted: bool,
}

/// What a file in a folder of apps says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Parsed {
    App(DesktopEntry),
    /// The user has removed an app that the system still has.
    Removed,
}

impl Parsed {
    /// Reads an entry, or returns `None` when it describes no app that could be
    /// started. `languages` are those of the user, best first.
    pub(super) fn parse(text: &str, languages: &[String]) -> Option<Self> {
        let get = |key: &str| value(text, key);
        let is = |key: &str| get(key).is_some_and(|value| value == "true");
        if is("Hidden") {
            return Some(Self::Removed);
        }
        if get("Type") != Some("Application") {
            return None;
        }
        let title = languages
            .iter()
            .find_map(|language| get(&format!("Name[{language}]")))
            .or_else(|| get("Name"))?;
        let text = |key| get(key).filter(|text| !text.is_empty()).map(unescape);
        let types = get("MimeType").unwrap_or_default().split(';');
        let types = types.map(str::trim).filter(|kind| !kind.is_empty());
        Some(Self::App(DesktopEntry {
            title: unescape(title),
            command: CommandLine::parse(&unescape(get("Exec")?))?,
            icon: text("Icon"),
            types: types.map(ToOwned::to_owned).collect(),
            needs: text("TryExec"),
            folder: text("Path"),
            in_terminal: is("Terminal"),
            unlisted: is("NoDisplay"),
        }))
    }
}

/// The value of a key of the app itself, not of one of its extra actions.
fn value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let lines = text.lines().map(str::trim);
    let section = lines.skip_while(|line| *line != "[Desktop Entry]").skip(1);
    let mut section = section.take_while(|line| !line.starts_with('['));
    section.find_map(|line| {
        let (name, value) = line.split_once('=')?;
        (name.trim_end() == key).then(|| value.trim_start())
    })
}

/// The escapes that every text in such a file may have.
fn unescape(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        if letter != '\\' {
            plain.push(letter);
            continue;
        }
        match letters.next() {
            Some('s') => plain.push(' '),
            Some('n') => plain.push('\n'),
            Some('t') => plain.push('\t'),
            Some('r') => plain.push('\r'),
            Some('\\') | None => plain.push('\\'),
            Some(other) => plain.extend(['\\', other]),
        }
    }
    plain
}

/// The names under which a language may be listed: `de_AT`, then `de`.
pub(super) fn languages(locale: &str) -> Vec<String> {
    let locale = locale.split(['.', '@']).next().unwrap_or_default();
    let language = locale.split('_').next().unwrap_or_default();
    let mut names = vec![locale.to_owned(), language.to_owned()];
    names.dedup();
    names.retain(|name| !name.is_empty());
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(text: &str, locale: &str) -> DesktopEntry {
        match Parsed::parse(text, &languages(locale)) {
            Some(Parsed::App(app)) => app,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn an_entry_says_what_its_app_opens() {
        let text = "# x\n[Desktop Entry]\nType=Application\nName=Files\nName[de]=Dateien\n\
                    Exec=files\\s%F\nMimeType=text/plain;image/png;\nTerminal=true\n\
                    [Desktop Action new]\nName=New window\nNoDisplay=true\n";
        let entry = app(text, "de_AT.UTF-8");
        assert_eq!(entry.title, "Dateien");
        assert_eq!(entry.types, ["text/plain", "image/png"]);
        assert!(entry.in_terminal && !entry.unlisted);
        assert_eq!(entry.icon, None);
        assert_eq!(app(text, "C").title, "Files");
    }

    #[test]
    fn what_is_no_app_is_left_out() {
        for text in [
            "",
            "[Desktop Entry]\nType=Link\nName=x\nExec=x\n",
            "[Desktop Entry]\nType=Application\nName=x\n",
            "[Desktop Entry]\nType=Application\nExec=x\n",
        ] {
            assert_eq!(Parsed::parse(text, &[]), None, "{text}");
        }
        let removed = Parsed::parse("[Desktop Entry]\nHidden=true\n", &[]);
        assert_eq!(removed, Some(Parsed::Removed));
    }
}
