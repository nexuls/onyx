//! The backend, as `org.freedesktop.impl.portal.FileChooser` describes it.

use std::collections::HashMap;

use async_channel::{Sender, unbounded};
use futures_lite::future::or;
use zbus::connection::Builder;
use zbus::{Connection, ObjectServer, OwnedObjectPath, OwnedVariant, fdo, interface};

use self::read::Options;
use super::{Asked, Chooser, ChooserError, NAME, Question, Wanted};
use crate::served::Served;

mod read;
#[cfg(test)]
mod tests;
mod write;

const PATH: &str = "/org/freedesktop/portal/desktop";

/// What the portal understands: done, cancelled, or something else.
const DONE: u32 = 0;
const CANCELLED: u32 = 1;

type Results = HashMap<String, OwnedVariant>;

pub(super) fn start(
    bus: impl Fn() -> Builder<'static> + Send + 'static,
) -> Result<Chooser, ChooserError> {
    let (sender, questions) = unbounded();
    let (begun, served) = Served::start("file chooser", async move || {
        let portal = Portal { sender };
        let alone = bus()
            .name(NAME)
            .allow_name_replacements(false)
            .replace_existing_names(false);
        match alone.serve_at(PATH, portal).build().await {
            Ok(connection) => (Ok(()), Some(connection)),
            Err(error) => (Err(error), None),
        }
    })?;
    begun?;
    Ok(Chooser {
        questions,
        _served: served,
    })
}

struct Portal {
    sender: Sender<Asked>,
}

impl Portal {
    /// Shows a dialog, and waits for what comes of it.
    async fn ask(
        &self,
        handle: OwnedObjectPath,
        question: Question,
        server: &ObjectServer,
    ) -> fdo::Result<(u32, Results)> {
        let (close, closed) = async_channel::bounded(1);
        let request = Request { _open: close };
        server.at(&handle, request).await?;
        let (asked, answered) = Asked::new(question.clone(), closed);
        let chosen = match self.sender.try_send(asked) {
            // The end of Onyx cancels it, or both would wait for each other.
            Ok(()) => {
                let ended = async {
                    self.sender.closed().await;
                    None
                };
                or(async { answered.recv().await.ok() }, ended).await
            }
            Err(_) => None,
        };
        // It is gone already if the program has closed the dialog.
        let _ = server.remove::<Request, _>(&handle).await;
        Ok(match chosen {
            Some(chosen) => (DONE, write::results(&question, &chosen)?),
            None => (CANCELLED, Results::new()),
        })
    }
}

#[allow(
    clippy::too_many_arguments,
    clippy::unused_self,
    reason = "the portal and the macro want it so"
)]
#[interface(name = "org.freedesktop.impl.portal.FileChooser")]
impl Portal {
    async fn open_file(
        &self,
        handle: OwnedObjectPath,
        app_id: String,
        parent_window: String,
        title: String,
        options: Results,
        #[zbus(object_server)] server: &ObjectServer,
    ) -> fdo::Result<(u32, Results)> {
        let _ = (app_id, parent_window);
        let options = Options::new(options);
        let wanted = options.to_open();
        self.ask(handle, options.question(wanted, title), server)
            .await
    }

    async fn save_file(
        &self,
        handle: OwnedObjectPath,
        app_id: String,
        parent_window: String,
        title: String,
        options: Results,
        #[zbus(object_server)] server: &ObjectServer,
    ) -> fdo::Result<(u32, Results)> {
        let _ = (app_id, parent_window);
        let options = Options::new(options);
        let wanted = options.to_save();
        self.ask(handle, options.question(wanted, title), server)
            .await
    }

    async fn save_files(
        &self,
        handle: OwnedObjectPath,
        app_id: String,
        parent_window: String,
        title: String,
        options: Results,
        #[zbus(object_server)] server: &ObjectServer,
    ) -> fdo::Result<(u32, Results)> {
        let _ = (app_id, parent_window);
        let options = Options::new(options);
        let names = options.names();
        let names = names.ok_or_else(|| fdo::Error::InvalidArgs("no names of files".into()))?;
        let question = options.question(Wanted::PlaceFor(names), title);
        self.ask(handle, question, server).await
    }

    #[zbus(property(emits_changed_signal = "const"), name = "version")]
    fn version(&self) -> u32 {
        4
    }
}

/// A dialog on screen, as the portal sees it.
struct Request {
    /// Its end is the sign.
    _open: Sender<()>,
}

#[interface(name = "org.freedesktop.impl.portal.Request")]
impl Request {
    /// The program does not want an answer any more.
    async fn close(
        &self,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> fdo::Result<()> {
        if let Some(path) = header.path() {
            connection.object_server().remove::<Self, _>(path).await?;
        }
        Ok(())
    }
}
