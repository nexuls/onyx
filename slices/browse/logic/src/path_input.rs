//! Parses what the user types into the path bar.

use onyx_core::{AbsPath, AbsPathError};

/// Turns typed text into a path. `~` means the home folder, and other text that
/// does not start at the root is taken from the current folder, as in a shell.
///
/// # Errors
///
/// Fails for text that cannot be a path, or `~` when there is no home folder.
pub fn parse_path_input(
    text: &str,
    current: &AbsPath,
    home: Option<&AbsPath>,
) -> Result<AbsPath, AbsPathError> {
    // A pasted path often carries a line break.
    let text = text.trim();
    let after_home = text
        .strip_prefix('~')
        .filter(|rest| rest.is_empty() || rest.starts_with(std::path::is_separator));
    match after_home {
        Some(rest) => {
            let home = home.ok_or(AbsPathError::NotAbsolute)?;
            // Joining something that starts with a separator would replace the
            // whole path.
            let rest = rest.trim_start_matches(std::path::is_separator);
            AbsPath::parse(home.as_path().join(rest))
        }
        // Joining an absolute path gives that path.
        None => AbsPath::parse(current.as_path().join(text)),
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;

    #[test]
    fn typed_paths_work_as_in_a_shell() {
        let path = |text| AbsPath::parse(text).unwrap();
        for (typed, wanted) in [
            ("/etc", "/etc"),
            (" /etc\n", "/etc"),
            ("~", "/home/me"),
            ("~/docs", "/home/me/docs"),
            ("~//docs", "/home/me/docs"),
            ("..", "/srv"),
            ("logs/old", "/srv/www/logs/old"),
            // A file whose name starts with a tilde.
            ("~backup", "/srv/www/~backup"),
            ("", "/srv/www"),
        ] {
            let parsed = parse_path_input(typed, &path("/srv/www"), Some(&path("/home/me")));
            assert_eq!(parsed.unwrap(), path(wanted), "{typed:?}");
        }
        assert!(parse_path_input("~", &path("/"), None).is_err());
    }
}
