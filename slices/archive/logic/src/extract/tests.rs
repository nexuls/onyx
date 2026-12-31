//! Whole archives, unpacked into temporary folders. There is one for each trick in the
//! plan of M8.

use onyx_testkit::Tree;
use tar::EntryType;
use zip::write::SimpleFileOptions;

use super::*;
use crate::Password;
use crate::testing::{self, Hidden, header, helper_program};

mod chosen;

#[derive(Default)]
struct Notes {
    problems: Vec<String>,
    read: u64,
    /// How often to go on.
    stop_after: Option<std::cell::Cell<u32>>,
    /// The last one is given first.
    passwords: Vec<String>,
}

impl Watcher for Notes {
    fn go_on(&self) -> ControlFlow<()> {
        let Some(left) = &self.stop_after else {
            return ControlFlow::Continue(());
        };
        if left.get() == 0 {
            return ControlFlow::Break(());
        }
        left.set(left.get() - 1);
        ControlFlow::Continue(())
    }

    fn read(&mut self, bytes: u64, _: &AbsPath) {
        self.read += bytes;
    }

    fn problem(&mut self, words: String) {
        self.problems.push(words);
    }

    fn accepts(&mut self, _: ByteSize) -> bool {
        false
    }

    fn password(&mut self, _: bool) -> Option<Password> {
        self.passwords.pop().map(Password::new)
    }
}

struct Done {
    tree: Tree,
    notes: Notes,
    result: Result<(), UnpackError>,
}

impl Done {
    /// Everything finished, without the folder that it is in.
    fn list(&self) -> Vec<String> {
        let list = self.tree.list().into_iter();
        list.filter_map(|line| Some(line.strip_prefix("done/")?.to_owned()))
            .filter(|line| !line.is_empty())
            .collect()
    }
}

fn run(bytes: &[u8], top: Top, mut notes: Notes) -> Done {
    let tree = Tree::new(&["done/", "work/"]);
    tree.write_bytes("photos.tar.gz", bytes);
    let path = |name| AbsPath::parse(tree.at(name)).unwrap();
    let (finished, workshop) = (&path("done"), &path("work"));
    let result = extract_with(
        &helper_program(),
        Source::from(&path("photos.tar.gz")),
        Take::All(top),
        Room { finished, workshop },
        &mut notes,
    );
    Done {
        tree,
        notes,
        result,
    }
}

fn extract(bytes: &[u8]) -> Done {
    let done = run(bytes, Top::AsNeeded, Notes::default());
    assert!(done.result.is_ok(), "{:?}", done.result);
    done
}

/// A tar of these: kind, name, and content or target.
fn tar(things: &[(EntryType, &str, &str)]) -> Vec<u8> {
    let mut tar = tar::Builder::new(Vec::new());
    for (kind, name, more) in things {
        let is_link = matches!(kind, EntryType::Symlink | EntryType::Link);
        let content = if is_link { "" } else { more };
        let mut header = header(*kind, content.len(), 0o755);
        // The library would not write some of these.
        let field = &mut header.as_mut_bytes()[..100];
        field[..name.len()].copy_from_slice(name.as_bytes());
        if is_link {
            header.as_mut_bytes()[157..157 + more.len()].copy_from_slice(more.as_bytes());
        }
        header.set_cksum();
        tar.append(&header, content.as_bytes()).unwrap();
    }
    tar.into_inner().unwrap()
}

const FILE: EntryType = EntryType::Regular;
#[cfg(unix)]
const LINK: EntryType = EntryType::Symlink;

#[test]
fn many_things_get_a_folder_and_one_does_not() {
    let many = extract(&testing::tar());
    let list = many.list();
    assert_eq!(list[0], "photos/");
    assert!(list.contains(&"photos/a.txt = alpha".into()), "{list:?}");
    assert!(many.notes.problems.is_empty(), "{:?}", many.notes.problems);
    assert!(many.notes.read > 0);
    let one = tar(&[(FILE, "docs/a", "1"), (FILE, "docs/b/c", "2")]);
    let wanted = ["docs/", "docs/a = 1", "docs/b/", "docs/b/c = 2"];
    assert_eq!(extract(&one).list(), wanted);
    let folder = run(&one, Top::Folder, Notes::default()).list();
    assert_eq!(folder[..2], ["photos/", "photos/docs/"]);
}

#[cfg(unix)]
#[test]
fn dates_permissions_and_links_are_kept() {
    use std::os::unix::fs::PermissionsExt as _;

    let zip = testing::zip(SimpleFileOptions::default());
    for bytes in [testing::tar(), testing::seven(None), zip.clone()] {
        let done = extract(&bytes);
        let list = done.list();
        assert!(
            list.contains(&"photos/docs/link -> ../a.txt".into()),
            "{list:?}"
        );
        let look = |name: &str| std::fs::metadata(done.tree.at("done/photos").join(name)).unwrap();
        let mode = |name| look(name).permissions().mode() & 0o777;
        assert_eq!(mode("docs/größe.bin"), 0o600);
        assert_eq!(mode("docs/run.sh") & 0o100, 0o100);
        assert_eq!(look("docs/größe.bin").len(), testing::LONG as u64);
        if bytes != zip {
            for name in ["a.txt", "docs"] {
                let modified = look(name).modified().unwrap();
                let since = modified.duration_since(std::time::UNIX_EPOCH).unwrap();
                assert_eq!(since.as_secs(), testing::NOON, "{name}");
            }
        }
    }
}

