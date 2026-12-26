//! Tests of throwing changes away. Whatever happens, no change is lost and no file is
//! missing afterwards.

use onyx_fs::create_file;

use super::*;
use crate::{Discard, Originals, Unwanted};

/// Originals that are empty files. Those with these names cannot be written.
fn empty(broken: &'static [&'static str]) -> Originals {
    Originals::new(move |paths| {
        let mut words = Vec::new();
        for path in paths {
            let name = path.name().unwrap();
            if broken.iter().any(|broken| name.as_os_str() == *broken) {
                words.push(format!("no original of {}", name.display()));
            } else {
                create_file(path).map_err(|error| error.to_string())?;
            }
        }
        if words.is_empty() {
            Ok(())
        } else {
            Err(words.join("\n"))
        }
    })
}

fn discard(files: Vec<Unwanted>, originals: Originals) -> Discard {
    Discard::new(NonEmpty::from_items(files).unwrap(), originals)
}

fn changed(tree: &Tree, names: &[&str]) -> Vec<Unwanted> {
    let paths = names.iter().map(|name| path(tree, name));
    paths.map(Unwanted::Changed).collect()
}

/// What failed, by name, and why.
fn problems(report: &Report) -> Vec<String> {
    let problems = report.problems.iter();
    let line = |problem: &Problem| {
        let name = problem.path.name().unwrap().display().to_string();
        format!("{name}: {}", problem.reason)
    };
    problems.map(line).collect()
}

#[test]
fn changes_go_to_the_trash_and_originals_come_back() {
    let (tree, trash) = (Tree::new(&["a = 1", "new = 2", "c = 3"]), Tree::new(&[]));
    let files = vec![
        Unwanted::Changed(path(&tree, "a")),
        Unwanted::New(path(&tree, "new")),
        Unwanted::Missing(path(&tree, "gone")),
    ];
    let before = tree.list();
    let request = Request::Discard(discard(files, empty(&[])));
    let report = run_well(request, &trash);
    let after = ["a = ", "c = 3", "gone = "];
    assert_eq!(tree.list(), after);
    #[cfg(target_os = "linux")]
    {
        let kept = trash.list();
        assert!(kept.contains(&"files/a = 1".into()), "{kept:?}");
        assert!(kept.contains(&"files/new = 2".into()), "{kept:?}");
        let undone = run_well(Request::Undo(report.journal), &trash);
        assert_eq!(tree.list(), before);
        run_well(Request::Undo(undone.journal), &trash);
        assert_eq!(tree.list(), after);
    }
    #[cfg(not(target_os = "linux"))]
    drop((report, before));
}

#[cfg(target_os = "linux")]
#[test]
fn a_change_without_an_original_stays() {
    let (tree, trash) = (Tree::new(&["a = 1", "b = 2"]), Tree::new(&[]));
    let files = changed(&tree, &["a", "b"]);
    let report = run(Request::Discard(discard(files, empty(&["a"]))), &trash, &[]);
    assert_eq!(problems(&report), ["a: no original of a"]);
    assert_eq!(tree.list(), ["a = 1", "b = "]);
    // Only the other one can be undone.
    run_well(Request::Undo(report.journal), &trash);
    assert_eq!(tree.list(), ["a = 1", "b = 2"]);

    // Something else was written there in the last moment. Both are kept.
    let late = Originals::new(|paths| {
        create_file(&paths[0]).unwrap();
        Err("a is there already".into())
    });
    let files = changed(&tree, &["a"]);
    let report = run(Request::Discard(discard(files, late)), &trash, &[]);
    assert_eq!(problems(&report), ["a: a is there already"]);
    assert_eq!(tree.list(), ["a = ", "b = 2"]);
    assert!(trash.list().contains(&"files/a = 1".into()));
}

#[test]
fn what_is_not_as_the_user_saw_it_is_left_alone() {
    let lines = ["a/new = 1", "b/new = 2", "c = 3", "d = 4"];
    let (tree, trash) = (Tree::new(&lines), Tree::new(&[]));
    let files = vec![
        Unwanted::Changed(path(&tree, "a")),
        Unwanted::New(path(&tree, "b")),
        Unwanted::Missing(path(&tree, "c")),
        // This one was deleted since, which comes to the same.
        Unwanted::Changed(path(&tree, "gone")),
        Unwanted::New(path(&tree, "never")),
    ];
    let report = run(Request::Discard(discard(files, empty(&[]))), &trash, &[]);
    let folder = "a folder is in its place";
    assert_eq!(
        problems(&report),
        [
            format!("a: {folder}"),
            format!("b: {folder}"),
            "c: there is already something with this name".into()
        ]
    );
    let left = ["a/", "a/new = 1", "b/", "b/new = 2", "c = 3", "d = 4"];
    assert_eq!(tree.list(), [&left[..], &["gone = "]].concat());
}

