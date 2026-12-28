//! Asks servers for news by itself, if the user wants that. It never asks the user for
//! anything: a server that wants a password, or cannot be reached, is left alone until the
//! next time.

use std::time::Duration;

use gpui_kit::{Context, Task};
use onyx_git::{Action, ActionError, Looks};
use onyx_ui::ActiveSettings as _;

use super::RepositoryModel;

/// How often it looks whether it is time. The settings may have changed.
const LOOK: Duration = Duration::from_secs(30);

impl RepositoryModel {
    pub(super) fn fetch_now_and_then(cx: &Context<Self>) -> Task<()> {
        cx.spawn(async move |model, cx| {
            let mut passed = Duration::ZERO;
            loop {
                cx.background_executor().timer(LOOK).await;
                passed += LOOK;
                let asked = model.update(cx, |model, cx| {
                    let every = cx.settings::<Looks>().fetching.every();
                    let is_time = every.is_some_and(|every| passed >= every);
                    is_time && model.fetch_quietly(cx)
                });
                match asked {
                    Ok(true) => passed = Duration::ZERO,
                    Ok(false) => {}
                    // Nobody needs the repository any more.
                    Err(_) => return,
                }
            }
        })
    }

    /// False if something else is being done, or there is no server.
    pub(super) fn fetch_quietly(&mut self, cx: &mut Context<Self>) -> bool {
        let has_server = self
            .state()
            .is_some_and(|state| state.status.head.has_upstream());
        if !has_server || self.is_acting() {
            return false;
        }
        self.is_fetching_quietly = true;
        self.act_now(Action::Fetch, cx);
        true
    }

    /// Whether this answer is about something that nobody has asked for.
    pub(super) fn was_quiet(
        &mut self,
        action: &Action,
        result: &Result<String, ActionError>,
    ) -> bool {
        if !matches!(action, Action::Fetch) || !std::mem::take(&mut self.is_fetching_quietly) {
            return false;
        }
        if let Err(error) = result {
            log::info!("no news from the server: {error}");
        }
        true
    }
}
