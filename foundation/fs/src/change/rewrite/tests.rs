//! Tests of giving a file new content.

#![cfg_attr(unix, allow(clippy::disallowed_methods, reason = "prepares files"))]

use std::fs;

use onyx_testkit::Tree;

use super::*;
use crate::read_file;

fn path(tree: &Tree, name: &str) -> AbsPath {
    AbsPath::parse(tree.at(name)).unwrap()
}

fn text(tree: &Tree, name: &str) -> String {
    fs::read_to_string(tree.at(name)).unwrap()
}

fn seen(tree: &Tree, name: &str) -> Seen {
    read_file(&path(tree, name), 1 << 20).unwrap().seen
}

fn save(tree: &Tree, name: &str, seen: &Seen, content: &str) -> Result<Seen, RewriteError> {
    rewrite(&path(tree, name), seen, content.as_bytes())
}

/// No hidden files are left.
fn assert_count(tree: &Tree, wanted: usize) {
    let count = fs::read_dir(tree.path().as_path()).unwrap().count();
    assert_eq!(count, wanted);
}

#[test]
fn a_file_can_be_saved_again_and_again() {
    let tree = Tree::new(&["a = one, which is longer"]);
    let mut now = seen(&tree, "a");
    for content in ["two", "", "three, longer again"] {
        now = save(&tree, "a", &now, content).unwrap();
        assert_eq!(text(&tree, "a"), content);
        assert!(now.is_current(&path(&tree, "a")).unwrap());
    }
    assert_count(&tree, 1);
}

#[test]
fn the_change_of_somebody_else_stays() {
    let tree = Tree::new(&["a = 1", "b = 1"]);
    let (a, b) = (seen(&tree, "a"), seen(&tree, "b"));
    tree.write("a", "2");
    tree.remove("b");
    let result = save(&tree, "a", &a, "mine");
    assert!(matches!(
        result,
        Err(RewriteError::Untouched(ChangeError::Changed))
    ));
    let result = save(&tree, "b", &b, "mine");
    assert!(matches!(
        result,
        Err(RewriteError::Untouched(ChangeError::Missing))
    ));
    assert_eq!(text(&tree, "a"), "2");
    assert_count(&tree, 1);
}

/// Two writes can fall into one tick of the clock, which is long on Windows and takes two
/// seconds on a USB stick. Then neither the time nor the size tells of the second one.
#[test]
fn a_change_within_one_tick_of_the_clock_stays() {
    let tree = Tree::new(&["a = 1"]);
    let before = seen(&tree, "a");
    let time = fs::metadata(tree.at("a")).unwrap().modified().unwrap();
    tree.write("a", "2");
    let file = OpenOptions::new().write(true).open(tree.at("a")).unwrap();
    file.set_modified(time).unwrap();
    drop(file);
    let result = save(&tree, "a", &before, "mine");
    assert!(matches!(
        result,
        Err(RewriteError::Untouched(ChangeError::Changed))
    ));
    assert_eq!(text(&tree, "a"), "2");
    assert_count(&tree, 1);
}

#[test]
fn a_new_file_never_replaces_one() {
    let tree = Tree::new(&["a = 1", "folder/"]);
    for name in ["a", "folder"] {
        let result = write_new(&path(&tree, name), b"new");
        assert!(matches!(result, Err(ChangeError::Exists)), "{name}");
    }
    write_new(&path(&tree, "b"), b"new").unwrap();
    assert_eq!(
        (text(&tree, "a"), text(&tree, "b")),
        ("1".into(), "new".into())
    );
    assert_count(&tree, 3);
}

