//! Judges where a link of an archive leads.
//!
//! A link out of the archive could make the user write or open a file that they never
//! meant, so only those that stay within are made. Going up is fine at the beginning, as
//! in `../lib/a.so`. After that it is not, since `a/..` is somewhere else if `a` is a link.

use std::path::PathBuf;

use onyx_core::{AbsPath, EntryName};

use crate::ArchivePath;

/// What to write into a link, and where that leads if the archive is unpacked in `root`.
pub(crate) fn target_of(
    link: &ArchivePath,
    target: &[u8],
    root: &AbsPath,
) -> Result<(PathBuf, AbsPath), &'static str> {
    const OUT: &str = "it leads out of the archive";
    if target.is_empty() || target.starts_with(b"/") {
        return Err(OUT);
    }
    let names = link.names();
    let mut around = &names[..names.len() - 1];
    let mut rest = target;
    let mut written = PathBuf::new();
    loop {
        let end = rest.iter().position(|byte| *byte == b'/');
        let (first, after) = end.map_or((rest, &[][..]), |end| (&rest[..end], &rest[end + 1..]));
        match first {
            b".." => {
                around = around.split_last().ok_or(OUT)?.1;
                written.push("..");
            }
            b"." | b"" => {}
            _ => break,
        }
        if after.is_empty() {
            rest = &[];
            break;
        }
        rest = after;
    }
    let mut at = around.iter().fold(root.clone(), |at, name| at.join(name));
    if !rest.is_empty() {
        let below = ArchivePath::parse(rest).map_err(|_| OUT)?;
        let push = |name: &EntryName| written.push(name.as_os_str());
        below.names().iter().for_each(push);
        at = below.below(&at);
    }
    if written.as_os_str().is_empty() {
        written.push(".");
    }
    Ok((written, at))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(link: &str, target: &str) -> Option<(PathBuf, PathBuf)> {
        let root = AbsPath::parse(std::env::temp_dir()).unwrap();
        let link = ArchivePath::parse(link.as_bytes()).unwrap();
        let (written, at) = target_of(&link, target.as_bytes(), &root).ok()?;
        let at = at.as_path().strip_prefix(root.as_path()).unwrap();
        Some((written, at.to_owned()))
    }

    #[test]
    fn links_within_the_archive_are_kept() {
        for (link, to, written, at) in [
            ("a", "b", "b", "b"),
            ("x/y/a", "../b/c", "../b/c", "x/b/c"),
            ("x/a", "..", "..", ""),
            ("x/a", ".", ".", "x"),
            ("x/a", "./b/", "b", "x/b"),
        ] {
            assert_eq!(target(link, to), Some((written.into(), at.into())), "{to}");
        }
    }

    #[test]
    fn links_that_could_lead_out_are_refused() {
        for (link, to) in [
            ("a", ""),
            ("a", "/etc/passwd"),
            ("a", "../b"),
            ("x/a", "../../b"),
            ("x/a", "./../../b"),
            // Harmless only if `b` is no link.
            ("x/a", "b/../../c"),
            ("a", "b\0"),
        ] {
            assert_eq!(target(link, to), None, "{to}");
        }
    }
}
