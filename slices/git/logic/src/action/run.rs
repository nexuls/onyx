//! [`Job`]: does something in a repository without holding anybody up.

use onyx_jobs::Control;

use super::command::Step;
use super::{Action, ActionError, command, login, merge, push, stash};
use crate::aside::aside;
use crate::process::{act, stop_together};
use crate::{Programs, Repository};

/// An action under way.
///
/// Dropping it does not stop it. Something half done would be worse than something that
/// the user no longer looks at.
#[derive(Debug)]
pub struct Job(Control);

impl Job {
    /// Begins with an action. `accepted` are the programs of the repository that the user
    /// has allowed.
    ///
    /// Both functions are called on another thread: `says` with the latest words about
    /// the progress, and `done` once at the end, with everything that was said.
    pub fn start(
        repository: Repository,
        action: Action,
        accepted: Programs,
        says: impl FnMut(&str) + Send + 'static,
        done: impl FnOnce(Result<String, ActionError>) + Send + 'static,
    ) -> Self {
        let control = Control::default();
        let job = control.clone();
        aside("git action", move || {
            done(repository.act(&action, &accepted, says, &job));
        });
        Self(control)
    }

    /// Asks git to stop. It tidies up first, so the end is still told.
    pub fn stop(&self) {
        self.0.cancel();
    }
}

/// Finds out whether an action could begin now, for work of which it is only a part.
/// `done` is called on another thread.
pub fn may_act(
    repository: Repository,
    accepted: Programs,
    done: impl FnOnce(Result<(), ActionError>) + Send + 'static,
) {
    aside("git programs", move || {
        done(repository.check_programs(&accepted, &Control::default()));
    });
}

impl Repository {
    /// As [`act`](Self::act), for something short that nobody stops or watches.
    ///
    /// # Errors
    ///
    /// The same as there.
    pub fn act_alone(&self, action: &Action, accepted: &Programs) -> Result<String, ActionError> {
        self.act(action, accepted, |_| {}, &Control::default())
    }

    fn check_programs(&self, accepted: &Programs, control: &Control) -> Result<(), ActionError> {
        let programs = self.programs(control)?;
        if accepted.cover(&programs) {
            Ok(())
        } else {
            Err(ActionError::Unknown(programs))
        }
    }

    /// Does something, with the hooks, signing and logins that the user has set up.
    /// Blocks, for a server or a hook as long as they like. Returns what git and the hooks
    /// had to say.
    ///
    /// # Errors
    ///
    /// Fails when git does, when the job is stopped, and before anything is done if the
    /// repository brings programs that are not among the `accepted` ones.
    pub fn act(
        &self,
        action: &Action,
        accepted: &Programs,
        mut says: impl FnMut(&str),
        control: &Control,
    ) -> Result<String, ActionError> {
        self.check_programs(accepted, control)?;
        let mut words = Vec::new();
        // Afterwards nobody could tell them from those that git has brought back.
        let taken = if let Action::ApplyStash(id) = action {
            stash::taken(self, id, control)?
        } else {
            Vec::new()
        };
        let explain = |error: ActionError| -> Result<(), ActionError> {
            let error = if action.is_remote() {
                login::explain(error)
            } else {
                error
            };
            if let Action::ApplyStash(id) = action {
                return stash::explain(error, id, &taken, self, control);
            }
            Err(if matches!(action, Action::Merge) {
                merge::explain(error, self, control)
            } else if matches!(action, Action::Push | Action::Publish(_)) {
                push::explain(error)
            } else {
                error
            })
        };
        let mut run = |steps: Vec<Step>| -> Result<(), ActionError> {
            for mut step in steps {
                if action.is_remote() {
                    stop_together(&mut step.command);
                }
                match act(&mut step.command, step.input, &mut says, control) {
                    Ok(said) => words.push(said),
                    Err(error) => explain(error.into())?,
                }
                if let Some(placing) = step.placing {
                    placing.finish()?;
                }
            }
            Ok(())
        };
        run(command::steps(self, action, control)?)?;
        if matches!(action, Action::Pull) {
            run(merge::forward(self, control)?)?;
        }
        words.retain(|words| !words.is_empty());
        Ok(words.join("\n"))
    }
}
