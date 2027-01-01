//! [`Destination`]: what another program wants Onyx to show.
//!
//! It comes from a command line, from the desktop or from a link such as
//! `onyx:///home/me/Pictures`. Any website can offer such a link, so a link can say only
//! where to go. There is no way to write one that opens, runs or changes a file, and that
//! has to stay so.

use std::ffi::OsStr;
use std::path::Path;

use crate::file_uri::{local_path, strip_scheme};
use crate::{AbsPath, AbsPathError, parse_file_uri};

const SCHEME: &str = "onyx://";

/// A place to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Destination {
    /// The inside of this folder. A file is shown where it lies.
    Inside(AbsPath),
    /// This file or folder, chosen in the folder around it.
    Beside(AbsPath),
}

/// Why there is nothing to show.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DestinationError {
    /// A link that names another computer, or nothing that could be a path.
    #[error("the link does not lead to a folder of this computer")]
    NotHere,
    /// Another kind of address.
    #[error("Onyx cannot open addresses of this kind")]
    OtherScheme,
    /// The path itself is wrong.
    #[error(transparent)]
    Path(#[from] AbsPathError),
}

impl Destination {
    /// Reads one argument of a command line: a path, `file://` or `onyx://`. Relative paths
    /// start in `working`.
    ///
    /// # Errors
    ///
    /// Fails when it leads to nothing on this computer.
    pub fn parse(argument: &OsStr, working: &Path) -> Result<Self, DestinationError> {
        if let Some(text) = argument.to_str() {
            if let Some(rest) = strip_scheme(text, SCHEME) {
                return link(rest).ok_or(DestinationError::NotHere);
            }
            if strip_scheme(text, "file:").is_some() {
                let path = parse_file_uri(text).ok_or(DestinationError::NotHere)?;
                return Ok(Self::Inside(path));
            }
            // A file could have such a name, but `./` in front of it makes that clear.
            if text.contains("://") {
                return Err(DestinationError::OtherScheme);
            }
        }
        // Joining an absolute path gives that path.
        Ok(Self::Inside(AbsPath::parse(working.join(argument))?))
    }

    /// The path, whatever shall be shown of it.
    #[must_use]
    pub const fn path(&self) -> &AbsPath {
        match self {
            Self::Inside(path) | Self::Beside(path) => path,
        }
    }
}

fn link(rest: &str) -> Option<Destination> {
    // What browsers may add says nothing here.
    let path = rest.split(['?', '#']).next()?;
    let path = local_path(path)?;
    // On Windows, two of them at the start are another computer. Merely looking there
    // would send it the name of the user.
    let text = path.as_path().as_os_str().as_encoded_bytes();
    let is_far = text.starts_with(b"\\\\") || text.starts_with(b"//");
    (!is_far).then_some(Destination::Inside(path))
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;

    fn parse(argument: &str) -> Result<Destination, DestinationError> {
        Destination::parse(OsStr::new(argument), Path::new("/work"))
    }

    fn inside(path: &str) -> Destination {
        Destination::Inside(AbsPath::parse(path).unwrap())
    }

    #[test]
    fn paths_and_addresses_lead_to_the_same_place() {
        for argument in [
            "/work/a b",
            "a b",
            "./a b",
            "file:///work/a%20b",
            "onyx:///work/a%20b",
            "ONYX:///work/x/../a%20b",
            "onyx:///work/a%20b?from=web#top",
        ] {
            assert_eq!(parse(argument), Ok(inside("/work/a b")), "{argument}");
        }
    }

    #[test]
    fn a_link_stays_on_this_computer() {
        for link in [
            "onyx://server/share",
            "onyx://",
            "onyx://../etc",
            "onyx:///a%00b",
            "onyx:///a%2",
            "file://server/a",
        ] {
            assert_eq!(parse(link), Err(DestinationError::NotHere), "{link}");
        }
        assert_eq!(parse("https://a.b"), Err(DestinationError::OtherScheme));
    }

    #[test]
    fn names_that_look_like_addresses_can_be_written() {
        assert_eq!(parse("onyx:a"), Ok(inside("/work/onyx:a")));
        assert_eq!(parse("/work/a:b"), Ok(inside("/work/a:b")));
    }

    #[test]
    fn arguments_that_are_no_text_are_paths() {
        use std::os::unix::ffi::OsStrExt as _;
        let name = OsStr::from_bytes(b"/a\xff");
        let parsed = Destination::parse(name, Path::new("/")).unwrap();
        assert_eq!(parsed.path().as_path().as_os_str(), name);
    }
}
