//! `mimeapps.list`: which app the user and the system want for which type.

/// The choices of one file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Associations {
    usual: Vec<Choice>,
    added: Vec<Choice>,
    removed: Vec<Choice>,
}

/// A type and the apps that are meant, best first.
type Choice = (String, Vec<String>);

impl Associations {
    pub(super) fn parse(text: &str) -> Self {
        let mut all = Self::default();
        let mut section = None;
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                section = match line {
                    "[Default Applications]" => Some(&mut all.usual),
                    "[Added Associations]" => Some(&mut all.added),
                    "[Removed Associations]" => Some(&mut all.removed),
                    _ => None,
                };
            } else if let (Some(section), Some((kind, apps))) = (&mut section, line.split_once('='))
            {
                let apps = apps.split(';').map(str::trim);
                let apps = apps.filter(|app| !app.is_empty()).map(ToOwned::to_owned);
                section.push((kind.trim().to_owned(), apps.collect()));
            }
        }
        all
    }

    /// The apps that open a type if nobody chooses. The first that is installed
    /// is meant.
    pub(super) fn usual(&self, kind: &str) -> impl Iterator<Item = &str> {
        apps(&self.usual, kind)
    }

    /// Apps that do not say so themselves, but were chosen once.
    pub(super) fn added(&self, kind: &str) -> impl Iterator<Item = &str> {
        apps(&self.added, kind)
    }

    /// Whether an app shall no longer be offered for a type.
    pub(super) fn is_removed(&self, kind: &str, app: &str) -> bool {
        apps(&self.removed, kind).any(|other| other == app)
    }
}

fn apps<'a>(choices: &'a [Choice], kind: &str) -> impl Iterator<Item = &'a str> {
    let choices = choices.iter().filter(move |(other, _)| other == kind);
    // Collected first, since the type is only lent for the moment.
    let apps: Vec<_> = choices.flat_map(|(_, apps)| apps).collect();
    apps.into_iter().map(String::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_section_has_its_own_choices() {
        let list = Associations::parse(
            "[Default Applications]\ntext/plain=a.desktop;b.desktop;\n\
             [Added Associations]\ntext/plain=c.desktop\n\
             [Removed Associations]\ntext/plain=d.desktop;\n\
             [Something else]\ntext/plain=e.desktop\n",
        );
        let usual: Vec<_> = list.usual("text/plain").collect();
        assert_eq!(usual, ["a.desktop", "b.desktop"]);
        assert_eq!(list.added("text/plain").collect::<Vec<_>>(), ["c.desktop"]);
        assert!(list.is_removed("text/plain", "d.desktop"));
        assert_eq!(list.usual("text/html").count(), 0);
    }
}
