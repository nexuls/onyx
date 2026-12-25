//! What stands above the hunks of a file: its paths, and what happened to it.

use super::{Content, FileDiff, Mode, quoted};
use crate::{Edit, RepoPath};

/// The lines above the hunks, as they come in.
#[derive(Default)]
pub(super) struct Header {
    /// From the first line, which is only clear if both paths are the same.
    same: Option<RepoPath>,
    old: Option<RepoPath>,
    new: Option<RepoPath>,
    event: Event,
    pub(super) mode: Option<Mode>,
    before: Option<Mode>,
    pub(super) binary: bool,
}

#[derive(Default)]
enum Event {
    #[default]
    Modified,
    Added,
    Deleted,
    Renamed,
    Copied,
}

impl Header {
    /// Begins with what follows `diff --git `.
    pub(super) fn new(paths: &[u8]) -> Self {
        Self {
            same: both(paths),
            ..Self::default()
        }
    }

    /// Reads one more line. Lines that say nothing new are skipped.
    pub(super) fn accept(&mut self, line: &[u8]) -> Option<()> {
        let after = |start: &str| line.strip_prefix(start.as_bytes());
        if let Some(path) = after("--- ") {
            self.old = side(path, b"a/")?.or(self.old.take());
        } else if let Some(path) = after("+++ ") {
            self.new = side(path, b"b/")?.or(self.new.take());
        } else if let Some(path) = after("rename from ") {
            (self.event, self.old) = (Event::Renamed, Some(plain(path)?));
        } else if let Some(path) = after("copy from ") {
            (self.event, self.old) = (Event::Copied, Some(plain(path)?));
        } else if let Some(path) = after("rename to ").or(after("copy to ")) {
            self.new = Some(plain(path)?);
        } else if let Some(mode) = after("new file mode ") {
            (self.event, self.mode) = (Event::Added, Some(Mode::parse(mode)?));
        } else if let Some(mode) = after("deleted file mode ") {
            (self.event, self.mode) = (Event::Deleted, Some(Mode::parse(mode)?));
        } else if let Some(mode) = after("old mode ") {
            self.before = Some(Mode::parse(mode)?);
        } else if let Some(mode) = after("new mode ") {
            self.mode = Some(Mode::parse(mode)?);
        } else if let Some(ids) = after("index ") {
            // The mode stands here only if it stays the same.
            if let Some(space) = ids.iter().position(|byte| *byte == b' ') {
                self.mode = Some(Mode::parse(&ids[space + 1..])?);
            }
        } else if line.starts_with(b"Binary files ") || line == b"GIT binary patch" {
            self.binary = true;
        }
        Some(())
    }

    pub(super) fn finish(self, content: Content) -> Option<FileDiff> {
        let (old, new) = (self.old, self.new);
        let (path, edit) = match self.event {
            Event::Modified => (new.or(old), Edit::Modified),
            Event::Added => (new, Edit::Added),
            Event::Deleted => (old, Edit::Deleted),
            Event::Renamed => (new, Edit::Renamed(old?)),
            Event::Copied => (new, Edit::Copied(old?)),
        };
        Some(FileDiff {
            path: path.or(self.same)?,
            edit,
            mode: self.mode,
            // Permissions that git does not keep, such as 664, are the same for us.
            mode_before: self.before.filter(|before| Some(*before) != self.mode),
            content,
        })
    }
}

impl Mode {
    fn parse(octal: &[u8]) -> Option<Self> {
        Some(match octal {
            b"100755" => Self::Program,
            b"120000" => Self::Link,
            b"160000" => Self::Submodule,
            // Very old repositories have other permissions here.
            [b'1', b'0', b'0', _, _, _] => Self::File,
            _ => return None,
        })
    }
}

/// A path alone in its line.
pub(super) fn plain(text: &[u8]) -> Option<RepoPath> {
    let (path, rest) = quoted::path(text)?;
    rest.is_empty().then(|| RepoPath::parse(path).ok())?
}

/// The path after `---` or `+++`. The inner `None` stands for a file that is not
/// there.
#[expect(clippy::option_option, reason = "a missing file is no failure")]
fn side(text: &[u8], prefix: &[u8]) -> Option<Option<RepoPath>> {
    if text == b"/dev/null" {
        return Some(None);
    }
    // Git ends the path with a tab if there is a space in it.
    let text = match text {
        [b'"', ..] => text,
        _ => text.strip_suffix(b"\t").unwrap_or(text),
    };
    let (path, _) = quoted::path(text)?;
    RepoPath::parse(path.strip_prefix(prefix)?).ok().map(Some)
}

/// The path in `a/path b/path`. Where it ends is clear only because both are equal.
fn both(text: &[u8]) -> Option<RepoPath> {
    let old = match quoted::path(text)? {
        (path, rest) if !rest.is_empty() => path,
        _ => text.get(..text.len() / 2)?.into(),
    };
    RepoPath::parse(old.strip_prefix(b"a/")?).ok()
}
