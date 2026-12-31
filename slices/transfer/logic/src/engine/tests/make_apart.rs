//! The same for what is special: stopping, closed folders, links, odd names and other
//! volumes. Two tests need a small volume, see below.

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::PathBuf;

use onyx_core::EntryName;
use onyx_fs::create_file;

use super::make::{making, put, request};
use super::*;
use crate::Make;

fn stopped(job: &TransferJob) -> Report {
    job.control.cancel();
    let Ok(Event::Finished(report)) = job.events.recv_blocking() else {
        panic!("no report");
    };
    assert!(report.cancelled);
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    report
}

#[test]
fn stopped_while_it_is_made_nothing_is_there() {
    let (tree, trash) = (Tree::new(&["to/"]), Tree::new(&[]));
    let (began, waiting) = std::sync::mpsc::channel();
    let make = Make::new(path(&tree, "a"), path(&tree, "to"), move |site| {
        put(site, "half", "ha")?;
        began.send(()).unwrap();
        while site.go_on().is_continue() {
            std::thread::yield_now();
        }
        Err("it was stopped".into())
    });
    let after = making(&tree, "to", &["b"]);
    let job = start(request([make, after]), Trash::new(Some(trash.path())));
    waiting.recv().unwrap();
    let report = stopped(&job);
    assert!(report.journal.is_empty());
    assert_eq!(tree.list(), ["to/"]);
}

#[test]
fn stopped_at_a_question_what_is_whole_stays() {
    let (tree, trash) = (Tree::new(&["to/b = old"]), Tree::new(&[]));
    let make = making(&tree, "to", &["a", "b", "c"]);
    let job = start(request([make]), Trash::new(Some(trash.path())));
    let question = job.events.recv_blocking().unwrap();
    let report = stopped(&job);
    drop(question);
    assert_eq!(tree.list(), ["to/", "to/a = new", "to/b = old"]);
    run_well(Request::Undo(report.journal), &trash);
    assert_eq!(tree.list(), ["to/", "to/b = old"]);
}

#[test]
fn closed_folders_take_nothing_and_the_rest_arrives() {
    let (tree, trash) = (Tree::new(&["to/f/closed/"]), Tree::new(&[]));
    tree.chmod("to", 0o500);
    let report = run(request([making(&tree, "to", &["a"])]), &trash, &[]);
    assert_eq!(report.problems.len(), 1);
    assert_eq!(report.problems[0].path, path(&tree, "to"));
    tree.chmod("to", 0o700);

    tree.chmod("to/f/closed", 0o500);
    let make = making(&tree, "to", &["f/a", "f/closed/b", "f/z"]);
    let report = run(request([make]), &trash, &[always(Choice::Merge)]);
    tree.chmod("to/f/closed", 0o700);
    // Not by its hidden name, which means nothing to anyone.
    assert_eq!(report.problems.len(), 1);
    assert_eq!(report.problems[0].path, path(&tree, "to/f/closed/b"));
    let after = [
        "to/",
        "to/f/",
        "to/f/a = new",
        "to/f/closed/",
        "to/f/z = new",
    ];
    assert_eq!(tree.list(), after);
}

/// The maker should not do that, but then it has to be told, and nothing may stay hidden.
#[test]
fn a_folder_that_locks_out_its_owner_is_named() {
    let (tree, trash) = (Tree::new(&["to/"]), Tree::new(&[]));
    let make = Make::new(path(&tree, "a"), path(&tree, "to"), |site| {
        put(site, "f/x", "1")?;
        let folder = site.folder().as_path().join("f");
        let closed = std::fs::Permissions::from_mode(0o500);
        #[allow(clippy::disallowed_methods, reason = "a folder made for this")]
        std::fs::set_permissions(folder, closed).map_err(|error| error.to_string())
    });
    let report = run(request([make]), &trash, &[]);
    assert_eq!(report.problems.len(), 1);
    assert_eq!(report.problems[0].path, path(&tree, "to/f"));
    assert_eq!(tree.list(), ["to/"]);
}

