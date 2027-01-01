//! [`OwnApp`]: Onyx as one of the apps that open files, and the usual one for what it can
//! show, until the user says otherwise.
//!
//! It stands before the apps of the system, so dialogs and properties list Onyx like any
//! other. That another app shall open some type is kept by Onyx itself, since the list of
//! the desktop names an app also where nobody has ever chosen one.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use onyx_apps::{App, AppError, AppService, Desktop, Elsewhere, Offer, UsualError, make_usual};
use onyx_core::{AbsPath, NonEmpty};

/// No app of a desktop is called so, since those end in `.desktop`.
const ID: &str = "onyx";

/// Each of so many can be looked at, and gets a tab of its own.
const FEW: usize = 50;

/// The view that shows a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum View {
    /// One to look at.
    Picture,
    /// The player for films and music.
    Film,
    /// What is in an archive.
    Archive,
    /// The editor.
    Text,
    /// The browser. Every page is also a text, so this follows only from the settings.
    Page,
}

impl View {
    /// `None` if Onyx has none for this file. Blocks.
    pub(crate) fn of(file: &AbsPath) -> Option<Self> {
        if onyx_player::plays(file) {
            Some(Self::Film)
        } else if onyx_preview::opens(file) {
            Some(Self::Picture)
        } else if onyx_archive::opens_as_archive(file) {
            Some(Self::Archive)
        } else {
            onyx_editor::opens_as_text(file).then_some(Self::Text)
        }
    }
}

/// All apps, with Onyx among them. A copy knows the same choices.
#[derive(Clone)]
pub(crate) struct OwnApp {
    system: Arc<dyn AppService>,
    elsewhere: Arc<Mutex<Elsewhere>>,
}

impl OwnApp {
    pub(crate) fn new(system: Arc<dyn AppService>, elsewhere: Elsewhere) -> Self {
        Self {
            system,
            elsewhere: Arc::new(Mutex::new(elsewhere)),
        }
    }

    /// For those who only want to know the apps.
    pub(crate) fn service(&self) -> Arc<dyn AppService> {
        Arc::new(self.clone())
    }

    /// Whether this is Onyx.
    pub(crate) fn is_own(app: &App) -> bool {
        app.id == ID
    }

    /// Which types other apps shall open.
    pub(crate) fn elsewhere(&self) -> Elsewhere {
        self.lock().clone()
    }

    /// Onyx opens files of this type again.
    pub(crate) fn take_back(&self, name: &str) {
        self.lock().remove_name(name);
    }

    /// Uses other choices from now on.
    pub(crate) fn choose(&self, elsewhere: Elsewhere) {
        *self.lock() = elsewhere;
    }

    /// The view that opens a file if nobody chooses. `None` leaves it to the system. Blocks.
    pub(crate) fn usual_view(&self, file: &AbsPath) -> Option<View> {
        let view = View::of(file)?;
        // Asking for the type takes a moment, and is rarely needed.
        if self.lock().is_empty() {
            return Some(view);
        }
        let offer = self.system.offer(&NonEmpty::one(file.clone()));
        let kind = offer.ok().and_then(|offer| offer.kind);
        let is_elsewhere = kind.is_some_and(|kind| self.lock().has(&kind));
        (!is_elsewhere).then_some(view)
    }

    /// Makes an app the usual one for the type of these files. Blocks.
    pub(crate) fn make_usual(
        &self,
        app: &App,
        files: &NonEmpty<AbsPath>,
    ) -> Result<(), UsualError> {
        let kind = self.system.offer(files)?.kind;
        let kind = kind.ok_or(UsualError::NoType)?;
        if Self::is_own(app) {
            self.lock().remove(&kind);
            return Ok(());
        }
        make_usual(&*self.system, app, files)?;
        // Of what Onyx cannot open anyway, there is nothing to note.
        if View::of(files.first()).is_some() {
            self.lock().insert(&kind);
        }
        Ok(())
    }

