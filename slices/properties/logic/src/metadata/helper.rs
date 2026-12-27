//! The process that reads what files say about themselves, and the job that asks it.
//!
//! It runs in the program of the app, which has to ask [`is_helper`] first of all.

use std::convert::Infallible;
use std::fs::File;
use std::io;
use std::time::Duration;

use onyx_core::AbsPath;
use onyx_fs::{ChangeError, open_file};
use onyx_jobs::Job;
use onyx_platform::confined::{self, AskError, Confined, Limits, Patience, Program, Reply};

use super::{Content, Detail, wire};

/// Makes the app a helper. Nobody has to type it, so it says what it is for.
const ARGUMENT: &str = "--read-details-for-onyx";

/// Some libraries keep the whole file in memory. Counts the program too.
const MEMORY: u64 = 3 << 29;

/// A few dozen short lines need far less.
const ANSWER: u64 = 1 << 20;

/// Nobody waits longer for the number of words in a text.
const TIME: Duration = Duration::from_secs(20);

/// Why nothing is known of the content.
#[derive(Debug, thiserror::Error)]
pub enum MetadataError {
    /// The file is gone, may not be read, or is a pipe or a device.
    #[error("the file could not be read: {0}")]
    NotOpened(#[from] ChangeError),
    /// The system does not let us start a helper. The file may be fine.
    #[error("files cannot be read safely now: {0}")]
    NoHelper(#[source] io::Error),
    /// A library stumbled over the file.
    #[error("the file could not be understood")]
    Harmful,
    /// Reading it did not end in time.
    #[error("reading the file took too long")]
    TooSlow,
}

/// Tells everything at the end.
pub type MetadataJob = Job<Infallible, Infallible, Infallible, Result<Vec<Detail>, MetadataError>>;

/// Whether this process was started to read files, and not to show a window.
#[must_use]
pub fn is_helper() -> bool {
    std::env::args_os().nth(1).is_some_and(|it| it == ARGUMENT)
}

/// Answers the app until it is gone. Has to be called before there are other threads.
pub fn serve() {
    let limits = Limits {
        memory: MEMORY,
        answer: ANSWER,
        readable: Vec::new(),
    };
    confined::serve(&limits, |file, request| answer(&file, request));
}

fn answer(file: &File, request: &[u8]) -> Reply {
    let content = wire::parse_request(request);
    let found = content.map(|content| super::read(file, content));
    Reply {
        head: Vec::new(),
        body: wire::text(&found.unwrap_or_default()),
    }
}

/// Begins to read what a file says about itself. A link is followed.
#[must_use]
pub fn metadata(file: AbsPath, content: Content) -> MetadataJob {
    let program = Program::this(&[ARGUMENT]);
    Job::start("onyx-metadata", move |worker| {
        let program = program.map_err(MetadataError::NoHelper)?;
        ask(program, &file, content, &|| worker.go_on().is_break())
    })
}

/// Starting a helper takes a few milliseconds, so none is kept.
fn ask(
    program: Program,
    file: &AbsPath,
    content: Content,
    given_up: &dyn Fn() -> bool,
) -> Result<Vec<Detail>, MetadataError> {
    let file = open_file(file)?;
    let patience = Patience {
        time: TIME,
        given_up,
    };
    let mut helper = Confined::new(program, ANSWER);
    match helper.ask(&file, &wire::request(content), patience) {
        Ok(reply) => wire::parse(&reply.body).ok_or(MetadataError::Harmful),
        Err(AskError::NotStarted(error)) => Err(MetadataError::NoHelper(error)),
        Err(AskError::Died) => Err(MetadataError::Harmful),
        Err(AskError::Late | AskError::GivenUp) => Err(MetadataError::TooSlow),
    }
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    fn program() -> Program {
        let name = "metadata::helper::tests::helper";
        let more = ["--ignored", "--nocapture", "--test-threads=1"];
        Program::this(&[&["--exact", name], &more[..]].concat()).unwrap()
    }

    #[test]
    #[ignore = "this is the helper of the other tests"]
    fn helper() {
        serve();
    }

    #[test]
    fn a_process_of_its_own_reads_the_file() {
        let tree = Tree::new(&["a = one two", "folder/"]);
        let read = |name| {
            let path = AbsPath::parse(tree.at(name)).unwrap();
            ask(program(), &path, Content::Text, &|| false)
        };
        let expected = [Detail::Lines(1), Detail::Words(2), Detail::Letters(7)];
        assert_eq!(read("a").unwrap(), expected);
        assert!(matches!(read("folder"), Err(MetadataError::NotOpened(_))));
        assert!(matches!(read("gone"), Err(MetadataError::NotOpened(_))));
    }
}
