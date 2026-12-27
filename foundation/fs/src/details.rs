//! [`Details`]: all that the system knows about one file, for its properties (PRP-01).
//!
//! A listing reads less, because it does so for every file. Links are looked at
//! themselves: where one leads is a line of its own.

use std::fs::{self, Metadata};
use std::path::PathBuf;
use std::time::SystemTime;

use onyx_core::{AbsPath, Access, ByteSize, Entry, EntryName};

use crate::ChangeError;
use crate::read::look_at;

/// What the root of a file system is called, which has no name.
const ROOT: &str = "File system";

/// One file, folder or link, looked at closely.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Details {
    /// Where it is.
    pub path: AbsPath,
    /// What a listing shows of it.
    pub entry: Entry,
    /// When it was made, if the drive keeps that.
    pub created: Option<SystemTime>,
    /// When it was last read, as far as the drive keeps that.
    pub accessed: Option<SystemTime>,
    /// How much room its content takes, which is less than its size if there are holes in
    /// it, and more if it is small.
    pub on_disk: Option<ByteSize>,
    /// What is written in a link. Often relative to its folder.
    pub target: Option<PathBuf>,
    /// Who may do what with it. `None` for links, which have no permissions of their own.
    pub access: Option<Access>,
    /// What the drive calls it, if it uses numbers for that.
    pub inode: Option<Inode>,
}

/// How a drive knows a file, whatever its name is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Inode {
    /// Unique on this drive.
    pub number: u64,
    /// How many names lead to it. More than one means hard links.
    pub names: u64,
}

/// Looks at a file closely.
///
/// # Errors
///
/// Fails when it is gone, or when its folder may not be entered.
pub fn read_details(path: &AbsPath) -> Result<Details, ChangeError> {
    let metadata = fs::symlink_metadata(path.as_path())?;
    let name = match path.name() {
        Some(name) => name,
        None => EntryName::parse(ROOT).map_err(|_| ChangeError::Missing)?,
    };
    let entry = look_at(path.as_path(), name).ok_or(ChangeError::Missing)?;
    let is_link = metadata.is_symlink();
    let target = if is_link {
        Some(fs::read_link(path.as_path())?)
    } else {
        None
    };
    Ok(Details {
        path: path.clone(),
        entry,
        created: metadata.created().ok(),
        accessed: metadata.accessed().ok(),
        on_disk: on_disk(&metadata),
        target,
        access: if is_link { None } else { access(&metadata) },
        inode: inode(&metadata),
    })
}

/// How much room a file takes.
#[cfg(unix)]
#[allow(clippy::unnecessary_wraps, reason = "other systems do not say")]
pub(crate) fn on_disk(metadata: &Metadata) -> Option<ByteSize> {
    use std::os::unix::fs::MetadataExt as _;
    // Always counted in 512 bytes, whatever the drive uses.
    Some(ByteSize::new(metadata.blocks().saturating_mul(512)))
}

/// Windows tells this only for an open file.
#[cfg(not(unix))]
pub(crate) const fn on_disk(_: &Metadata) -> Option<ByteSize> {
    None
}

#[cfg(unix)]
#[allow(clippy::unnecessary_wraps, reason = "other systems have none")]
fn access(metadata: &Metadata) -> Option<Access> {
    use std::os::unix::fs::MetadataExt as _;

    use onyx_core::{GroupId, Permissions, UserId};
    Some(Access {
        permissions: Permissions::from_mode(metadata.mode()),
        user: UserId(metadata.uid()),
        group: GroupId(metadata.gid()),
    })
}

#[cfg(unix)]
#[allow(clippy::unnecessary_wraps, reason = "other systems do not say")]
fn inode(metadata: &Metadata) -> Option<Inode> {
    use std::os::unix::fs::MetadataExt as _;
    Some(Inode {
        number: metadata.ino(),
        names: metadata.nlink(),
    })
}

/// Windows tells this only for an open file.
#[cfg(not(unix))]
const fn inode(_: &Metadata) -> Option<Inode> {
    None
}

/// Windows has lists of who may do what, which are not supported yet (PRP-08).
#[cfg(not(unix))]
const fn access(_: &Metadata) -> Option<Access> {
    None
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use std::path::Path;

    use onyx_core::{EntryKind, LinkTarget};
    use onyx_testkit::Tree;

    use super::*;

    fn details(tree: &Tree, name: &str) -> Result<Details, ChangeError> {
        read_details(&AbsPath::parse(tree.at(name)).unwrap())
    }

    #[test]
    #[allow(
        clippy::disallowed_methods,
        reason = "a second name in a temporary folder"
    )]
    fn a_file_is_described() {
        let tree = Tree::new(&["a.txt = four"]);
        tree.chmod("a.txt", 0o640);
        let found = details(&tree, "a.txt").unwrap();
        assert_eq!(found.entry.kind.size(), Some(ByteSize::new(4)));
        assert_eq!(found.access.unwrap().permissions.mode(), 0o640);
        assert_eq!(found.target, None);
        assert!(found.accessed.is_some() && found.on_disk.is_some());
        assert_eq!(found.inode.unwrap().names, 1);
        std::fs::hard_link(tree.at("a.txt"), tree.at("b.txt")).unwrap();
        let both = ["a.txt", "b.txt"].map(|name| details(&tree, name).unwrap().inode.unwrap());
        assert_eq!((both[0], both[0].names), (both[1], 2));
    }

    #[test]
    fn a_link_is_described_itself() {
        let tree = Tree::new(&["folder/"]);
        tree.link("link", "folder");
        tree.link("broken", "nowhere");
        let link = details(&tree, "link").unwrap();
        assert_eq!(link.entry.kind, EntryKind::Link(LinkTarget::Folder));
        assert_eq!(link.target.as_deref(), Some(Path::new("folder")));
        assert_eq!(link.access, None);
        let broken = details(&tree, "broken").unwrap();
        assert_eq!(broken.entry.kind, EntryKind::Link(LinkTarget::Broken));
        assert!(matches!(
            details(&tree, "nowhere"),
            Err(ChangeError::Missing)
        ));
    }

    #[test]
    fn the_root_has_a_name_too() {
        let root = read_details(&AbsPath::parse("/").unwrap()).unwrap();
        assert_eq!(root.entry.name.as_os_str(), ROOT);
        assert_eq!(root.entry.kind, EntryKind::Folder);
    }
}