    /// Nothing is ever half changed here, so a panic elsewhere does no harm.
    fn lock(&self) -> MutexGuard<'_, Elsewhere> {
        self.elsewhere
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl AppService for OwnApp {
    fn offer(&self, files: &NonEmpty<AbsPath>) -> Result<Offer, AppError> {
        let mut offer = self.system.offer(files)?;
        let opens = files.count() <= FEW && files.iter().all(|file| View::of(file).is_some());
        if opens {
            let own = App {
                id: ID.into(),
                title: "Onyx".into(),
                icon: None,
            };
            let kind = offer.kind.as_ref();
            let second = if kind.is_some_and(|kind| self.lock().has(kind)) {
                Some(own)
            } else {
                offer.usual.replace(own)
            };
            offer.fitting.splice(0..0, second);
        }
        Ok(offer)
    }

    /// Only for the others: Onyx opens files in its own window, which this knows nothing of.
    fn open(&self, app: &App, files: &NonEmpty<AbsPath>) -> Result<(), AppError> {
        self.system.open(app, files)
    }

    fn choices(&self) -> Result<AbsPath, AppError> {
        self.system.choices()
    }

    fn desktop(&self) -> Option<Desktop> {
        self.system.desktop()
    }
}

#[cfg(test)]
mod tests {
    use onyx_apps::FileKind;
    use onyx_testkit::Tree;

    use super::*;

    /// Takes the first line of a file for the usual app.
    struct Desktop(AbsPath);

    fn app(id: &str) -> App {
        let (id, title, icon) = (id.into(), id.into(), None);
        App { id, title, icon }
    }

    impl AppService for Desktop {
        fn offer(&self, _: &NonEmpty<AbsPath>) -> Result<Offer, AppError> {
            let list = std::fs::read_to_string(self.0.as_path()).unwrap_or_default();
            let line = list.lines().find_map(|line| line.strip_prefix("a/b="));
            let usual = line.and_then(|line| line.split(';').next());
            Ok(Offer {
                kind: Some(FileKind {
                    name: "a/b".into(),
                    title: None,
                }),
                usual: Some(app(usual.unwrap_or("first"))),
                ..Offer::default()
            })
        }

        fn open(&self, _: &App, _: &NonEmpty<AbsPath>) -> Result<(), AppError> {
            Err(AppError::NotOffered)
        }

        fn choices(&self) -> Result<AbsPath, AppError> {
            Ok(self.0.clone())
        }
    }

    #[test]
    fn onyx_is_the_usual_app_until_another_one_is_chosen() {
        let tree = Tree::new(&[
            "a.gif = GIF89a",
            "a.txt = hello",
            "a.zip = PK\x05\x06",
            "a.apk = PK\x05\x06",
        ]);
        let path = |name| AbsPath::parse(tree.at(name)).unwrap();
        let apps = OwnApp::new(Arc::new(Desktop(path("list"))), Elsewhere::default());
        let picture = NonEmpty::one(path("a.gif"));
        let names = |files: &NonEmpty<AbsPath>| {
            let offer = apps.offer(files).unwrap();
            let all = offer.usual.into_iter().chain(offer.fitting);
            all.map(|app| app.id).collect::<Vec<_>>()
        };
        assert_eq!(apps.usual_view(&path("a.gif")), Some(View::Picture));
        assert_eq!(apps.usual_view(&path("a.txt")), Some(View::Text));
        assert_eq!(names(&picture), [ID, "first"]);
        assert_eq!(apps.usual_view(&path("a.zip")), Some(View::Archive));
        // It belongs to a program, though it is one inside.
        assert_eq!(names(&NonEmpty::one(path("a.apk"))), ["first"]);

        apps.make_usual(&app("other"), &picture).unwrap();
        assert_eq!(apps.usual_view(&path("a.gif")), None);
        assert_eq!(names(&picture), ["other", ID]);

        apps.make_usual(&app(ID), &picture).unwrap();
        assert_eq!(apps.usual_view(&path("a.gif")), Some(View::Picture));
        assert_eq!(names(&picture), [ID, "other"]);
    }
}
