//! Reads the list on a thread of its own, and shows it as it grows.

use async_channel::Receiver;
use gpui_kit::{AppContext as _, Context, Window};
use onyx_archive::{Encoding, End, News, Password, ReadError, Stamp, Tree, Trouble, look};
use onyx_core::{AbsPath, ByteSize};

use super::choosing::Chosen;
use super::locked::Then;
use super::{ArchiveView, State, sentence};

/// What the thread has to say.
enum Told {
    Seen(Option<Stamp>),
    News(News),
    Ended(Result<End, ReadError>),
}

/// Reads until nobody listens any more.
fn read(
    archive: AbsPath,
    password: Option<Password>,
    encoding: Option<Encoding>,
) -> Receiver<Told> {
    // With more in between, the end of a large archive would come long after it was given up.
    let (sender, receiver) = async_channel::bounded(4);
    let thread = std::thread::Builder::new().name("archive".into());
    let started = thread.spawn(move || {
        // Each of these fails when nobody listens, and then the end comes soon.
        let _ = sender.send_blocking(Told::Seen(Stamp::of(&archive).ok()));
        let mut tell = |news| {
            let _ = sender.send_blocking(Told::News(news));
        };
        let given_up = || sender.is_closed();
        let end = look(&archive, password.as_ref(), encoding, &mut tell, &given_up);
        let _ = sender.send_blocking(Told::Ended(end));
    });
    if let Err(error) = started {
        log::error!("an archive cannot be read: {error}");
    }
    receiver
}

impl ArchiveView {
    /// Reads all of it again. What is on screen stays until something new comes.
    pub(super) fn read_again(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.awaited = self.tree.names(self.folder);
        self.taken.clear();
        (self.note, self.taking) = (None, None);
        let news = read(self.archive.clone(), self.password.clone(), self.encoding);
        let task = cx.spawn_in(window, async move |view, cx| {
            while let Ok(first) = news.recv().await {
                let more = std::iter::from_fn(|| news.try_recv().ok());
                let told: Vec<_> = std::iter::once(first).chain(more).collect();
                let went_on = view.update_in(cx, |view, window, cx| {
                    for told in told {
                        view.hear(told, window, cx);
                    }
                    cx.notify();
                });
                if went_on.is_err() {
                    return;
                }
            }
            // The thread is gone without a last word.
            let _ = view.update(cx, |view, cx| {
                if matches!(view.state, State::Reading { .. }) {
                    view.state = State::Failed("The archive could not be read.".into());
                    cx.notify();
                }
            });
        });
        self.state = State::Reading { _task: task };
        cx.notify();
    }

    /// Reads it again if the file is not the same any more.
    pub fn look_again(&self, window: &Window, cx: &mut Context<Self>) {
        let Some(before) = self.stamp.clone() else {
            return;
        };
        let archive = self.archive.clone();
        let now = cx.background_spawn(async move { Stamp::of(&archive).ok() });
        cx.spawn_in(window, async move |view, cx| {
            if now.await.is_some_and(|now| now != before) {
                // Fails when the view has closed.
                let _ = view.update_in(cx, |view, window, cx| {
                    if view.stamp.as_ref() == Some(&before) {
                        view.read_again(window, cx);
                    }
                });
            }
        })
        .detach();
    }

    fn hear(&mut self, told: Told, window: &mut Window, cx: &mut Context<Self>) {
        match told {
            Told::Seen(stamp) => self.stamp = stamp,
            Told::News(News::About(about)) => {
                (self.tree, self.folder) = (Tree::default(), Tree::TOP);
                (self.chosen, self.left_out) = (Chosen::default(), Vec::new());
                (self.about, self.read) = (Some(about), ByteSize::new(0));
                self.arrange();
            }
            Told::News(News::Piece(piece)) => {
                piece
                    .entries
                    .into_iter()
                    .for_each(|entry| self.tree.add(entry));
                self.left_out.extend(piece.left_out);
                self.read = piece.read;
                self.go_back_in();
                // Sorting a hundred thousand names again for each new one would take longer
                // than reading them.
                let count = self.tree.count();
                if count > self.arranged + self.arranged / 8 {
                    self.arrange();
                }
            }
            Told::Ended(result) => self.end(result, window, cx),
        }
    }

    /// Goes where the user was, once that is there again.
    fn go_back_in(&mut self) {
        if let Some(folder) = self.tree.at(&self.awaited)
            && self.folder != folder
        {
            self.folder = folder;
            self.arrange();
        }
    }

    fn end(&mut self, result: Result<End, ReadError>, window: &mut Window, cx: &mut Context<Self>) {
        self.awaited.clear();
        self.arrange();
        self.state = match result {
            Ok(end) => State::Ready(end),
            Err(ReadError::Archive(trouble @ (Trouble::Locked | Trouble::WrongPassword))) => {
                let again = trouble == Trouble::WrongPassword;
                self.ask(Then::Read, again, window, cx);
                State::Locked
            }
            Err(error) => State::Failed(sentence(&error.to_string())),
        };
    }
}
