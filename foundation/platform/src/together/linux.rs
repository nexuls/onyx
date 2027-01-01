//! The name of Onyx on the bus of the desktop. Whoever has it is the one that runs.
//!
//! The bus gives a name to one program only, so two starts at the same moment cannot both
//! be the first.

use std::thread;
use std::time::Duration;

use async_channel::{Sender, bounded, unbounded};
use futures_lite::future::or;
use onyx_core::{AbsPath, Destination, file_uri, parse_file_uri};
use zbus::connection::Builder;
use zbus::fdo::RequestNameFlags;
use zbus::{Connection, Error, fdo, interface};

use super::{Arrival, Heard, Meeting, Reception};
use crate::served::Served;

#[cfg(test)]
mod tests;

/// Developers work on Onyx while they use it, and these two must not be mixed up.
const NAME: &str = if cfg!(debug_assertions) {
    "io.github.nexuls.onyx.Debug"
} else {
    "io.github.nexuls.onyx"
};
const PATH: &str = "/io/github/nexuls/onyx";
const INTERFACE: &str = "io.github.nexuls.onyx";

/// An Onyx that is busy for so long will not show anything soon.
const PATIENCE: Duration = Duration::from_secs(5);
/// While the other one ends, it has the name for another moment.
const PAUSE: Duration = Duration::from_millis(100);
const TRIES: usize = 50;

enum Found {
    First,
    PassedOn,
    Alone,
}

/// `bus` says where to look, since tests have a bus of their own.
pub(super) fn meet(
    arrival: Arrival,
    bus: impl Fn() -> Builder<'static> + Send + 'static,
) -> Meeting {
    let (sender, arrivals) = unbounded();
    let begun = Served::start("arrivals", async move || {
        match find(&arrival, sender, bus()).await {
            Ok((found, connection)) => (found, connection),
            Err(error) => {
                log::info!("no other Onyx can be found: {error}");
                (Found::Alone, None)
            }
        }
    });
    match begun {
        Ok((Found::First, served)) => Meeting::First(Reception {
            arrivals,
            _served: served,
        }),
        Ok((Found::PassedOn, _)) => Meeting::PassedOn,
        Ok((Found::Alone, _)) => Meeting::Alone,
        Err(error) => {
            log::warn!("no other Onyx can be looked for: {error}");
            Meeting::Alone
        }
    }
}

async fn find(
    arrival: &Arrival,
    sender: Sender<Heard>,
    bus: Builder<'_>,
) -> zbus::Result<(Found, Option<Connection>)> {
    let door = Door { sender };
    let connection = bus
        .method_timeout(PATIENCE)
        .serve_at(PATH, door)
        .build()
        .await?;
    for _ in 0..TRIES {
        // Usually zbus lets others take a name over, and then both would be the first.
        let alone = RequestNameFlags::DO_NOT_QUEUE;
        match connection.request_name_with_flags(NAME, alone).await {
            Ok(_) => return Ok((Found::First, Some(connection))),
            Err(Error::NameTaken) => {}
            Err(error) => return Err(error),
        }
        match pass_on(arrival, &connection).await {
            Ok(()) => return Ok((Found::PassedOn, None)),
            // It refused or has just left, so its name will be free.
            Err(error @ (Error::FDO(_) | Error::MethodError(..))) => {
                log::debug!("the other Onyx ends: {error}");
            }
            Err(error) => return Err(error),
        }
        // Nothing else happens on this thread, since nobody can know of it yet.
        thread::sleep(PAUSE);
    }
    Ok((Found::Alone, None))
}

async fn pass_on(arrival: &Arrival, connection: &Connection) -> zbus::Result<()> {
    let (mut inside, mut beside) = (Vec::new(), Vec::new());
    for place in &arrival.places {
        match place {
            Destination::Inside(path) => inside.push(file_uri(path)),
            Destination::Beside(path) => beside.push(file_uri(path)),
        }
    }
    let token = arrival.token.as_deref().unwrap_or_default();
    let body = (inside, beside, token);
    connection
        .call_method(Some(NAME), PATH, Some(INTERFACE), "Show", &body)
        .await?;
    Ok(())
}

/// Where the others knock.
struct Door {
    sender: Sender<Heard>,
}

#[interface(name = "io.github.nexuls.onyx")]
impl Door {
    /// Answers only once somebody has taken it. Programs of other people can call this as
    /// well, and all they reach is that a folder is shown.
    async fn show(
        &self,
        inside: Vec<String>,
        beside: Vec<String>,
        token: String,
    ) -> fdo::Result<()> {
        let inside = paths(&inside)?.into_iter().map(Destination::Inside);
        let beside = paths(&beside)?.into_iter().map(Destination::Beside);
        let arrival = Arrival {
            places: inside.chain(beside).collect(),
            token: Some(token).filter(|token| !token.is_empty()),
        };
        let (answer, answered) = bounded(1);
        let leaving = || fdo::Error::Failed("Onyx is about to end".into());
        let sent = self.sender.try_send(Heard { arrival, answer });
        sent.map_err(|_| leaving())?;
        // The end of the reception counts as a refusal, or both would wait for each other.
        let ended = async {
            self.sender.closed().await;
            Err(leaving())
        };
        let agreed = async { answered.recv().await.map_err(|_| leaving()) };
        or(agreed, ended).await
    }
}

pub(crate) fn paths(uris: &[String]) -> fdo::Result<Vec<AbsPath>> {
    let paths = uris.iter().map(|uri| {
        let path = parse_file_uri(uri);
        path.ok_or_else(|| fdo::Error::InvalidArgs(format!("no file of this computer: {uri}")))
    });
    paths.collect()
}
