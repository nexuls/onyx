//! Reads real archives, to see how long it takes and whether everything is understood.
//! Only `into=` writes: it unpacks into an empty folder.
//!
//! `cargo run --release -p onyx-archive --example read_archive -- list|content|into=folder [password=…] a.zip b.7z`

use std::ops::ControlFlow;
use std::time::Instant;

use onyx_archive::{Contents, Found, Kind, Password, Reading, Room, Top, Watcher, Wish, extract};
use onyx_core::{AbsPath, ByteSize, EntryName};

type Failure = Box<dyn std::error::Error>;

fn main() -> Result<(), Failure> {
    if onyx_archive::is_helper() {
        onyx_archive::serve();
        return Ok(());
    }
    let mut arguments = std::env::args().skip(1);
    let wish = arguments.next().unwrap_or_default();
    let mut password = None;
    for argument in arguments {
        if let Some(text) = argument.strip_prefix("password=") {
            password = Some(Password::new(text.to_owned()));
            continue;
        }
        let path = AbsPath::parse(std::path::absolute(&argument)?)?;
        let start = Instant::now();
        let result = match wish.strip_prefix("into=") {
            Some(folder) => unpacked(&path, password.as_ref(), folder),
            None if wish == "content" => content(&path, password.as_ref()),
            None => list(&path, password.as_ref()),
        };
        let words = result.unwrap_or_else(|error| format!("failed: {error}"));
        let name = path.name().map(|name| name.display().to_string());
        let name = name.unwrap_or_default();
        println!("{:6.2} s  {name}: {words}", start.elapsed().as_secs_f64());
    }
    Ok(())
}

fn list(path: &AbsPath, password: Option<&Password>) -> Result<String, Failure> {
    let contents = Contents::read(path, password, None, |_| {}, &|| false)?;
    let count = |wanted: fn(&Kind) -> bool| {
        let entries = contents.entries.iter();
        entries.filter(|entry| wanted(&entry.kind)).count()
    };
    Ok(format!(
        "{:?}, {} files, {} folders, {} links, {} others, {} left out{}",
        contents.format,
        count(|kind| matches!(kind, Kind::File { .. })),
        count(|kind| matches!(kind, Kind::Folder)),
        count(|kind| matches!(kind, Kind::Link { .. } | Kind::SameAs(_))),
        count(|kind| matches!(kind, Kind::Special)),
        contents.left_out.len(),
        if contents.ends_early {
            ", ends early"
        } else {
            ""
        },
    ))
}

fn content(path: &AbsPath, password: Option<&Password>) -> Result<String, Failure> {
    let mut reading = Reading::start(path, Wish::Content, password, None, &|| false)?;
    let (mut bytes, mut whole, mut damaged) = (0, 0, 0);
    while let Some(found) = reading.next(&|| false)? {
        match found {
            Found::Content(part) => bytes += part.len(),
            Found::Whole => whole += 1,
            Found::Damaged => damaged += 1,
            Found::Entry(_) | Found::LeftOut(_) | Found::Read(_) => {}
        }
    }
    let megabytes = bytes >> 20;
    Ok(format!(
        "{megabytes} MB in {whole} files, {damaged} damaged"
    ))
}

struct Notes(Option<Password>, u64);

impl Watcher for Notes {
    fn go_on(&self) -> ControlFlow<()> {
        ControlFlow::Continue(())
    }

    fn read(&mut self, bytes: u64, _: &AbsPath) {
        self.1 += bytes;
    }

    fn problem(&mut self, words: String) {
        println!("  {words}");
    }

    fn accepts(&mut self, _: ByteSize) -> bool {
        false
    }

    fn password(&mut self, _: bool) -> Option<Password> {
        self.0.take()
    }
}

#[expect(clippy::disallowed_methods, reason = "the user names the folder")]
fn unpacked(path: &AbsPath, password: Option<&Password>, to: &str) -> Result<String, Failure> {
    let to = AbsPath::parse(std::path::absolute(to)?)?;
    let rooms = ["finished", "workshop"].map(EntryName::parse);
    let [finished, workshop] = rooms;
    let (finished, workshop) = (to.join(&finished?), to.join(&workshop?));
    std::fs::create_dir(finished.as_path())?;
    std::fs::create_dir(workshop.as_path())?;
    let room = Room {
        finished: &finished,
        workshop: &workshop,
    };
    let mut notes = Notes(password.cloned(), 0);
    extract(path, Top::Folder, room, &mut notes)?;
    Ok(format!("unpacked, {} MB read", notes.1 >> 20))
}
