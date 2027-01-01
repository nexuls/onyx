//! What of the engines is on this computer, and how to get or remove the one that can be
//! downloaded.

use std::sync::Arc;

use gpui_kit::{AppContext as _, Context, SharedString, Task};
use onyx_core::ByteSize;
use onyx_ui::change_settings;
use onyx_web::{Available, Choice, ConfirmedClearing, Download, Settings, Trouble};

use super::WebModel;

/// How far the download of an engine is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fetching {
    /// Nobody has asked.
    Nothing,
    /// So much is here.
    Loading(ByteSize),
    /// The one that is here is the newest.
    Newest,
    /// Why there is none.
    Failed(SharedString),
}

impl WebModel {
    /// What this computer has. `None` until [`Self::look`] has looked.
    #[must_use]
    pub const fn available(&self) -> Option<&Available> {
        self.here.as_ref()
    }

    /// How far the download is.
    #[must_use]
    pub const fn fetching(&self) -> &Fetching {
        &self.fetching
    }

    /// Finds out anew what this computer has.
    pub fn look(&mut self, cx: &mut Context<Self>) {
        let find = Arc::clone(&self.find);
        let looked = cx.background_spawn(async move { Some(Available::look(&find()?)) });
        cx.spawn(async move |model, cx| {
            let here = looked.await;
            // Fails only while Onyx ends.
            let _ = model.update(cx, |model, cx| {
                // Without a place for its things nothing new is known.
                let before = model.here.take();
                model.here = Some(here.or(before).unwrap_or_default());
                cx.notify();
            });
        })
        .detach();
    }

    /// Says what this computer has, for tests and pictures.
    #[cfg(feature = "test-support")]
    pub fn pretend(&mut self, here: Available, fetching: Fetching, cx: &mut Context<Self>) {
        (self.here, self.fetching) = (Some(here), fetching);
        cx.notify();
    }

    /// Loads the newest engine and uses it from then on.
    pub fn download(&mut self, cx: &mut Context<Self>) {
        if matches!(self.fetching, Fetching::Loading(_)) {
            return;
        }
        let find = Arc::clone(&self.find);
        let before = self.here.as_ref().and_then(|here| here.downloaded.clone());
        let (tell, heard) = async_channel::unbounded();
        let work = cx.background_spawn(async move {
            let locations = find().ok_or(Trouble::NoneForThis)?;
            let newest = Download::newest()?;
            if before.as_ref() == Some(&newest.version) {
                return Ok(false);
            }
            // Fails when nobody wants it any more.
            newest.install(&locations, |bytes| tell.send_blocking(bytes).is_ok())?;
            Ok(true)
        });
        self.fetching = Fetching::Loading(ByteSize::new(0));
        cx.notify();
        self.fetch = cx.spawn(async move |model, cx| {
            while let Ok(mut bytes) = heard.recv().await {
                while let Ok(more) = heard.try_recv() {
                    bytes = more;
                }
                let told = model.update(cx, |model, cx| {
                    model.fetching = Fetching::Loading(bytes);
                    cx.notify();
                });
                if told.is_err() {
                    return;
                }
            }
            let done: Result<bool, Trouble> = work.await;
            // Fails only while Onyx ends.
            let _ = model.update(cx, |model, cx| model.take_download(done, cx));
        });
    }

    fn take_download(&mut self, done: Result<bool, Trouble>, cx: &mut Context<Self>) {
        match done {
            Ok(false) => self.fetching = Fetching::Newest,
            Ok(true) => {
                self.fetching = Fetching::Nothing;
                self.look(cx);
                let was_used = self.choice == Choice::Downloaded;
                change_settings::<Settings>(cx, |it| it.engine = Choice::Downloaded);
                if was_used {
                    // The one before is gone from the disk.
                    self.restart(cx);
                }
            }
            Err(error) => {
                let words = format!("The engine was not loaded: {error}.");
                self.fetching = Fetching::Failed(words.into());
            }
        }
        cx.notify();
    }

    /// Ends the download. Nothing of it stays.
    pub fn stop_download(&mut self, cx: &mut Context<Self>) {
        self.fetch = Task::ready(());
        self.fetching = Fetching::Nothing;
        cx.notify();
    }

    /// Deletes the engine that was downloaded, and goes back to the usual one.
    pub fn remove_download(&mut self, cx: &mut Context<Self>) {
        change_settings::<Settings>(cx, |it| {
            if it.engine == Choice::Downloaded {
                it.engine = Choice::default();
            }
        });
        self.follow(cx);
        self.fetching = Fetching::Nothing;
        self.alone("The engine was not removed", cx, Download::remove);
    }

    /// Forgets what websites have stored. Open tabs begin anew.
    pub fn clear(&mut self, confirmed: ConfirmedClearing, cx: &mut Context<Self>) {
        self.alone("Not everything was deleted", cx, |locations| {
            onyx_web::clear(locations, confirmed)
        });
    }

    /// Does something for which no engine may run.
    fn alone(
        &mut self,
        trouble: &'static str,
        cx: &mut Context<Self>,
        act: impl FnOnce(&onyx_web::Locations) -> std::io::Result<()> + Send + 'static,
    ) {
        self.end(super::Running::Starting, cx);
        let find = Arc::clone(&self.find);
        let timer = cx.background_executor().timer(FAREWELL);
        let work = cx.background_spawn(async move {
            timer.await;
            find().map_or(Ok(()), |locations| act(&locations))
        });
        self.hearing = cx.spawn(async move |model, cx| {
            let done = work.await;
            // Fails only while Onyx ends.
            let _ = model.update(cx, |model, cx| {
                if let Err(error) = done {
                    log::warn!("{trouble}: {error}");
                    model.fetching = Fetching::Failed(format!("{trouble}: {error}.").into());
                }
                model.look(cx);
                model.restart(cx);
            });
        });
    }
}

/// An engine writes down its last things after it was told to end, and is stopped then.
const FAREWELL: std::time::Duration = std::time::Duration::from_secs(4);
