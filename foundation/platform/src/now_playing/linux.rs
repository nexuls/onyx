//! MPRIS, which GNOME, KDE, panels such as Waybar, `playerctl` and phones understand.
//!
//! A thread of its own holds the connection, so that nobody waits for the bus. The name on
//! the bus goes with it, and the desktop then takes its controls away.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;

use async_channel::{Receiver, Sender, unbounded};
use zbus::Connection;
use zbus::connection::Builder;
use zbus::object_server::InterfaceRef;

use self::app::App;
use self::pictures::Pictures;
use self::player::Player;
use super::{Told, Wish};

mod app;
mod pictures;
mod player;
#[cfg(test)]
mod tests;

const PATH: &str = "/org/mpris/MediaPlayer2";

type OnWish = Arc<dyn Fn(Wish) + Send + Sync>;

pub(super) struct Teller {
    /// Dropping it ends the thread.
    sender: Sender<Told>,
}

impl Teller {
    pub(super) fn start(wish: OnWish) -> io::Result<Self> {
        let (sender, told) = unbounded();
        thread::Builder::new()
            .name("now playing".into())
            .spawn(move || {
                // There may be more than one Onyx. This is the form that MPRIS wants then.
                let name = format!("org.mpris.MediaPlayer2.onyx.instance{}", std::process::id());
                let bus = Builder::session().name(name);
                if let Err(error) = zbus::block_on(run(bus, wish, &told)) {
                    log::info!("the desktop is not told what plays: {error}");
                }
            })?;
        Ok(Self { sender })
    }

    pub(super) fn tell(&self, told: Told) {
        // Fails when there is no bus, which was said once.
        let _ = self.sender.try_send(told);
    }
}

/// Tells everything that comes, until nobody is there to say more. It must never block, as
/// the connection is served by the same thread.
async fn run(bus: Builder<'_>, wish: OnWish, told: &Receiver<Told>) -> zbus::Result<()> {
    // The bus must not see a player without anything to play.
    let Ok(first) = told.recv().await else {
        return Ok(());
    };
    let mut pictures = Pictures::new();
    let picture = pictures.put(first.now.piece.picture.as_ref());
    let player = Player::new(first, picture, Arc::clone(&wish));
    let connection = bus
        .serve_at(PATH, App::new(wish))
        .serve_at(PATH, player)
        .build()
        .await?;
    let player: InterfaceRef<Player> = connection.object_server().interface(PATH).await?;
    while let Ok(next) = told.recv().await {
        tell(&player, next, &mut pictures).await?;
    }
    close(connection).await;
    Ok(())
}

async fn close(connection: Connection) {
    if let Err(error) = connection.close().await {
        log::debug!("the bus was gone before: {error}");
    }
}

/// Changes what can be asked for, and says what of it is new.
async fn tell(
    player: &InterfaceRef<Player>,
    next: Told,
    pictures: &mut Pictures,
) -> zbus::Result<()> {
    let picture: Option<PathBuf> = pictures.put(next.now.piece.picture.as_ref());
    let to = player.signal_emitter();
    let mut player = player.get_mut().await;
    let before = player.change(next, picture);
    let (now, was) = (&player.told().now, &before.now);
    if now.piece != was.piece {
        player.metadata_changed(to).await?;
    }
    if now.motion != was.motion {
        player.playback_status_changed(to).await?;
    }
    if (now.has_previous, now.has_next) != (was.has_previous, was.has_next) {
        player.can_go_previous_changed(to).await?;
        player.can_go_next_changed(to).await?;
    }
    if now.at_end != was.at_end {
        player.loop_status_changed(to).await?;
    }
    if now.speed.to_bits() != was.speed.to_bits() {
        player.rate_changed(to).await?;
    }
    if now.volume.to_bits() != was.volume.to_bits() {
        player.volume_changed(to).await?;
    }
    if player.told().has_jumped(&before) {
        Player::seeked(to, player.place()).await?;
    }
    Ok(())
}
