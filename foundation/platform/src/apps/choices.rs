//! Changes one choice in the text of `mimeapps.list`.
//!
//! The file belongs to the whole desktop. Only the lines about the one type are touched,
//! so comments, sections of others and the order of everything stay.

const USUAL: &str = "[Default Applications]";
const ADDED: &str = "[Added Associations]";
const REMOVED: &str = "[Removed Associations]";

/// The text with this app as the usual one for a type. What was the usual one before
/// comes next, and is used again if the app is ever removed.
#[must_use]
pub fn with_usual(text: &str, kind: &str, app: &str) -> String {
    let mut lines: Vec<String> = text.lines().map(ToOwned::to_owned).collect();
    let first = |mut apps: Vec<String>| {
        apps.retain(|other| other != app);
        apps.insert(0, app.to_owned());
        apps
    };
    change(&mut lines, USUAL, kind, first);
    // Some desktops offer only apps that say they open the type, or are in here.
    change(&mut lines, ADDED, kind, first);
    change(&mut lines, REMOVED, kind, |mut apps| {
        apps.retain(|other| other != app);
        apps
    });
    let ending = if text.contains("\r\n") { "\r\n" } else { "\n" };
    lines.join(ending) + ending
}

/// Changes the apps of a type in one section. A type without apps has no line.
fn change(
    lines: &mut Vec<String>,
    section: &str,
    kind: &str,
    change: impl FnOnce(Vec<String>) -> Vec<String>,
) {
    let mut inside = false;
    let mut apps = Vec::new();
    // Where the line goes: to the first one there was, or to the top of the section.
    let mut place = None;
    let mut found = false;
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at].trim();
        if line.starts_with('[') {
            inside = line == section;
            if inside && place.is_none() {
                place = Some(at + 1);
            }
        } else if inside
            && let Some((other, value)) = line.split_once('=')
            && other.trim() == kind
        {
            let value = value.split(';').map(str::trim);
            apps.extend(value.filter(|app| !app.is_empty()).map(ToOwned::to_owned));
            if !found {
                (place, found) = (Some(at), true);
            }
            lines.remove(at);
            continue;
        }
        at += 1;
    }
    let apps = change(apps);
    if apps.is_empty() {
        return;
    }
    let line = format!("{kind}={};", apps.join(";"));
    if let Some(place) = place {
        lines.insert(place, line);
        return;
    }
    if lines.last().is_some_and(|last| !last.trim().is_empty()) {
        lines.push(String::new());
    }
    lines.extend([section.to_owned(), line]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_lines_of_the_type_change() {
        let text = "# mine\n[Default Applications]\ntext/html=web.desktop\n\
                    text/plain=old.desktop\nx-scheme-handler/mailto=mail.desktop;\n\n\
                    [Removed Associations]\ntext/plain=new.desktop;other.desktop;\n\
                    text/csv=new.desktop;\n[Something else]\ntext/plain=1\n";
        let after = "# mine\n[Default Applications]\ntext/html=web.desktop\n\
                     text/plain=new.desktop;old.desktop;\nx-scheme-handler/mailto=mail.desktop;\n\n\
                     [Removed Associations]\ntext/plain=other.desktop;\n\
                     text/csv=new.desktop;\n[Something else]\ntext/plain=1\n\n\
                     [Added Associations]\ntext/plain=new.desktop;\n";
        assert_eq!(with_usual(text, "text/plain", "new.desktop"), after);
        // Choosing it once more changes nothing.
        assert_eq!(with_usual(after, "text/plain", "new.desktop"), after);
    }

    #[test]
    fn a_new_file_gets_what_it_needs() {
        let text = with_usual("", "image/png", "view.desktop");
        assert_eq!(
            text,
            "[Default Applications]\nimage/png=view.desktop;\n\n\
             [Added Associations]\nimage/png=view.desktop;\n"
        );
    }

    #[test]
    fn a_line_that_is_there_twice_becomes_one() {
        let text = "[Default Applications]\na/b=1;2\nc/d=3\na/b=4\n";
        let after = with_usual(text, "a/b", "4");
        assert!(after.starts_with("[Default Applications]\na/b=4;1;2;\nc/d=3\n"));
    }

    #[test]
    fn a_line_that_has_become_empty_goes() {
        let text = "[Removed Associations]\r\na/b=1;\r\n[Default Applications]\r\n";
        let after = with_usual(text, "a/b", "1");
        assert!(
            after.starts_with("[Removed Associations]\r\n[Default Applications]\r\na/b=1;\r\n")
        );
    }
}
