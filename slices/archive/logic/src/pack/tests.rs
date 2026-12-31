//! Makes archives, and has them read by our own helper and by the usual programs.

#[cfg(unix)]
use std::process::{Command, Stdio};

use onyx_testkit::Tree;

use super::*;
use crate::extract::extract_with;
use crate::testing::helper_program;
use crate::watcher::Watcher;
use crate::{Password, Room, Source, Strength, Take, Top};

#[derive(Default)]
struct Notes {
    expected: (u64, u64),
    done: (u64, u64),
    problems: Vec<String>,
    stop_after: Option<Cell<u32>>,
    /// Told when so many bytes were read.
    meanwhile: Option<Box<dyn FnOnce()>>,
}

impl Packer for Notes {
    fn go_on(&self) -> ControlFlow<()> {
        match &self.stop_after {
            Some(left) if left.get() == 0 => ControlFlow::Break(()),
            Some(left) => {
                left.set(left.get() - 1);
                ControlFlow::Continue(())
            }
            None => ControlFlow::Continue(()),
        }
    }

    fn expect(&mut self, things: u64, bytes: u64) {
        self.expected = (things, bytes);
    }

    fn done(&mut self, _: &AbsPath, things: u64, bytes: u64) {
        self.done.0 += things;
        self.done.1 += bytes;
        if bytes > 0
            && let Some(meanwhile) = self.meanwhile.take()
        {
            meanwhile();
        }
    }

    fn problem(&mut self, words: String) {
        self.problems.push(words);
    }
}

/// Unpacks with one password.
struct Unpacker(Option<Password>, Vec<String>);

impl Watcher for Unpacker {
    fn go_on(&self) -> ControlFlow<()> {
        ControlFlow::Continue(())
    }
    fn read(&mut self, _: u64, _: &AbsPath) {}
    fn problem(&mut self, words: String) {
        self.1.push(words);
    }
    fn accepts(&mut self, _: onyx_core::ByteSize) -> bool {
        true
    }
    fn password(&mut self, _: bool) -> Option<Password> {
        self.0.take()
    }
}

const RIGHT: &str = "größe 1";

fn shapes() -> [Shape; 6] {
    let password = || Some(Password::new(RIGHT.into()));
    [
        Shape::Zip { password: None },
        Shape::TarZstd,
        Shape::TarGzip,
        Shape::SevenZip { password: None },
        Shape::Zip {
            password: password(),
        },
        Shape::SevenZip {
            password: password(),
        },
    ]
}

fn at(tree: &Tree, name: &str) -> AbsPath {
    AbsPath::parse(tree.at(name)).unwrap()
}

/// Something of everything, in `in/photos`.
fn sample() -> Tree {
    let tree = Tree::new(&["in/photos/empty/", "out/", "done/", "work/", "made/"]);
    tree.write("in/photos/a.txt", "alpha");
    tree.write("in/photos/größe/none", "");
    let long: Vec<_> = (0..200_000_u32).flat_map(u32::to_le_bytes).collect();
    tree.write_bytes("in/photos/größe/long", &long);
    for number in 0..300 {
        tree.write(&format!("in/photos/many/{number}"), &number.to_string());
    }
    #[cfg(unix)]
    {
        tree.link("in/photos/link", "größe/long");
        tree.link("in/photos/nowhere", "../../../nothing");
        tree.chmod("in/photos/a.txt", 0o750);
    }
    tree
}

fn make(
    tree: &Tree,
    shape: &Shape,
    strength: Strength,
    notes: &mut Notes,
) -> Result<AbsPath, PackError> {
    let file = at(tree, &format!("made/photos{}", shape.ending()));
    let recipe = Recipe {
        shape: shape.clone(),
        strength,
    };
    let items = NonEmpty::one(at(tree, "in/photos"));
    pack(&items, &file, &at(tree, "work"), &recipe, notes).map(|()| file)
}

