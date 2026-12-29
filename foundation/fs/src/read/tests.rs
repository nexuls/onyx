//! Tests of reading folders, on real files.

use std::collections::BTreeMap;

use onyx_testkit::Tree;

use super::*;

fn list(folder: &AbsPath) -> Result<BTreeMap<String, Entry>, FolderError> {
    let mut entries = BTreeMap::new();
    read_folder(folder, |entry| {
        entries.insert(entry.name.display().to_string(), entry);
        ControlFlow::Continue(())
    })?;
    Ok(entries)
}

#[test]
fn files_and_folders_are_described() {
    let tree = Tree::new(&["docs/", "photo.png = 12345", ".secret"]);
    let entries = list(&tree.path()).unwrap();
    assert_eq!(entries.len(), 3);
    assert_eq!(entries["docs"].kind, EntryKind::Folder);
    assert_eq!(entries["docs"].category, Category::Folder);
    assert_eq!(entries["photo.png"].kind.size(), Some(ByteSize::new(5)));
    assert_eq!(entries["photo.png"].category, Category::Image);
    assert!(entries["photo.png"].modified.is_some());
    assert_eq!(entries[".secret"].hidden, cfg!(unix));
}

#[test]
fn reading_stops_when_asked() {
    let tree = Tree::new(&["a", "b", "c"]);
    let mut seen = 0;
    read_folder(&tree.path(), |_| {
        seen += 1;
        ControlFlow::Break(())
    })
    .unwrap();
    assert_eq!(seen, 1);
}

#[test]
fn missing_folders_and_files_are_told_apart() {
    let tree = Tree::new(&["file"]);
    let at = |name| AbsPath::parse(tree.at(name)).unwrap();
    assert!(matches!(list(&at("none")), Err(FolderError::Missing)));
    assert!(matches!(list(&at("file")), Err(FolderError::NotAFolder)));
}

#[test]
fn one_entry_is_read_like_the_whole_folder() {
    let tree = Tree::new(&["a.txt = x"]);
    let entries = list(&tree.path()).unwrap();
    let name = EntryName::parse("a.txt").unwrap();
    assert_eq!(
        read_entry(&tree.path(), &name).as_ref(),
        entries.get("a.txt")
    );
    tree.remove("a.txt");
    assert_eq!(read_entry(&tree.path(), &name), None);
}

#[cfg(unix)]
mod unix {
    use super::*;

    #[test]
    fn links_say_where_they_lead() {
        let tree = Tree::new(&["docs/", "file = 123"]);
        tree.link("to-folder", "docs");
        tree.link("to-file", "file");
        tree.link("to-nothing", "gone");
        tree.link("to-itself", "to-itself");
        let entries = list(&tree.path()).unwrap();
        // What a link itself allows means nothing.
        let may = |name: &str| entries[name].permissions;
        assert!(may("file").unwrap().to_string().starts_with("rw-"));
        assert_eq!(may("to-file"), may("file"));
        assert_eq!(may("to-folder"), may("docs"));
        assert_eq!(may("to-nothing"), None);
        let target = |name: &str| entries[name].kind;
        assert!(target("to-folder").opens_as_folder());
        assert_eq!(target("to-file").size(), Some(ByteSize::new(3)));
        assert_eq!(target("to-nothing"), EntryKind::Link(LinkTarget::Broken));
        assert_eq!(target("to-itself"), EntryKind::Link(LinkTarget::Broken));
    }

    /// The file system of macOS refuses such names.
    #[cfg(not(target_vendor = "apple"))]
    #[test]
    fn names_that_are_not_text_are_listed() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt as _;

        let tree = Tree::new(&[]);
        let raw = OsStr::from_bytes(b"caf\xE9");
        std::fs::File::create_new(tree.path().as_path().join(raw)).unwrap();
        let mut names = Vec::new();
        read_folder(&tree.path(), |entry| {
            names.push(entry.name.as_os_str().to_owned());
            ControlFlow::Continue(())
        })
        .unwrap();
        assert_eq!(names, [raw]);
    }

    /// The administrator may read everything, so nothing would be denied.
    fn is_root() -> bool {
        std::fs::File::open("/etc/shadow").is_ok()
    }

    #[test]
    fn denied_folders_and_entries_are_reported() {
        if is_root() {
            return;
        }
        let tree = Tree::new(&["closed/", "names-only/inner/", "names-only/file"]);
        tree.chmod("closed", 0o000);
        tree.chmod("names-only", 0o400);
        let at = |name| AbsPath::parse(tree.at(name)).unwrap();
        let closed = list(&at("closed"));
        let names_only = list(&at("names-only"));
        // Restored first, or the temporary folder could not be removed.
        tree.chmod("closed", 0o700);
        tree.chmod("names-only", 0o700);

        assert!(matches!(closed, Err(FolderError::Denied)));
        let entries = names_only.unwrap();
        assert_eq!(entries["file"].kind, EntryKind::Unreadable);
        assert_eq!(entries["inner"].kind, EntryKind::Folder);
    }
}
