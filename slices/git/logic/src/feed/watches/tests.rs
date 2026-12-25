//! Tests of which folders are watched on Linux.

use std::sync::mpsc::channel;
use std::time::Duration;

use onyx_testkit::Repo;

use super::*;
use crate::Git;
use crate::feed::places::Data;

/// The folders that are watched one by one, from the top of the repository.
fn watched(watches: &Watches, root: &AbsPath) -> Vec<String> {
    let folders = watches.folders.iter();
    let names = folders.map(|folder| folder.as_path().strip_prefix(root.as_path()).unwrap());
    let mut names: Vec<_> = names
        .map(|name| name.to_str().unwrap().to_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn only_folders_that_count_are_watched() {
    let repo = Repo::new();
    repo.write(".gitignore", "/target\n");
    repo.write("src/deep/a", "");
    repo.commit("First");
    for file in ["target/debug/a", "new/er/a", "other/a"] {
        repo.write(file, "");
    }
    repo.git(&["init", "--quiet", "other"]);
    let git = Git::find().unwrap().with_users_settings(repo.settings());
    let control = Control::default();
    let repository = Repository::around(&repo.path(), &git, &control).unwrap();
    let repository = repository.unwrap();
    let root = repository.root().clone();
    let places = Places {
        root: root.clone(),
        data: Some(Data {
            own: inside(&root, ".git"),
            shared: inside(&root, ".git"),
        }),
    };
    let (signals, inbox) = channel();
    let mut watches = Watches::start(Way::Single, places, signals);
    assert!(!watches.are_complete());
    watches.update(&repository, &control).unwrap();
    assert_eq!(
        watched(&watches, &root),
        ["", "new", "new/er", "src", "src/deep"]
    );
    assert!(watches.are_complete());
    assert!(watches.depend_on(&root.as_path().join("src")));
    assert!(!watches.depend_on(&root.as_path().join("src/deep/a")));

    // From now on another one is ignored, and one that counted is gone.
    repo.write(".gitignore", "/new\n/target\n");
    repo.rename("src/deep", "target/deep");
    watches.forget(&root.as_path().join("src/deep"));
    watches.update(&repository, &control).unwrap();
    assert_eq!(watched(&watches, &root), ["", "src"]);

    // The folder that was moved is no longer watched, although it still exists.
    while inbox.try_recv().is_ok() {}
    repo.write("target/deep/b", "");
    repo.write("last", "");
    let mut reported = Vec::new();
    while reported.last().is_none_or(|path: &String| path != "last") {
        let signal = inbox.recv_timeout(Duration::from_secs(20)).unwrap();
        if let Signal::Entry(path) = signal {
            let name = path.strip_prefix(root.as_path()).unwrap();
            reported.push(name.to_str().unwrap().to_owned());
        }
    }
    assert_eq!(reported, ["last"]);

    // Too many at once.
    for number in 0..=MOST_NEW {
        repo.write(&format!("many/{number}/a"), "");
    }
    watches.update(&repository, &control).unwrap();
    assert!(!watches.are_complete());
}
