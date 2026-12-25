//! Tests on a volume of its own: another one than the temporary folder, small,
//! and perhaps with fewer abilities.
//!
//! A test cannot mount a volume, so they are ignored unless someone gives them
//! one of about a megabyte. With no more rights than usual:
//!
//! ```sh
//! mkdir -p /tmp/small
//! unshare -Urm sh -c 'mount -t tmpfs -o size=1m none /tmp/small &&
//!     ONYX_SMALL_VOLUME=/tmp/small cargo test -p onyx-fs --test volume -- --ignored --test-threads 1'
//! ```

#![cfg(target_os = "linux")]
#![allow(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    reason = "prepares and cleans the volume that was given to it"
)]

use std::fs;
use std::ops::ControlFlow;
use std::path::PathBuf;

use onyx_core::AbsPath;
use onyx_fs::{
    ChangeError, Copying, RewriteError, Trash, copy_file, create_folder, read_file, rename,
    rewrite, write_new,
};
use onyx_testkit::Tree;

/// A new folder on the volume.
struct Volume(PathBuf);

impl Volume {
    fn new(name: &str) -> Self {
        let volume = std::env::var_os("ONYX_SMALL_VOLUME").expect("a volume, see the top");
        let folder = PathBuf::from(volume).join(name);
        fs::create_dir(&folder).unwrap();
        Self(folder)
    }

    fn at(&self, name: &str) -> AbsPath {
        AbsPath::parse(self.0.join(name)).unwrap()
    }

    fn count(&self) -> usize {
        fs::read_dir(&self.0).unwrap().count()
    }
}

impl Drop for Volume {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn path(tree: &Tree, name: &str) -> AbsPath {
    AbsPath::parse(tree.at(name)).unwrap()
}

#[test]
#[ignore = "needs a volume, see the top"]
fn a_full_drive_leaves_no_part() {
    let (tree, volume) = (Tree::new(&[]), Volume::new("full"));
    tree.write("large", &"x".repeat(8 << 20));
    let mut go_on = |_| ControlFlow::Continue(());
    let result = copy_file(
        &path(&tree, "large"),
        &volume.at("large"),
        Copying::ToRemove,
        &mut go_on,
    );
    assert!(matches!(result, Err(ChangeError::Full)), "{result:?}");
    assert_eq!(volume.count(), 0);
    assert!(tree.at("large").exists());
}

#[test]
#[ignore = "needs a volume, see the top"]
fn files_can_be_copied_but_not_renamed_to_another_volume() {
    let (tree, volume) = (Tree::new(&["a = text"]), Volume::new("copy"));
    let result = rename(&path(&tree, "a"), &volume.at("a"));
    assert!(
        matches!(result, Err(ChangeError::OtherVolume)),
        "{result:?}"
    );
    let mut go_on = |_| ControlFlow::Continue(());
    let copied = copy_file(
        &path(&tree, "a"),
        &volume.at("a"),
        Copying::ToRemove,
        &mut go_on,
    );
    println!("kept all: {}", copied.unwrap().kept_all);
    assert_eq!(fs::read_to_string(volume.0.join("a")).unwrap(), "text");
}

#[test]
#[ignore = "needs a volume, see the top"]
fn names_are_never_taken_twice() {
    let volume = Volume::new("names");
    fs::write(volume.0.join("a"), "1").unwrap();
    fs::write(volume.0.join("b"), "2").unwrap();
    create_folder(&volume.at("folder")).unwrap();
    for (from, to) in [("a", "b"), ("folder", "b"), ("a", "folder")] {
        let result = rename(&volume.at(from), &volume.at(to));
        assert!(matches!(result, Err(ChangeError::Exists)), "{result:?}");
    }
    rename(&volume.at("a"), &volume.at("A")).unwrap();
    rename(&volume.at("folder"), &volume.at("new")).unwrap();
    let mut names: Vec<_> = fs::read_dir(&volume.0)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, ["A", "b", "new"]);
}

#[test]
#[ignore = "needs a volume, see the top"]
fn the_volume_has_its_own_trash() {
    let (tree, volume) = (Tree::new(&[]), Volume::new("trash"));
    let trash = Trash::new(Some(path(&tree, "home")));
    fs::write(volume.0.join("a"), "text").unwrap();
    let item = trash.put(&volume.at("a")).unwrap().unwrap();
    assert_eq!(volume.count(), 0);
    assert!(!tree.at("home").exists());
    item.restore().unwrap();
    assert_eq!(fs::read_to_string(volume.0.join("a")).unwrap(), "text");
}

#[test]
#[ignore = "needs a volume, see the top"]
fn saving_on_a_full_drive_keeps_the_old_content() {
    let volume = Volume::new("saving");
    let file = volume.at("a");
    let before = write_new(&file, &vec![b'a'; 300 << 10]).unwrap();
    let result = rewrite(&file, &before, &vec![b'b'; 2 << 20]);
    assert!(matches!(
        result,
        Err(RewriteError::Untouched(ChangeError::Full))
    ));
    let result = write_new(&volume.at("b"), &vec![b'b'; 2 << 20]);
    assert!(matches!(result, Err(ChangeError::Full)));
    assert!(before.is_current(&file).unwrap());
    assert_eq!(volume.count(), 1);
    rewrite(&file, &before, b"short").unwrap();
    assert_eq!(read_file(&file, 10).unwrap().bytes, b"short");
    assert_eq!(volume.count(), 1);
}