#[cfg(unix)]
mod on_unix {
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};

    use super::*;

    fn protect(tree: &Tree, name: &str, mode: u32) {
        fs::set_permissions(tree.at(name), fs::Permissions::from_mode(mode)).unwrap();
    }

    fn mode(tree: &Tree, name: &str) -> u32 {
        fs::metadata(tree.at(name)).unwrap().mode() & 0o7777
    }

    #[test]
    fn permissions_stay_and_new_files_can_be_read_by_others() {
        let tree = Tree::new(&["script = 1", "ordinary = 1"]);
        protect(&tree, "script", 0o750);
        save(&tree, "script", &seen(&tree, "script"), "2").unwrap();
        assert_eq!(mode(&tree, "script"), 0o750);
        write_new(&path(&tree, "new"), b"").unwrap();
        assert_eq!(mode(&tree, "new"), mode(&tree, "ordinary"));
    }

    #[test]
    fn a_protected_file_stays_as_it_is() {
        let tree = Tree::new(&["a = 1"]);
        protect(&tree, "a", 0o444);
        if OpenOptions::new().write(true).open(tree.at("a")).is_ok() {
            return; // Nothing is protected from root.
        }
        let result = save(&tree, "a", &seen(&tree, "a"), "2");
        assert!(matches!(
            result,
            Err(RewriteError::Untouched(ChangeError::Denied))
        ));
        assert_eq!(text(&tree, "a"), "1");
        assert_count(&tree, 1);
    }

    #[test]
    fn a_file_in_a_protected_folder_can_be_saved() {
        let tree = Tree::new(&["folder/a = 1"]);
        let before = seen(&tree, "folder/a");
        protect(&tree, "folder", 0o555);
        let result = save(&tree, "folder/a", &before, "2");
        protect(&tree, "folder", 0o755);
        result.unwrap();
        assert_eq!(text(&tree, "folder/a"), "2");
    }

    #[test]
    fn links_stay_links_and_other_names_see_the_new_content() {
        let tree = Tree::new(&["folder/a = 1"]);
        tree.link("link", "folder/a");
        fs::hard_link(tree.at("folder/a"), tree.at("other")).unwrap();
        let number = fs::metadata(tree.at("other")).unwrap().ino();
        save(&tree, "link", &seen(&tree, "link"), "2").unwrap();
        assert!(tree.at("link").is_symlink());
        assert_eq!(text(&tree, "folder/a"), "2");
        assert_eq!(text(&tree, "other"), "2");
        assert_eq!(fs::metadata(tree.at("folder/a")).unwrap().ino(), number);
        tree.link("broken", "nowhere");
        tree.link("loop", "loop");
        for name in ["broken", "loop"] {
            let result = save(&tree, name, &seen(&tree, "other"), "3");
            assert!(matches!(result, Err(RewriteError::Untouched(_))), "{name}");
        }
    }

    #[test]
    fn nothing_waits_for_a_pipe() {
        let tree = Tree::new(&["a = 1"]);
        let pipe = tree.at("pipe");
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        assert!(made.unwrap().success());
        let result = save(&tree, "pipe", &seen(&tree, "a"), "2");
        assert!(matches!(
            result,
            Err(RewriteError::Untouched(ChangeError::Special))
        ));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn unusual_names_and_tags_are_kept() {
        use std::os::unix::ffi::OsStrExt as _;

        use rustix::fs::{XattrFlags, getxattr, setxattr};

        let tree = Tree::new(&[]);
        let long = "n".repeat(255);
        for name in [b"caf\xe9".as_slice(), long.as_bytes()] {
            let name = std::ffi::OsStr::from_bytes(name);
            let file = tree.path().as_path().join(name);
            fs::write(&file, "1").unwrap();
            let tagged = setxattr(&file, "user.tag", b"red", XattrFlags::empty()).is_ok();
            let path = AbsPath::parse(&file).unwrap();
            let before = read_file(&path, 10).unwrap().seen;
            rewrite(&path, &before, b"2").unwrap();
            assert_eq!(fs::read(&file).unwrap(), b"2");
            if tagged {
                let mut value = [0; 8];
                let length = getxattr(&file, "user.tag", &mut value[..]).unwrap();
                assert_eq!(&value[..length], b"red");
            }
        }
    }
}