#[test]
fn links_arrive_as_they_are_and_none_is_followed() {
    let before = ["file = old", "folder/x = old", "to/"];
    let (tree, trash) = (Tree::new(&before), Tree::new(&[]));
    // A link to a folder is in the way of a folder with the same name.
    tree.link("to/folder", "../folder");
    let links = [
        ("to-file", "../file"),
        ("to-folder", "../folder"),
        ("broken", "nowhere"),
        ("loop", "loop"),
    ];
    let make = Make::new(path(&tree, "a"), path(&tree, "to"), move |site| {
        for (name, target) in links {
            symlink(target, site.folder().as_path().join(name)).unwrap();
        }
        put(site, "folder/x", "new")
    });
    let report = run(request([make]), &trash, &[once(Choice::Merge)]);
    // Nothing can be merged with a link, so that is no answer.
    assert_eq!(report.skipped, [path(&tree, "to/folder")]);
    let list = tree.list();
    for (name, target) in links {
        assert!(list.contains(&format!("to/{name} -> {target}")), "{list:?}");
    }
    assert!(list.contains(&"folder/x = old".into()));
    run_well(Request::Undo(report.journal), &trash);
    let left = ["file = old", "folder/", "folder/x = old", "to/"];
    assert_eq!(
        tree.list(),
        [&left[..], &["to/folder -> ../folder"]].concat()
    );
}

#[test]
fn any_name_arrives() {
    let (tree, trash) = (Tree::new(&[]), Tree::new(&[]));
    let names = [b"caf\xe9".to_vec(), vec![b'x'; 255]];
    let names = names.map(|name| EntryName::parse(OsStr::from_bytes(&name)).unwrap());
    let make = |names: [EntryName; 2]| {
        Make::new(path(&tree, "a"), tree.path(), move |site| {
            let mut paths = names.iter().map(|name| site.folder().join(name));
            paths
                .try_for_each(|path| create_file(&path))
                .map_err(|error| error.to_string())
        })
    };
    run_well(request([make(names.clone())]), &trash);
    assert!(
        names
            .iter()
            .all(|name| tree.path().join(name).as_path().exists())
    );
    let again = [always(Choice::KeepBoth)];
    let report = run(request([make(names)]), &trash, &again);
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    assert_eq!(tree.list().len(), 4);
}

/// A tree around a volume of a megabyte that is mounted at `small`. As in the tests of
/// `onyx-fs`, somebody has to give it:
///
/// ```sh
/// mkdir -p /tmp/around/small
/// unshare -Urm sh -c 'mount -t tmpfs -o size=1m none /tmp/around/small &&
///     ONYX_SMALL_VOLUME=/tmp/around/small cargo test -p onyx-transfer small_volume -- \
///     --ignored --test-threads 1'
/// ```
fn small_volume() -> AbsPath {
    let volume = std::env::var_os("ONYX_SMALL_VOLUME").expect("a volume, see above");
    AbsPath::parse(PathBuf::from(volume)).unwrap()
}

fn names_in(folder: &AbsPath) -> Vec<String> {
    let entries = std::fs::read_dir(folder.as_path()).unwrap();
    let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
    let mut names: Vec<_> = names.collect();
    names.sort();
    names
}

#[test]
#[ignore = "needs a volume, see above"]
fn a_small_volume_that_is_full_keeps_nothing() {
    let (volume, trash) = (small_volume(), Tree::new(&[]));
    let before = names_in(&volume);
    let make = Make::new(volume.clone(), volume.clone(), |site| {
        put(site, "small", "1")?;
        put(site, "large", &"x".repeat(2 << 20))
    });
    let report = run(request([make]), &trash, &[]);
    assert_eq!(report.problems.len(), 1, "{:?}", report.problems);
    assert_eq!(report.problems[0].reason.to_string(), "the drive is full");
    assert_eq!(names_in(&volume), before);
}

#[test]
#[ignore = "needs a volume, see above"]
fn a_small_volume_within_the_target_gets_copies() {
    let (volume, trash) = (small_volume(), Tree::new(&[]));
    let (around, before) = (volume.parent().unwrap(), names_in(&volume));
    let make = Make::new(volume.clone(), around.clone(), |site| {
        put(site, "small/arrived", "1")?;
        put(site, "small/folder/x", "2")
    });
    let report = run(request([make]), &trash, &[once(Choice::Merge)]);
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    assert_eq!(names_in(&around), ["small"]);
    let after = names_in(&volume);
    assert!(after.contains(&"arrived".into()) && after.contains(&"folder".into()));
    run_well(Request::Undo(report.journal), &trash);
    let mut left = names_in(&volume);
    // The volume has a trash of its own, which came with that.
    left.retain(|name| !name.starts_with(".Trash"));
    assert_eq!(left, before);
}