#[test]
fn a_cancelled_job_leaves_no_file_missing() {
    let lines: Vec<_> = (0..200).map(|number| format!("{number} = old")).collect();
    let lines: Vec<_> = lines.iter().map(String::as_str).collect();
    let (tree, trash) = (Tree::new(&lines), Tree::new(&[]));
    let names: Vec<_> = (0..200).map(|number| number.to_string()).collect();
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    let request = Request::Discard(discard(changed(&tree, &names), empty(&[])));
    let job = start(request, Trash::new(Some(trash.path())));
    // Told after the first file.
    let _ = job.progress.recv_blocking();
    job.control.cancel();
    let Ok(Event::Finished(report)) = job.events.recv_blocking() else {
        panic!("the job broke down");
    };
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    let left = tree.list();
    assert_eq!(left.len(), 200);
    let old = left.iter().filter(|line| line.ends_with("= old")).count();
    assert_eq!(report.cancelled, old > 0);
}

#[cfg(target_os = "linux")]
#[test]
fn without_a_trash_nothing_happens_until_the_user_agrees() {
    let (tree, trash) = (Tree::new(&["a = 1", "new = 2"]), Tree::new(&[]));
    // Nothing can be put in there.
    trash.write("files", "in the way");
    let files = vec![
        Unwanted::Changed(path(&tree, "a")),
        Unwanted::New(path(&tree, "new")),
        Unwanted::Missing(path(&tree, "gone")),
    ];
    let wanted = discard(files, empty(&[]));
    let report = run(Request::Discard(wanted.clone()), &trash, &[]);
    assert_eq!(tree.list(), ["a = 1", "gone = ", "new = 2"]);
    let left = NonEmpty::from_items(report.without_trash().cloned()).unwrap();
    assert_eq!(left, paths(&tree, &["a", "new"]));

    let rest = wanted.only(&left).unwrap();
    assert_eq!(rest.paths().count(), 2);
    let report = run_well(Request::Discard(rest.for_good()), &trash);
    assert_eq!(tree.list(), ["a = ", "gone = "]);
    // Undoing could only take the originals away.
    assert!(report.journal.is_empty());
    assert_eq!(wanted.only(&paths(&tree, &["b"])), None);
}

#[cfg(unix)]
#[test]
fn a_locked_folder_keeps_its_file_and_the_others_go_on() {
    let (tree, trash) = (Tree::new(&["a = 1", "in/b = 2"]), Tree::new(&[]));
    tree.chmod("in", 0o500);
    for wanted in [
        discard(changed(&tree, &["in/b", "a"]), empty(&[])),
        discard(changed(&tree, &["in/b", "a"]), empty(&[])).for_good(),
    ] {
        tree.write("a", "1");
        let report = run(Request::Discard(wanted), &trash, &[]);
        assert_eq!(report.problems.len(), 1, "{:?}", report.problems);
        assert_eq!(tree.list(), ["a = ", "in/", "in/b = 2"]);
    }
    tree.chmod("in", 0o700);
}

#[cfg(unix)]
#[test]
fn links_go_themselves_and_never_what_they_lead_to() {
    for fate in [std::convert::identity, Discard::for_good] {
        let (tree, trash) = (Tree::new(&["file = 1", "folder/x = 2"]), Tree::new(&[]));
        let links = ["to-file", "to-folder", "broken", "loop"];
        for (link, target) in links.iter().zip(["file", "folder", "nowhere", "loop"]) {
            tree.link(link, target);
        }
        let wanted = fate(discard(changed(&tree, &links), empty(&[])));
        run_well(Request::Discard(wanted), &trash);
        for link in links {
            assert!(tree.at(link).symlink_metadata().unwrap().is_file());
        }
        let list = tree.list();
        assert!(list.contains(&"file = 1".into()) && list.contains(&"folder/x = 2".into()));
    }
}

#[cfg(target_os = "linux")]
#[test]
fn any_name_works() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt as _;

    use onyx_core::EntryName;

    let (tree, trash) = (Tree::new(&[]), Tree::new(&[]));
    let names = [b"caf\xe9".to_vec(), vec![b'x'; 255]];
    let paths = names.map(|name| {
        let name = EntryName::parse(OsStr::from_bytes(&name)).unwrap();
        tree.path().join(&name)
    });
    for path in &paths {
        create_file(path).unwrap();
    }
    let files = paths.iter().cloned().map(Unwanted::Changed).collect();
    let report = run_well(Request::Discard(discard(files, empty(&[]))), &trash);
    run_well(Request::Undo(report.journal), &trash);
    assert!(paths.iter().all(|path| path.as_path().exists()));
}
