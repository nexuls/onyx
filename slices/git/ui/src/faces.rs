//! [`Faces`]: the pictures of the people who wrote commits, wherever such a person is shown.
//!
//! All windows share them. A view asks while it draws, and gets what is known at once. When
//! more is known everything is drawn again. Without a picture there is the first letter of
//! the name, so nothing jumps when one comes.
//!
//! The app says who can read a picture. As long as it has not, as in most tests, nobody is
//! asked for anything.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{App, Global, ImageSource, Pixels, RenderImage, SharedString, Task, div, img};
use onyx_core::AbsPath;
use onyx_git::{About, Account, CommitId, Looks, Profile, Profiles, Repository, Told, Who};
use onyx_ui::{ActiveSettings as _, ActiveStrata as _, ToHsla as _};

/// Makes a picture out of a file that nobody trusts. `None` if it is none.
pub type ReadPicture = Rc<dyn Fn(Arc<[u8]>, &mut App) -> Task<Option<Arc<RenderImage>>>>;

/// Answers often come together, and each would draw all windows again.
const TOGETHER: Duration = Duration::from_millis(80);

struct Faces(Rc<Store>);

impl Global for Faces {}

struct Store {
    cache: Option<AbsPath>,
    read: ReadPicture,
    /// By the top folder of the repository, since each has its own site.
    open: RefCell<HashMap<AbsPath, People>>,
}

/// The people of one repository.
struct People {
    profiles: Profiles,
    /// By address. `None` was asked for.
    known: HashMap<Arc<str>, Option<Known>>,
    about: HashMap<Account, Option<About>>,
    _answers: Task<()>,
}

/// Somebody who has a profile.
#[derive(Clone, Debug, Default)]
pub(crate) struct Known {
    pub(crate) account: Option<Account>,
    pub(crate) picture: Option<Arc<RenderImage>>,
}

/// Lets people have pictures from now on. What is loaded is kept in `cache`.
pub fn show_faces(cache: Option<AbsPath>, read: ReadPicture, cx: &mut App) {
    let open = RefCell::default();
    cx.set_global(Faces(Rc::new(Store { cache, read, open })));
}

/// Somebody on a commit.
#[derive(Clone, Copy)]
pub(crate) struct Somebody<'a> {
    pub(crate) name: &'a str,
    pub(crate) email: &'a str,
    /// One that they are the author of.
    pub(crate) commit: Option<&'a CommitId>,
}

/// What is known about somebody by now. The first time, it asks.
pub(crate) fn known(repository: &Repository, who: Somebody<'_>, cx: &App) -> Option<Known> {
    if !cx.settings::<Looks>().profiles || who.email.is_empty() {
        return None;
    }
    let store = &cx.try_global::<Faces>()?.0;
    let mut open = store.open.borrow_mut();
    if let Some(known) = open
        .get(repository.root())
        .and_then(|people| people.known.get(who.email))
    {
        return known.clone();
    }
    let people = people(store, &mut open, repository, cx);
    let email: Arc<str> = who.email.into();
    people.known.insert(Arc::clone(&email), None);
    people.profiles.ask(Who {
        email,
        commit: who.commit.cloned(),
    });
    None
}

/// What somebody tells about themselves, once that was read.
pub(crate) fn about(repository: &Repository, account: &Account, cx: &App) -> Option<About> {
    let store = &cx.try_global::<Faces>()?.0;
    let mut open = store.open.borrow_mut();
    let people = people(store, &mut open, repository, cx);
    if let Some(about) = people.about.get(account) {
        return about.clone();
    }
    people.about.insert(account.clone(), None);
    people.profiles.ask_about(account.clone());
    None
}

fn people<'a>(
    store: &Rc<Store>,
    open: &'a mut HashMap<AbsPath, People>,
    repository: &Repository,
    cx: &App,
) -> &'a mut People {
    let root = repository.root();
    open.entry(root.clone()).or_insert_with(|| {
        let (sender, answers) = async_channel::unbounded();
        let cache = store.cache.as_ref();
        let profiles = Profiles::of(repository.clone(), cache, move |told| {
            // Fails only while the app closes.
            let _ = sender.send_blocking(told);
        });
        // It is in the store itself, so it must not keep it.
        let (store, root) = (Rc::downgrade(store), root.clone());
        let answers = cx.spawn(async move |cx| {
            while let Ok(first) = answers.recv().await {
                cx.background_executor().timer(TOGETHER).await;
                let mut told = vec![first];
                told.extend(std::iter::from_fn(|| answers.try_recv().ok()));
                let Some(store) = store.upgrade() else {
                    return;
                };
                for told in told {
                    let picture = match &told {
                        Told::Profile(_, Some(profile)) => profile.picture.clone(),
                        Told::Profile(_, None) | Told::About(..) => None,
                    };
                    let picture = match picture {
                        Some(bytes) => cx.update(|cx| (store.read)(bytes, cx)).await,
                        None => None,
                    };
                    if let Some(people) = store.open.borrow_mut().get_mut(&root) {
                        people.take(told, picture);
                    }
                }
                cx.update(App::refresh_windows);
            }
        });
        People {
            profiles,
            known: HashMap::new(),
            about: HashMap::new(),
            _answers: answers,
        }
    })
}

impl People {
    fn take(&mut self, told: Told, picture: Option<Arc<RenderImage>>) {
        match told {
            Told::Profile(email, profile) => {
                let known = profile.map(|Profile { account, .. }| Known { account, picture });
                self.known.insert(email, known);
            }
            Told::About(account, about) => {
                self.about.insert(account, about);
            }
        }
    }
}

/// The first letter of a name.
pub(crate) fn initial(name: &str) -> SharedString {
    let letter = name.chars().find(|letter| letter.is_alphanumeric());
    letter.map_or_else(
        || "?".into(),
        |letter| letter.to_uppercase().to_string().into(),
    )
}

/// How strong the ground of a letter is. It has to be seen on a chosen row as well.
const LETTER: f32 = 0.22;

/// The picture of somebody in a circle, or their first letter. The name has to stand beside
/// it, since this says nothing to a screen reader.
pub(crate) fn face(
    repository: Option<&Repository>,
    who: Somebody<'_>,
    size: Pixels,
    cx: &App,
) -> impl IntoElement + use<> {
    let known = repository.and_then(|repository| known(repository, who, cx));
    let palette = cx.strata().palette();
    let circle = div()
        .flex_none()
        .size(size)
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .rounded_full();
    match known.and_then(|known| known.picture) {
        Some(picture) => circle.child(img(ImageSource::Render(picture)).size(size).rounded_full()),
        None => circle
            .bg(palette.accent.hsla().opacity(LETTER))
            .text_color(palette.text.hsla())
            .text_size(size * 0.55)
            .line_height(size)
            .child(initial(who.name)),
    }
}
