//! Makes an app the usual one for a type of file (PRP-07).
//!
//! The choices of all desktops are in one file, which other programs write as well. It is
//! replaced as a whole or not at all, and never over a change of somebody else.

use onyx_core::{AbsPath, NonEmpty};
use onyx_fs::{
    ChangeError, ReadFileError, RewriteError, create_folder, read_file, rewrite, write_new,
};
use onyx_platform::apps::{App, AppError, AppService, with_usual};

/// A list with every type there is stays far below this.
const MOST: u64 = 4 * 1024 * 1024;

/// Why an app did not become the usual one.
#[derive(Debug, thiserror::Error)]
pub enum UsualError {
    /// The system does not say what type the files have.
    #[error("The type of this file is not known")]
    NoType,
    /// The apps cannot be asked for.
    #[error(transparent)]
    Apps(#[from] AppError),
    /// The list of choices is damaged, and writing it would lose what is in it.
    #[error("The list of usual apps cannot be read: {0}")]
    Unreadable(String),
    /// The new list could not be written. The old one is still there.
    #[error("The list of usual apps was not changed: {0}")]
    Unchanged(String),
    /// The list has the new app, but another one still opens the files.
    #[error("Another setting of the desktop goes before this choice")]
    Overruled,
}

/// Makes an app the usual one for the type of these files, for this user. Blocks.
///
/// # Errors
///
/// Fails when the files have no common type, when the list of choices cannot be changed,
/// or when the change has no effect.
pub fn make_usual(
    service: &dyn AppService,
    app: &App,
    files: &NonEmpty<AbsPath>,
) -> Result<(), UsualError> {
    let kind = service.offer(files)?.kind.ok_or(UsualError::NoType)?;
    write(&service.choices()?, &kind.name, &app.id)?;
    // Some desktops have a list of their own, which is asked first.
    match service.offer(files)?.usual {
        Some(usual) if usual.id == app.id => Ok(()),
        Some(_) | None => Err(UsualError::Overruled),
    }
}

fn write(list: &AbsPath, kind: &str, app: &str) -> Result<(), UsualError> {
    match read_file(list, MOST) {
        Ok(content) => {
            let text = str::from_utf8(&content.bytes);
            let text = text.map_err(|error| UsualError::Unreadable(error.to_string()))?;
            let new = with_usual(text, kind, app);
            if new == text {
                return Ok(());
            }
            let written = rewrite(list, &content.seen, new.as_bytes());
            written.map_err(|error: RewriteError| UsualError::Unchanged(error.to_string()))?;
        }
        Err(ReadFileError::Failed(ChangeError::Missing)) => {
            if let Some(folder) = list.parent() {
                // It is there already, or writing says what is wrong.
                let _ = create_folder(&folder);
            }
            let written = write_new(list, with_usual("", kind, app).as_bytes());
            written.map_err(|error| UsualError::Unchanged(error.to_string()))?;
        }
        Err(error) => return Err(UsualError::Unreadable(error.to_string())),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use onyx_platform::apps::{FileKind, Offer};
    use onyx_testkit::Tree;

    use super::*;

    /// Goes by a real list, but knows only its default for one type.
    struct Desktop {
        list: AbsPath,
        overruled: bool,
    }

    impl AppService for Desktop {
        fn offer(&self, _: &NonEmpty<AbsPath>) -> Result<Offer, AppError> {
            let text = std::fs::read_to_string(self.list.as_path()).unwrap_or_default();
            let usual = text
                .lines()
                .find_map(|line| line.strip_prefix("text/plain="));
            let usual = usual.and_then(|apps| apps.split(';').next());
            let name = "text/plain".into();
            Ok(Offer {
                kind: Some(FileKind { name, title: None }),
                usual: usual.filter(|_| !self.overruled).map(app),
                ..Offer::default()
            })
        }

        fn open(&self, _: &App, _: &NonEmpty<AbsPath>) -> Result<(), AppError> {
            Err(AppError::NotOffered)
        }

        fn choices(&self) -> Result<AbsPath, AppError> {
            Ok(self.list.clone())
        }
    }

    fn app(id: &str) -> App {
        let (id, title, icon) = (id.into(), id.into(), None);
        App { id, title, icon }
    }

    fn choose(tree: &Tree, overruled: bool) -> Result<(), UsualError> {
        let list = AbsPath::parse(tree.at("config/list")).unwrap();
        let files = NonEmpty::one(tree.path());
        make_usual(&Desktop { list, overruled }, &app("new"), &files)
    }

    #[test]
    fn the_list_is_made_or_changed() {
        let tree = Tree::new(&[]);
        choose(&tree, false).unwrap();
        tree.write(
            "config/list",
            "[Default Applications]\na/b=1\ntext/plain=old\n",
        );
        choose(&tree, false).unwrap();
        let text = std::fs::read_to_string(tree.at("config/list")).unwrap();
        assert!(text.contains("a/b=1\ntext/plain=new;old;\n"), "{text}");
    }

    #[test]
    fn a_choice_without_effect_is_told() {
        let tree = Tree::new(&[]);
        assert!(matches!(choose(&tree, true), Err(UsualError::Overruled)));
    }

    #[cfg(unix)]
    #[test]
    fn a_damaged_list_stays_as_it_is() {
        use std::io::Write as _;
        let tree = Tree::new(&["config/list"]);
        let mut file = std::fs::File::options()
            .write(true)
            .open(tree.at("config/list"))
            .unwrap();
        file.write_all(b"a/b=\xff").unwrap();
        assert!(matches!(
            choose(&tree, false),
            Err(UsualError::Unreadable(_))
        ));
        assert_eq!(std::fs::read(tree.at("config/list")).unwrap(), b"a/b=\xff");
    }
}
