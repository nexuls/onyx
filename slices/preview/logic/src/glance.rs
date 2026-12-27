//! [`glance`]: what can be told of a file without a helper: the beginning of a text, or
//! what is in a folder.

use std::convert::Infallible;

use onyx_core::{AbsPath, Category};
use onyx_fs::open_file;
use onyx_jobs::Job;

use crate::beginning::Beginning;
use crate::office::Pages;
use crate::recognise::{Look, look_of};
use crate::summary::Summary;
use crate::table::TableSource;

/// What the eye catches of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Glance {
    /// Its first lines.
    Text(Beginning),
    /// It is a picture, whatever its name says. A helper has to read it.
    Picture,
    /// It has pages, which a helper has to read.
    Document,
    /// It has pages that another program has to make first.
    Office(Pages),
    /// It has cells in rows and columns.
    Table(TableSource),
    /// It is a text of an office program, which can also be shown as pages.
    Prose(Pages),
    /// What is in it.
    Folder(Summary),
    /// It has nothing to show here, or cannot be read.
    Nothing,
}

/// Tells it at the end.
pub type GlanceJob = Job<Infallible, Infallible, Infallible, Glance>;

/// Begins to look. Cancel the job when nobody wants to know any more.
#[must_use]
pub fn glance(path: AbsPath, category: Category) -> GlanceJob {
    // A drive that is gone may never answer, and holds up only this thread.
    Job::start("onyx-glance", move |worker| {
        look(&path, category, || worker.go_on().is_continue())
    })
}

fn look(path: &AbsPath, category: Category, goes_on: impl Fn() -> bool) -> Glance {
    match category {
        Category::Folder => match Summary::read(path, goes_on) {
            Ok(Some(summary)) => Glance::Folder(summary),
            Ok(None) | Err(_) => Glance::Nothing,
        },
        // Names alone do not tell: `Makefile` has no ending. So the content decides.
        Category::Document | Category::Code | Category::Other => {
            match look_of(path) {
                Some(Look::Picture) => return Glance::Picture,
                Some(Look::Document) => return Glance::Document,
                Some(Look::Office(pages)) => return Glance::Office(pages),
                Some(Look::Table(source)) => return Glance::Table(source),
                Some(Look::Prose(pages)) => return Glance::Prose(pages),
                None => {}
            }
            let file = open_file(path).ok();
            let text = file.and_then(|file| Beginning::read(file).ok()?);
            text.map_or(Glance::Nothing, Glance::Text)
        }
        Category::Image | Category::Audio | Category::Video | Category::Archive => Glance::Nothing,
    }
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    #[test]
    fn each_kind_shows_what_it_has() {
        let tree = Tree::new(&[
            "notes = hello",
            "docs/a = 1",
            "paper = %PDF-1.7",
            "photo = GIF89a",
        ]);
        let look = |name, category| {
            let path = AbsPath::parse(tree.at(name)).unwrap();
            look(&path, category, || true)
        };
        let text = "hello".into();
        assert_eq!(
            look("notes", Category::Other),
            Glance::Text(Beginning { text })
        );
        assert_eq!(look("paper", Category::Other), Glance::Document);
        assert_eq!(look("photo", Category::Other), Glance::Picture);
        assert_eq!(look("notes", Category::Archive), Glance::Nothing);
        assert_eq!(look("missing", Category::Code), Glance::Nothing);
        // It was a file before somebody replaced it.
        assert_eq!(look("docs", Category::Code), Glance::Nothing);
        assert!(matches!(look("docs", Category::Folder), Glance::Folder(_)));
    }
}
