//! Takes the commits as they arrive, without the list jumping around.

use gpui_kit::{Context, Task};
use onyx_git::{GitError, History, HistoryOf, Part, Repository};

use super::commits::Commits;
use super::{HistoryView, PATIENCE, Progress, words};

/// A history on its way. Dropping it ends a git that is running.
pub(super) struct Reading {
    /// What will take the place of the commits on screen.
    coming: Option<(Commits, Until)>,
    _parts: Task<()>,
    _patience: Task<()>,
}

/// How long the commits on screen stay there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Until {
    /// They answer another question, and are only better than nothing.
    FirstPart,
    /// Most of them will be there again, at the same place.
    End,
}

impl HistoryView {
    /// Shows a history. If it is on screen already, it is read again, and its place
    /// and the chosen commit stay.
    pub fn open(&mut self, repository: Repository, of: HistoryOf, cx: &mut Context<Self>) {
        let about = (repository, of);
        let until = if self.about.as_ref() == Some(&about) && self.commits.count() > 0 {
            Until::End
        } else {
            self.progress = Progress::Quietly;
            Until::FirstPart
        };
        self.about = Some(about);
        self.read(until, cx);
        cx.notify();
    }

    /// Reads the same history again, after something has changed in the repository.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if let Some((repository, of)) = self.about.clone() {
            self.open(repository, of, cx);
        }
    }

    /// Shows other commits of the same repository.
    pub fn set_of(&mut self, of: HistoryOf, cx: &mut Context<Self>) {
        if self.of() != Some(&of)
            && let Some((repository, _)) = self.about.clone()
        {
            self.open(repository, of, cx);
        }
    }

    fn read(&mut self, until: Until, cx: &mut Context<Self>) {
        let Some((repository, of)) = self.about.clone() else {
            return;
        };
        let (sender, parts) = async_channel::unbounded();
        let history = History::start(repository, of, move |part| {
            // Fails when nobody waits any more.
            let _ = sender.send_blocking(part);
        });
        let taking = cx.spawn(async move |view, cx| {
            let _history = history;
            loop {
                let first = parts.recv().await.ok();
                let over = first.is_none();
                // What has come in the meantime is drawn at once.
                let more = std::iter::from_fn(|| parts.try_recv().ok());
                let news: Vec<_> = first.into_iter().chain(more).collect();
                let taken = view.update(cx, |view, cx| view.take(news, over, cx));
                // Fails when the view is gone.
                if over || taken.is_err() {
                    return;
                }
            }
        });
        let timer = cx.background_executor().timer(PATIENCE);
        let patience = cx.spawn(async move |view, cx| {
            timer.await;
            // Fails when the view is gone.
            let _ = view.update(cx, |view, cx| {
                if view.progress == Progress::Quietly {
                    view.progress = Progress::Long;
                    cx.notify();
                }
            });
        });
        self.reading = Some(Reading {
            coming: Some((Commits::default(), until)),
            _parts: taking,
            _patience: patience,
        });
    }

    /// `over` says that nothing else can come, which an end should have said before.
    fn take(&mut self, news: Vec<Part>, over: bool, cx: &mut Context<Self>) {
        let mut end = None;
        for part in news {
            match part {
                Part::Block(place, block) => self.put(place, block, cx),
                Part::End(result) => end = Some(result),
            }
        }
        if let Some(result) = end {
            self.end(result, cx);
        } else if over && self.reading.is_some() {
            self.end(Err(GitError::Misunderstood), cx);
        }
        self.find_more(cx);
        cx.notify();
    }

    fn put(&mut self, place: usize, block: std::sync::Arc<onyx_git::Block>, cx: &Context<Self>) {
        let coming = self
            .reading
            .as_mut()
            .and_then(|reading| reading.coming.as_mut());
        let Some((commits, until)) = coming else {
            return self.commits.put(place, block);
        };
        commits.put(place, block);
        if *until == Until::FirstPart {
            self.replace(cx);
        }
    }

    fn end(&mut self, result: Result<(), GitError>, cx: &Context<Self>) {
        match result {
            Ok(()) => {
                self.replace(cx);
                self.progress = Progress::Done;
            }
            Err(error) => {
                log::warn!("could not read a history: {error}");
                // What was there before is better than a part of the new, unless it
                // answers another question.
                let reading = self.reading.as_ref();
                let coming = reading.and_then(|reading| reading.coming.as_ref());
                if coming.is_some_and(|(_, until)| *until == Until::FirstPart) {
                    self.replace(cx);
                }
                self.progress = Progress::Failed(words::failure(&error).into());
            }
        }
        self.reading = None;
    }

    /// Puts what has come in the place of what is on screen.
    fn replace(&mut self, cx: &Context<Self>) {
        let coming = self
            .reading
            .as_mut()
            .and_then(|reading| reading.coming.take());
        let Some((commits, until)) = coming else {
            return;
        };
        let place = match until {
            Until::FirstPart => None,
            Until::End => self.place(cx),
        };
        self.commits = commits;
        self.forget_found();
        self.go_back_to(place.as_ref(), cx);
    }
}
