//! [`UpdateModel`]: looks for new versions, loads one and puts it in place.
//!
//! All of it waits for the network or the disk, so it happens in threads. Whoever drops the
//! receiving end of such a thread stops it.

use std::sync::Arc;
use std::time::Duration;

use async_channel::{Receiver, Sender};
use gpui_kit::{Context, EventEmitter, SharedString, Task};
use onyx_ui::ActiveSettings as _;
use onyx_updates::{Download, Installed, Offer, Restart, Settings, Source, Trouble, Version};

use crate::state::{Again, State};

/// The start of Onyx is busy enough.
const FIRST: Duration = Duration::from_secs(10);
const LATER: Duration = Duration::from_hours(24);
/// After nobody has answered, as on a journey.
const AGAIN: Duration = Duration::from_hours(1);

/// What only the app can do.
#[derive(Clone, Debug)]
pub enum UpdateEvent {
    /// The user has agreed to install and restart. If nothing would be lost, the app calls
    /// [`UpdateModel::install`].
    InstallWanted,
    /// Onyx has to end now, and this comes next.
    Installed(Restart),
}

/// What Onyx knows about new versions.
pub struct UpdateModel {
    source: Arc<Source>,
    /// Finding out reads the disk.
    find_installed: Arc<dyn Fn() -> Installed + Send + Sync>,
    pub(crate) own: Version,
    pub(crate) state: State,
    /// The user wants to hear of it later.
    is_hidden: bool,
    /// Why it does not go on right now.
    hindrance: Option<SharedString>,
    working: Task<()>,
    #[allow(dead_code, reason = "kept because dropping it ends it")]
    regularly: Task<()>,
}

impl EventEmitter<UpdateEvent> for UpdateModel {}

/// What a thread tells about a download.
enum Told {
    Part(f32),
    Done(Result<Download, Trouble>),
}

impl UpdateModel {
    /// For a copy of this version. It does nothing until it is asked to.
    pub fn new(
        source: Source,
        find_installed: Arc<dyn Fn() -> Installed + Send + Sync>,
        own: Version,
    ) -> Self {
        Self {
            source: Arc::new(source),
            find_installed,
            own,
            state: State::Quiet,
            is_hidden: false,
            hindrance: None,
            working: Task::ready(()),
            regularly: Task::ready(()),
        }
    }

    /// Looks a little after the start and then every day, as long as the user wants that.
    pub fn look_regularly(&mut self, cx: &mut Context<Self>) {
        self.regularly = cx.spawn(async move |model, cx| {
            let mut wait = FIRST;
            loop {
                cx.background_executor().timer(wait).await;
                wait = LATER;
                let looking = model.update(cx, |model, cx| {
                    let is_wanted = cx.settings::<Settings>().looks;
                    (is_wanted && !model.state.is_under_way()).then(|| model.ask(cx))
                });
                let answer = match looking {
                    Ok(Some(looking)) => looking.recv().await,
                    Ok(None) => continue,
                    // The window has closed.
                    Err(_) => return,
                };
                match answer {
                    Ok(Ok(found)) => {
                        let _ = model.update(cx, |model, cx| model.hear(found, cx));
                    }
                    // Nobody has asked, so nobody has to know.
                    Ok(Err(trouble)) => {
                        log::info!("no answer about updates: {trouble}");
                        wait = AGAIN;
                    }
                    Err(_) => wait = AGAIN,
                }
            }
        });
    }

    /// What was found without the user asking for it.
    fn hear(&mut self, found: Option<Offer>, cx: &mut Context<Self>) {
        // They may have begun with something in the meantime.
        if let Some(offer) = found.filter(|_| !self.state.is_under_way()) {
            // "Later" counts until there is another one.
            let known = self.state.offer().map(|offer| offer.version);
            self.is_hidden &= known == Some(offer.version);
            self.state = State::Found(offer);
            cx.notify();
        }
    }

    fn ask(&self, cx: &Context<Self>) -> Receiver<Result<Option<Offer>, Trouble>> {
        let (source, find) = (Arc::clone(&self.source), Arc::clone(&self.find_installed));
        let (own, tests) = (self.own, cx.settings::<Settings>().tests);
        in_thread(move |answer| {
            let _ = answer.send_blocking(source.look(own, &find(), tests));
        })
    }

    /// The next step, whatever that is now. It is what the button does.
    pub fn go_on(&mut self, cx: &mut Context<Self>) {
        self.hindrance = None;
        self.is_hidden = false;
        match &self.state {
            State::Quiet | State::Newest | State::Failed(_, Again::Look) => self.look(cx),
            State::Found(offer) if offer.package.is_none() => cx.open_url(&offer.page),
            State::Found(offer) | State::Failed(_, Again::Load(offer)) => {
                self.load(offer.clone(), cx);
            }
            State::Failed(_, Again::Install(offer, download)) => {
                self.state = State::Ready(offer.clone(), Arc::clone(download));
            }
            State::Ready(..) => cx.emit(UpdateEvent::InstallWanted),
            State::Looking | State::Loading(..) | State::Installing(_) => {}
        }
        cx.notify();
    }