#[cfg(unix)]
#[test]
fn nothing_leads_out_of_the_folder() {
    let done = extract(&tar(&[
        (FILE, "d/good", "1"),
        (FILE, "../evil", "x"),
        (LINK, "d/up", "../.."),
        (LINK, "d/etc", "/etc"),
        // First the link, then a file through it.
        (LINK, "d/way", "../d"),
        (FILE, "d/way/through", "2"),
        (EntryType::Link, "d/same", "d/good"),
        (EntryType::Link, "d/other", "../evil"),
        (EntryType::Link, "d/gone", "d/nothing"),
        (EntryType::Fifo, "d/pipe", ""),
        (FILE, "d/good", "again"),
    ]));
    let wanted = [
        "d/",
        "d/good = 1",
        "d/same = 1",
        "d/way/",
        "d/way/through = 2",
    ];
    assert_eq!(done.list(), wanted);
    let mut problems = done.notes.problems.clone();
    problems.sort();
    let left_out = |name: &str, why: &str| format!("“{name}” was left out: {why}");
    let twice = "the name is in the archive twice";
    let out = "it leads out of the archive";
    assert_eq!(
        problems,
        [
            left_out("../evil", "its path goes up to other folders"),
            left_out("d/etc", out),
            left_out("d/gone", "it is no longer there"),
            left_out("d/good", twice),
            left_out("d/other", "its path goes up to other folders"),
            left_out("d/pipe", "it is a device or a pipe"),
            left_out("d/up", out),
            left_out("d/way", twice),
        ]
    );
    assert!(!done.tree.at("evil").exists());
}

#[test]
fn a_damaged_archive_gives_what_is_whole() {
    let mut bytes = testing::tar();
    let end = bytes.len() - 600_000;
    bytes.truncate(end);
    let done = extract(&bytes);
    let list = done.list();
    assert!(list.contains(&"photos/a.txt = alpha".into()), "{list:?}");
    assert!(!list.iter().any(|line| line.contains("größe")), "{list:?}");
    assert!(done.notes.problems[0].contains("größe.bin” was left out: it is damaged"));
    let nothing = run(b"no archive", Top::AsNeeded, Notes::default());
    assert!(matches!(nothing.result, Err(UnpackError::Read(_))));
}

#[test]
fn a_password_is_asked_for_until_it_fits() {
    let with = |passwords: &[&str]| Notes {
        passwords: passwords.iter().map(ToString::to_string).collect(),
        ..Notes::default()
    };
    for hidden in [Hidden::Content, Hidden::NamesToo] {
        let bytes = testing::seven(Some(("right", hidden)));
        let done = run(&bytes, Top::Folder, with(&["right", "wrong"]));
        assert!(done.result.is_ok(), "{:?}", done.result);
        assert!(done.list().contains(&"photos/a.txt = alpha".into()));
        assert!(done.notes.problems.is_empty(), "{:?}", done.notes.problems);
        let done = run(&bytes, Top::Folder, with(&["wrong"]));
        let error = done.result.as_ref().unwrap_err().to_string();
        assert_eq!(error, "the archive is protected with a password");
        assert_eq!(done.list(), Vec::<String>::new());
    }
}

#[test]
fn progress_ends_at_the_size_of_the_archive() {
    let zip = testing::zip(SimpleFileOptions::default());
    for bytes in [testing::tar(), testing::seven(None), zip] {
        let done = run(&bytes, Top::Folder, Notes::default());
        assert_eq!(done.notes.read, bytes.len() as u64);
    }
}

#[test]
fn it_stops_where_it_is_told_to() {
    for steps in [0, 1, 4, 8] {
        let notes = Notes {
            stop_after: Some(steps.into()),
            ..Notes::default()
        };
        let done = run(&testing::tar(), Top::AsNeeded, notes);
        let stopped = matches!(done.result, Err(UnpackError::Read(ReadError::Stopped)));
        assert!(stopped, "{:?}", done.result);
        assert_eq!(done.list(), Vec::<String>::new());
    }
}

#[test]
fn a_bomb_is_not_unpacked_without_a_yes() {
    let tree = Tree::new(&["into/"]);
    tree.write_bytes("a", &testing::tar());
    let path = |name| AbsPath::parse(tree.at(name)).unwrap();
    let program = helper_program();
    let wish = Wish::Content;
    let reading = Reading::with(&program, &path("a"), wish, None, None, &|| false).unwrap();
    let mut notes = Notes::default();
    let result = unpack(
        reading,
        &path("into"),
        None,
        Limits::low(1000),
        None,
        &mut notes,
    );
    assert!(matches!(result, Err(UnpackError::TooMuch)), "{result:?}");
}

#[test]
fn the_folder_is_named_after_the_archive() {
    let root = AbsPath::parse(std::env::temp_dir()).unwrap();
    for (name, wanted) in [
        ("photos.zip", "photos"),
        ("photos.TAR.gz", "photos"),
        ("v1.0.tar.zst", "v1.0"),
        ("photos", "photos"),
        (".tar", ".tar"),
    ] {
        let archive = root.join(&EntryName::parse(name).unwrap());
        assert_eq!(stem(&archive), EntryName::parse(wanted).ok(), "{name}");
    }
}
