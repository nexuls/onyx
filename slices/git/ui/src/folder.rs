//! [`FolderModel`]: what git says about the folder that a view shows.

use gpui_kit::{App, Context, Entity, Subscription, Task};
use onyx_core::{AbsPath, Marks};
use onyx_git::{Look, RepoPath, Repository, Vantage};

use crate::Repositories;
use crate::repository_model::RepositoryModel;

/// Finds the repository around a folder and follows it. It tells when something
/// changed.
///
/// A view never waits for this. It shows its files first, and the marks as soon as
/// they are known.
pub struct FolderModel {
    folder: AbsPath,
    repositories: Entity<Repositories>,
    found: Option<Found>,
    /// Whether there was an answer for the folder.
    answered: bool,
    /// The search for the repository, and what waits for its answer.
    looking: Option<(Look, Task<()>)>,
}

/// The repository, and how it lies on the paths of the view.
struct Found {
    model: Entity<RepositoryModel>,
    vantage: Vantage,
    _changes: Subscription,
}

/// Whether the folder is in a repository.
pub(crate) enum Whereabouts {
    /// Git has not answered yet.
    Unknown,
    Nowhere,
    In(Entity<RepositoryModel>),
}

impl FolderModel {
    /// Starts to look around a folder.
    pub fn new(
        folder: AbsPath,
        repositories: Entity<Repositories>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut model = Self {
            folder,
            repositories,
            found: None,
            answered: false,
            looking: None,
        };
        model.look(cx);
        model
    }

    /// The view shows another folder now.
    pub fn go_to(&mut self, folder: AbsPath, cx: &mut Context<Self>) {
        if self.folder != folder {
            self.folder = folder;
            self.answered = false;
            // What is known stays until there is an answer. In the same repository it
            // is right already, and elsewhere it counts for nothing.
            self.look(cx);
            cx.notify();
        }
    }

    /// Looks whether there is a repository now, or another one, and reads it again.
    /// For when the user asks for it.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if let Some(found) = &self.found {
            found.model.read(cx).refresh();
        }
        self.look(cx);
    }

    /// Looks whether there is a repository now, since nothing would tell. One that is
    /// open is read again only where changes are not noticed.
    pub fn look_again(&mut self, cx: &mut Context<Self>) {
        if let Some(found) = &self.found {
            found.model.read(cx).refresh_if_not_live();
        }
        // A slow answer that is on its way is as good as a new one.
        if self.looking.is_none() {
            self.look(cx);
        }
    }

    /// The marks. `None` where there is no repository, or until it was
    /// read.
    #[must_use]
    pub fn marks(&self, cx: &App) -> Option<Marks> {
        let found = self.found.as_ref()?;
        if !found.vantage.has(&self.folder) {
            return None;
        }
        let state = found.model.read(cx).state()?;
        Some(found.vantage.marks(&state.marks))
    }

    /// Where something on screen is in the repository. `None` for its top folder, and as
    /// long as none was found.
    #[must_use]
    pub fn path_of(&self, path: &AbsPath) -> Option<RepoPath> {
        self.found.as_ref()?.vantage.path_of(path)
    }

    /// The top folder of the repository, if one was found.
    #[must_use]
    pub fn root<'a>(&self, cx: &'a App) -> Option<&'a AbsPath> {
        match self.whereabouts() {
            Whereabouts::In(model) => Some(model.read(cx).repository().root()),
            Whereabouts::Unknown | Whereabouts::Nowhere => None,
        }
    }

    pub(crate) fn whereabouts(&self) -> Whereabouts {
        match &self.found {
            Some(found) if found.vantage.has(&self.folder) => Whereabouts::In(found.model.clone()),
            _ if self.answered => Whereabouts::Nowhere,
            _ => Whereabouts::Unknown,
        }
    }

    fn look(&mut self, cx: &mut Context<Self>) {
        let (sender, answer) = async_channel::bounded(1);
        let find_git = self.repositories.read(cx).find_git();
        let look = Look::start(self.folder.clone(), find_git, move |found| {
            // Fails only if nobody waits any more.
            let _ = sender.send_blocking(found);
        });
        let answer = cx.spawn(async move |model, cx| {
            let found = answer.recv().await.ok().flatten();
            // Fails only while the view closes.
            let _ = model.update(cx, |model: &mut Self, cx| {
                model.looking = None;
                if !std::mem::replace(&mut model.answered, true) {
                    cx.notify();
                }
                model.take(found, cx);
            });
        });
        self.looking = Some((look, answer));
    }

    fn take(&mut self, answer: Option<(Repository, Vantage)>, cx: &mut Context<Self>) {
        let Some((repository, vantage)) = answer else {
            if self.found.take().is_some() {
                cx.notify();
            }
            return;
        };
        let open = |all: &mut Repositories, cx: &mut Context<_>| all.open(repository, cx);
        let model = self.repositories.update(cx, open);
        let same = self.found.as_ref();
        if same.is_some_and(|found| found.model == model && found.vantage == vantage) {
            return;
        }
        let changes = cx.observe(&model, |_, _, cx| cx.notify());
        self.found = Some(Found {
            model,
            vantage,
            _changes: changes,
        });
        cx.notify();
    }
}

#[cfg(test)]
mod tests;
