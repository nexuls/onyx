//! [`Profiles`]: who the people of a repository are on the site where it is at home (GIT-16).
//!
//! Only the site of the repository is asked, only if it is one that [`Project`] knows, and
//! nothing of the user is sent: no login, no token and no name
//! ([0026](../../../../.agents/decisions/0026-profiles.md)). It hears the addresses that
//! are written in commits, which it has already if the commits are there.
//!
//! What comes from there is not trusted. Pictures are handed on as bytes, for a program that
//! may fail over them.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread;

use onyx_core::AbsPath;
use onyx_jobs::Control;

use crate::{CommitId, Project, Repository, Site};

mod account;
mod github;
mod gitlab;
mod kept;
#[cfg(test)]
mod tests;
mod web;

pub use account::{About, Account};
use kept::Kept;
use web::{Load, Miss};

/// So many are asked for at the same time. A site may refuse more.
const AT_ONCE: usize = 3;

/// Somebody who stands on a commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Who {
    /// Their address there.
    pub email: Arc<str>,
    /// A commit that they are the author of, by which the site can tell who it is.
    pub commit: Option<CommitId>,
}

/// What is known about somebody.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Profile {
    /// Their account, if the site tells it.
    pub account: Option<Account>,
    /// A file with a picture, which can be of any kind.
    pub picture: Option<Arc<[u8]>>,
}

/// An answer. Each question gets one.
#[derive(Clone, Debug)]
pub enum Told {
    /// To [`Profiles::ask`], with the address. `None` if nothing is known.
    Profile(Arc<str>, Option<Profile>),
    /// To [`Profiles::ask_about`].
    About(Account, Option<About>),
}

enum Question {
    Who(Who),
    About(Account),
}

/// Asks the site of a repository. Dropping it ends what is still loading.
#[derive(Debug)]
pub struct Profiles {
    questions: Sender<Question>,
    control: Control,
}

impl Profiles {
    /// For the people of a repository. What is found is kept in a folder for some days.
    /// `publish` is called on other threads.
    pub fn of(
        repository: Repository,
        cache: Option<&AbsPath>,
        publish: impl Fn(Told) + Send + Sync + 'static,
    ) -> Self {
        Self::with(Arc::new(web::load), repository, cache, publish)
    }

    fn with(
        load: Load,
        repository: Repository,
        cache: Option<&AbsPath>,
        publish: impl Fn(Told) + Send + Sync + 'static,
    ) -> Self {
        let (questions, asked) = channel();
        let control = Control::default();
        let desk = Arc::new(Desk {
            asked: Mutex::new(asked),
            repository,
            project: OnceLock::new(),
            kept: Kept::new(cache),
            github: Mutex::default(),
            load,
            control: control.clone(),
            publish: Box::new(publish),
        });
        for place in 0..AT_ONCE {
            let desk = Arc::clone(&desk);
            let thread = thread::Builder::new().name("git profiles".into());
            if let Err(error) = thread.spawn(move || desk.work(place == 0)) {
                log::error!("could not start a thread to ask for profiles: {error}");
            }
        }
        Self { questions, control }
    }

    /// Asks who somebody is.
    pub fn ask(&self, who: Who) {
        // Fails only if no thread could be started, which is in the log.
        let _ = self.questions.send(Question::Who(who));
    }

    /// Asks what somebody tells about themselves.
    pub fn ask_about(&self, account: Account) {
        let _ = self.questions.send(Question::About(account));
    }
}

impl Drop for Profiles {
    fn drop(&mut self) {
        self.control.cancel();
    }
}

/// What the threads share.
struct Desk {
    asked: Mutex<Receiver<Question>>,
    repository: Repository,
    /// Where the repository is at home, once somebody has looked.
    project: OnceLock<Option<Project>>,
    kept: Kept,
    github: Mutex<github::Known>,
    load: Load,
    control: Control,
    publish: Box<dyn Fn(Told) + Send + Sync>,
}

impl Desk {
    fn work(&self, tidies: bool) {
        if tidies {
            self.kept.tidy();
        }
        loop {
            // The others wait for the lock while this one waits for a question.
            let asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
            let question = asked.recv();
            drop(asked);
            let Ok(question) = question else {
                return;
            };
            if self.control.go_on().is_break() {
                return;
            }
            let told = match question {
                Question::Who(who) => Told::Profile(Arc::clone(&who.email), self.profile(&who)),
                Question::About(account) => {
                    let about = self.about(&account);
                    Told::About(account, about)
                }
            };
            (self.publish)(told);
        }
    }

    fn project(&self) -> Option<Project> {
        let project = self.project.get_or_init(|| {
            let project = self.repository.project(&self.control);
            project.unwrap_or_else(|error| {
                log::debug!("could not find where a repository is at home: {error}");
                None
            })
        });
        project.clone()
    }

    fn profile(&self, who: &Who) -> Option<Profile> {
        let project = self.project()?;
        if !who.email.contains('@') {
            return None;
        }
        if let Some(known) = self.kept.profile(project.site, &who.email) {
            return Some(known);
        }
        let load = |address: &str| (self.load)(address, &self.control);
        let found = match project.site {
            Site::GitHub => {
                let known = self.github.lock().unwrap_or_else(PoisonError::into_inner);
                github::profile(&project, who, known, load)
            }
            Site::GitLab => gitlab::profile(who, load),
        };
        match found {
            Ok(profile) => {
                self.kept.keep_profile(project.site, &who.email, &profile);
                Some(profile)
            }
            // It may be there the next time.
            Err(Miss::Unreachable) => None,
            Err(Miss::Refused) => Some(Profile::default()),
        }
    }

    fn about(&self, account: &Account) -> Option<About> {
        let address = match account.site {
            Site::GitHub => github::about(account),
            Site::GitLab => gitlab::about(account),
        };
        let answer = self.kept.about(account).or_else(|| {
            let answer = (self.load)(&address, &self.control).ok()?;
            self.kept.keep_about(account, &answer);
            Some(answer)
        })?;
        let answer: serde_json::Value = serde_json::from_slice(&answer).ok()?;
        // GitLab answers with a list of one.
        About::parse(answer.get(0).unwrap_or(&answer))
    }
}
