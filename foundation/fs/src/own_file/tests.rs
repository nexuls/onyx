//! Tests with files in temporary folders.

use super::*;

fn folder() -> (tempfile::TempDir, AbsPath) {
    let folder = tempfile::tempdir().unwrap();
    let file = AbsPath::parse(folder.path().join("a/b/settings.json")).unwrap();
    (folder, file)
}

fn content(path: impl AsRef<Path>) -> String {
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn saving_creates_the_folder_and_replaces_the_content() {
    let (_folder, file) = folder();
    save(&file, b"one").unwrap();
    save(&file, b"two").unwrap();
    assert_eq!(content(file.as_path()), "two");
    let entries = file.as_path().parent().unwrap().read_dir().unwrap().count();
    assert_eq!(entries, 1, "no temporary files are left");
    remove(&file).unwrap();
    remove(&file).unwrap();
    assert!(!file.as_path().exists());
}

#[cfg(unix)]
#[test]
fn what_is_cached_is_for_the_user_only() {
    use std::os::unix::fs::PermissionsExt as _;

    let (_folder, file) = folder();
    save_cached(&file, b"one").unwrap();
    save_cached(&file, b"two").unwrap();
    assert_eq!(content(file.as_path()), "two");
    let mode = |path: &Path| path.metadata().unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(file.as_path()), 0o600);
    assert_eq!(mode(file.as_path().parent().unwrap()), 0o700);
}

#[test]
fn a_full_cache_loses_what_was_not_used_for_longest() {
    let folder = tempfile::tempdir().unwrap();
    let hour = Duration::from_secs(3600);
    let now = std::time::SystemTime::now();
    for (name, hours) in [
        ("a.pdf", 1),
        ("b.pdf", 2),
        ("c.pdf", 3),
        ("d.pdf", 50),
        ("e", 60),
    ] {
        let path = AbsPath::parse(folder.path().join(name)).unwrap();
        save_cached(&path, b"1234").unwrap();
        let file = std::fs::File::options().write(true).open(path.as_path());
        let file = file.unwrap();
        file.set_modified(now - hour * hours).unwrap();
    }
    let left = |room| {
        let path = AbsPath::parse(folder.path()).unwrap();
        tidy_cached(&path, "pdf", room, hour * 48).unwrap();
        let names = folder.path().read_dir().unwrap();
        let names = names.map(|it| it.unwrap().file_name().into_string().unwrap());
        let mut names: Vec<_> = names.collect();
        names.sort();
        names
    };
    assert_eq!(left(100), ["a.pdf", "b.pdf", "c.pdf", "e"]);
    assert_eq!(left(8), ["a.pdf", "b.pdf", "e"]);
}

#[cfg(unix)]
#[test]
fn only_old_folders_of_our_own_are_swept_away() {
    let (folder, _) = folder();
    let old = std::time::SystemTime::now() - Duration::from_secs(3600);
    for name in ["our-old/a", "our-new/a", "old/a"] {
        save(&AbsPath::parse(folder.path().join(name)).unwrap(), b"1").unwrap();
    }
    std::os::unix::fs::symlink(folder.path().join("old"), folder.path().join("our-link")).unwrap();
    for name in ["our-old", "old"] {
        let file = std::fs::File::open(folder.path().join(name)).unwrap();
        file.set_modified(old).unwrap();
    }
    sweep_temporary(folder.path(), "our-", Duration::from_secs(60));
    let is_there = |name| folder.path().join(name).exists();
    assert!(!is_there("our-old") && is_there("our-new"));
    assert!(is_there("old/a") && is_there("our-link"));
}

#[test]
fn copies_never_replace_each_other() {
    let (_folder, file) = folder();
    save(&file, b"first").unwrap();
    let one = keep_copy(&file).unwrap();
    save(&file, b"second").unwrap();
    let two = keep_copy(&file).unwrap();
    assert_eq!(
        (content(one).as_str(), content(two).as_str()),
        ("first", "second")
    );
    assert_eq!(content(file.as_path()), "second");
}

#[cfg(unix)]
#[test]
fn a_link_stays_a_link() {
    let (folder, file) = folder();
    save(&file, b"old").unwrap();
    let link = folder.path().join("link.json");
    std::os::unix::fs::symlink(file.as_path(), &link).unwrap();

    save(&AbsPath::parse(&link).unwrap(), b"new").unwrap();
    assert!(link.is_symlink());
    assert_eq!(content(file.as_path()), "new");
}
