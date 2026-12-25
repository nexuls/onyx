//! [`Document`]: a text file that was opened, and saving it.

use onyx_core::AbsPath;
use onyx_fs::{ChangeError, FileContent, ReadFileError, RewriteError, Seen};
use onyx_fs::{read_file, rewrite, write_new};

use crate::{Form, NotText, Unwritable};

/// Larger files make the editor slow, and are rarely written by people.
pub(crate) const MOST: u64 = 16 << 20;

/// A text and where it came from.
#[derive(Clone, Debug)]
pub struct Document {
    /// What to edit.
    pub text: String,
    /// How to store it.
    pub form: Form,
    /// What the file was, which is needed to save it.
    pub seen: Seen,
}

/// Why a file cannot be edited.
#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    /// Too large for the editor.
    #[error("it is larger than {} MB", MOST >> 20)]
    TooLarge,
    /// Not made of characters.
    #[error(transparent)]
    NotText(#[from] NotText),
    /// The system says no.
    #[error(transparent)]
    Failed(ChangeError),
}

/// What may happen to the file that is there now.
#[derive(Clone, Debug)]
pub enum Saving {
    /// It gets the text if it is still what was read.
    Expecting(Seen),
    /// It gets the text whatever it holds now, because the user has decided so.
    /// If it is gone, it is made again.
    Regardless,
}

/// Why a text was not saved.
#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    /// The encoding of the file lacks a character.
    #[error(transparent)]
    Unwritable(#[from] Unwritable),
    /// Another program wrote to the file since.
    #[error("the file was changed by another program")]
    Changed,
    /// It was deleted or moved.
    #[error("the file is no longer there")]
    Gone,
    /// The system says no.
    #[error(transparent)]
    Failed(RewriteError),
}

impl Document {
    /// Reads a file. Blocks.
    ///
    /// # Errors
    ///
    /// Fails when it is too large, no text, or cannot be read.
    pub fn open(path: &AbsPath) -> Result<Self, OpenError> {
        let FileContent { bytes, seen } = read_file(path, MOST).map_err(|error| match error {
            ReadFileError::TooLarge => OpenError::TooLarge,
            ReadFileError::Failed(error) => OpenError::Failed(error),
        })?;
        let (form, text) = Form::read(&bytes)?;
        Ok(Self { text, form, seen })
    }
}

/// What became of a file since it was read.
#[derive(Debug)]
pub enum OnDisk {
    /// Nothing, or nobody can tell.
    Same,
    /// Another program wrote to it. The new text, if it still is one.
    Changed(Option<Box<Document>>),
    /// It was deleted or moved.
    Gone,
}

impl OnDisk {
    /// Looks at the file. Blocks.
    #[must_use]
    pub fn look(path: &AbsPath, seen: &Seen) -> Self {
        match seen.is_current(path) {
            Ok(false) => Self::Changed(Document::open(path).ok().map(Box::new)),
            Err(ChangeError::Missing) => Self::Gone,
            // Saving will find out what is wrong.
            Ok(true) | Err(_) => Self::Same,
        }
    }
}

/// Writes a text to its file. Blocks.
///
/// # Errors
///
/// Fails when the file is not as expected, when its encoding lacks a character,
/// or when the system refuses.
pub fn save(path: &AbsPath, form: Form, text: &str, saving: &Saving) -> Result<Seen, SaveError> {
    let bytes = form.write(text)?;
    let seen = match saving {
        Saving::Expecting(seen) => seen.clone(),
        // What is there now is replaced, but nothing that comes after this look.
        Saving::Regardless => match read_file(path, u64::MAX - 1) {
            Ok(now) => now.seen,
            Err(ReadFileError::Failed(ChangeError::Missing)) => {
                return write_new(path, &bytes).map_err(|error| failed(error.into()));
            }
            Err(ReadFileError::Failed(error)) => return Err(failed(error.into())),
            Err(ReadFileError::TooLarge) => return Err(SaveError::Changed),
        },
    };
    rewrite(path, &seen, &bytes).map_err(failed)
}

fn failed(error: RewriteError) -> SaveError {
    match error {
        RewriteError::Untouched(ChangeError::Changed) => SaveError::Changed,
        RewriteError::Untouched(ChangeError::Missing) => SaveError::Gone,
        RewriteError::Untouched(_) | RewriteError::HalfWay { .. } => SaveError::Failed(error),
    }
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    fn path(tree: &Tree, name: &str) -> AbsPath {
        AbsPath::parse(tree.at(name)).unwrap()
    }

    #[test]
    fn a_text_keeps_its_form() {
        let tree = Tree::new(&[]);
        tree.write("a", "one\r\ntwo\r\n");
        let file = path(&tree, "a");
        let opened = Document::open(&file).unwrap();
        let text = opened.text.replace("two", "zwei");
        let saving = Saving::Expecting(opened.seen);
        let seen = save(&file, opened.form, &text, &saving).unwrap();
        assert_eq!(std::fs::read(tree.at("a")).unwrap(), b"one\r\nzwei\r\n");
        // What was seen before is not there any more.
        let result = save(&file, opened.form, "", &saving);
        assert!(matches!(result, Err(SaveError::Changed)));
        save(&file, opened.form, "", &Saving::Expecting(seen)).unwrap();
    }

    #[test]
    fn only_the_user_can_overrule_another_program() {
        let tree = Tree::new(&["a = 1", "b = 1"]);
        let (a, b) = (path(&tree, "a"), path(&tree, "b"));
        let opened = Document::open(&a).unwrap();
        tree.write("a", "2");
        tree.remove("b");
        let expecting = Saving::Expecting(opened.seen);
        let result = save(&a, opened.form, "3", &expecting);
        assert!(matches!(result, Err(SaveError::Changed)));
        let result = save(&b, opened.form, "3", &expecting);
        assert!(matches!(result, Err(SaveError::Gone)));
        for file in [&a, &b] {
            save(file, opened.form, "3", &Saving::Regardless).unwrap();
            assert_eq!(std::fs::read(file.as_path()).unwrap(), b"3");
        }
    }

    #[test]
    fn what_is_no_text_is_not_opened() {
        let tree = Tree::new(&["folder/"]);
        tree.write("program", "\0\u{1}");
        let result = Document::open(&path(&tree, "program"));
        assert!(matches!(result, Err(OpenError::NotText(_))));
        let result = Document::open(&path(&tree, "folder"));
        assert!(matches!(
            result,
            Err(OpenError::Failed(ChangeError::Special))
        ));
    }
}