    fn look(&mut self, cx: &mut Context<Self>) {
        self.state = State::Looking;
        let answer = self.ask(cx);
        self.working = cx.spawn(async move |model, cx| {
            let answer = answer.recv().await;
            let _ = model.update(cx, |model, cx| {
                model.state = match answer {
                    Ok(Ok(Some(offer))) => State::Found(offer),
                    Ok(Ok(None)) => State::Newest,
                    Ok(Err(trouble)) => failed(&trouble, Again::Look),
                    Err(_) => no_thread(Again::Look),
                };
                cx.notify();
            });
        });
    }

    fn load(&mut self, offer: Offer, cx: &mut Context<Self>) {
        self.state = State::Loading(offer.clone(), 0.0);
        let (source, find) = (Arc::clone(&self.source), Arc::clone(&self.find_installed));
        let wanted = offer.clone();
        let told = in_thread(move |tell: Sender<Told>| {
            let loaded = source.load(&wanted, &find(), |part| {
                // Only the latest counts. It is closed once the user has stopped it.
                tell.force_send(Told::Part(part)).is_ok()
            });
            let _ = tell.force_send(Told::Done(loaded));
        });
        self.working = cx.spawn(async move |model, cx| {
            loop {
                let told = told.recv().await;
                let is_over = !matches!(told, Ok(Told::Part(_)));
                let offer = offer.clone();
                let heard = model.update(cx, |model, cx| {
                    model.state = match told {
                        Ok(Told::Part(part)) => State::Loading(offer, part),
                        Ok(Told::Done(Ok(download))) => {
                            // The second question is not to be missed.
                            model.is_hidden = false;
                            State::Ready(offer, Arc::new(download))
                        }
                        Ok(Told::Done(Err(trouble))) => failed(&trouble, Again::Load(offer)),
                        Err(_) => no_thread(Again::Load(offer)),
                    };
                    cx.notify();
                });
                if is_over || heard.is_err() {
                    return;
                }
            }
        });
    }

    /// Ends a download. It can be started again.
    pub(crate) fn stop(&mut self, cx: &mut Context<Self>) {
        if let State::Loading(offer, _) = &self.state {
            self.state = State::Found(offer.clone());
            self.working = Task::ready(());
            cx.notify();
        }
    }

    /// Not now. The settings still have it.
    pub(crate) fn hide(&mut self, cx: &mut Context<Self>) {
        self.is_hidden = true;
        cx.notify();
    }

    /// Says why Onyx cannot end now. The user can try again.
    pub fn hinder(&mut self, why: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.hindrance = Some(why.into());
        cx.notify();
    }

    /// Puts the new version in place, after the user has agreed to restart.
    pub fn install(&mut self, cx: &mut Context<Self>) {
        let State::Ready(offer, download) = &self.state else {
            return;
        };
        let (offer, download) = (offer.clone(), Arc::clone(download));
        self.state = State::Installing(offer.clone());
        let ready = Arc::clone(&download);
        let done = in_thread(move |tell| {
            let _ = tell.send_blocking(ready.install());
        });
        self.working = cx.spawn(async move |model, cx| {
            let done = done.recv().await;
            let _ = model.update(cx, |model, cx| {
                let again = Again::Install(offer.clone(), Arc::clone(&download));
                model.state = match done {
                    Ok(Ok(restart)) => {
                        cx.emit(UpdateEvent::Installed(restart));
                        // Something may still keep Onyx open.
                        State::Ready(offer, download)
                    }
                    // Doing the same again would not help.
                    Ok(Err(trouble @ Trouble::NotSigned)) => failed(&trouble, Again::Load(offer)),
                    Ok(Err(trouble)) => failed(&trouble, again),
                    Err(_) => no_thread(again),
                };
                cx.notify();
            });
        });
        cx.notify();
    }

    /// Whether the card has something to say.
    pub(crate) const fn is_shown(&self) -> bool {
        !self.is_hidden && self.state.offer().is_some()
    }

    /// How it stands, in a few words.
    #[must_use]
    pub fn title(&self) -> SharedString {
        self.state.title(self.own)
    }

    /// What else there is to know.
    #[must_use]
    pub fn about(&self) -> Option<SharedString> {
        let hindrance = self.hindrance.clone();
        hindrance.or_else(|| self.state.about(self.own))
    }

    /// The words for [`Self::go_on`]. Nothing while Onyx works on it.
    #[must_use]
    pub const fn next(&self) -> Option<&'static str> {
        self.state.next()
    }
}

fn failed(trouble: &Trouble, again: Again) -> State {
    State::Failed(format!("{trouble}.").into(), again)
}

fn no_thread(again: Again) -> State {
    State::Failed("Onyx could not begin with it.".into(), again)
}

/// Where only the latest message counts, or there is only one.
fn in_thread<T: Send + 'static>(work: impl FnOnce(Sender<T>) + Send + 'static) -> Receiver<T> {
    let (sender, receiver) = async_channel::bounded(1);
    let thread = std::thread::Builder::new().name("update".into());
    if let Err(error) = thread.spawn(move || work(sender)) {
        log::warn!("no thread for updates: {error}");
    }
    receiver
}

#[cfg(test)]
mod tests;