/// What is below a folder, with the time and the permissions of files.
fn below(tree: &Tree, folder: &str) -> Vec<String> {
    let start = format!("{folder}/");
    let list = tree.list().into_iter();
    let list = list.filter_map(|line| Some(line.strip_prefix(&start)?.to_owned()));
    list.filter(|line| !line.is_empty()).collect()
}

#[test]
fn what_goes_in_comes_out() {
    for shape in shapes() {
        for strength in [Strength::Fast, Strength::Normal, Strength::Small] {
            let tree = sample();
            let mut notes = Notes::default();
            let archive = make(&tree, &shape, strength, &mut notes).unwrap();
            assert_eq!(notes.problems, Vec::<String>::new());
            assert_eq!(notes.done, notes.expected, "{}", shape.ending());
            let room = Room {
                finished: &at(&tree, "done"),
                workshop: &at(&tree, "work"),
            };
            let mut unpacker = Unpacker(Some(Password::new(RIGHT.into())), Vec::new());
            extract_with(
                &helper_program(),
                Source::from(&archive),
                Take::All(Top::AsNeeded),
                room,
                &mut unpacker,
            )
            .unwrap();
            let mut wanted = below(&tree, "in");
            let mut found = below(&tree, "done");
            // Such a link is not unpacked, wherever it comes from.
            let is_out = |line: &String| line.contains("nowhere");
            assert_eq!(found.iter().filter(|line| is_out(line)).count(), 0);
            wanted.retain(|line| !is_out(line));
            wanted.sort();
            found.sort();
            assert!(wanted == found, "{}", shape.ending());
            let modified = |name: &str| {
                let modified = std::fs::metadata(tree.at(name))
                    .unwrap()
                    .modified()
                    .unwrap();
                modified
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs()
            };
            assert_eq!(modified("in/photos/a.txt"), modified("done/photos/a.txt"));
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt as _;
                let look = std::fs::metadata(tree.at("done/photos/a.txt")).unwrap();
                assert_eq!(look.permissions().mode() & 0o777, 0o750);
            }
        }
    }
}

/// Whether the usual programs agree. Those that are missing are passed over.
#[cfg(unix)]
#[test]
#[expect(clippy::disallowed_methods, reason = "only in the folder of the test")]
fn other_programs_read_it() {
    for shape in shapes() {
        let tree = sample();
        let archive = make(&tree, &shape, Strength::Normal, &mut Notes::default()).unwrap();
        let archive = archive.as_path().to_str().unwrap().to_owned();
        let password = format!("-p{RIGHT}");
        let programs: &[&[&str]] = match &shape {
            Shape::Zip { password: None } => &[&["unzip", "-q", &archive], &["7z", "x", &archive]],
            Shape::TarZstd | Shape::TarGzip => &[&["tar", "xf", &archive]],
            Shape::SevenZip { password: None } => &[&["7z", "x", &archive]],
            Shape::Zip { .. } | Shape::SevenZip { .. } => &[&["7z", "x", &password, &archive]],
        };
        for (number, program) in programs.iter().enumerate() {
            let folder = format!("out/{number}");
            std::fs::create_dir(tree.at(&folder)).unwrap();
            let run = Command::new(program[0])
                .args(&program[1..])
                .current_dir(tree.at(&folder))
                .stdin(Stdio::null())
                .output();
            let Ok(run) = run else {
                println!("{} is not installed", program[0]);
                continue;
            };
            let words = String::from_utf8_lossy(&run.stderr);
            // 7z makes no link that leads out.
            let mut wanted = below(&tree, "in");
            let mut found = below(&tree, &folder);
            if program[0] == "7z" {
                for list in [&mut wanted, &mut found] {
                    list.retain(|line| !line.contains("nowhere"));
                }
            } else {
                assert!(run.status.success(), "{program:?}: {words}");
            }
            wanted.sort();
            found.sort();
            assert!(wanted == found, "{program:?}: {words}");
        }
    }
}

mod trouble;
