//! What MPRIS wants to know about a film, and to do with it, as its specification says.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use onyx_core::percent_encode;
use zbus::object_server::SignalEmitter;
use zbus::{ObjectPath, OwnedObjectPath, Variant, fdo, interface};

use super::super::{AtEnd, Motion, Told, Wish};
use super::OnWish;

/// What it plays.
pub(super) struct Player {
    told: Told,
    picture: Option<PathBuf>,
    /// Counts what was played, so that a late wish does not hit the next film.
    number: u32,
    wish: OnWish,
}

impl Player {
    pub(super) fn new(told: Told, picture: Option<PathBuf>, wish: OnWish) -> Self {
        Self {
            told,
            picture,
            number: 0,
            wish,
        }
    }

    /// Gives back what was there before.
    pub(super) fn change(&mut self, next: Told, picture: Option<PathBuf>) -> Told {
        if next.now.piece.path != self.told.now.piece.path {
            self.number = self.number.wrapping_add(1);
        }
        self.picture = picture;
        std::mem::replace(&mut self.told, next)
    }

    pub(super) fn told(&self) -> &Told {
        &self.told
    }

    pub(super) fn place(&self) -> i64 {
        micros(self.told.place(Instant::now()))
    }

    fn track(&self) -> String {
        format!("/org/onyx/playing/{}", self.number)
    }

    fn want(&self, wish: Wish) {
        (self.wish)(wish);
    }
}

#[expect(clippy::unused_self, reason = "the macro wants methods")]
#[interface(name = "org.mpris.MediaPlayer2.Player")]
impl Player {
    fn next(&self) {
        self.want(Wish::Next);
    }

    fn previous(&self) {
        self.want(Wish::Previous);
    }

    fn pause(&self) {
        self.want(Wish::Pause);
    }

    fn play_pause(&self) {
        self.want(Wish::Toggle);
    }

    fn stop(&self) {
        self.want(Wish::Stop);
    }

    fn play(&self) {
        self.want(Wish::Play);
    }

    fn seek(&self, offset: i64) {
        let way = Duration::from_micros(offset.unsigned_abs()).as_secs_f64();
        self.want(Wish::JumpBy(if offset < 0 { -way } else { way }));
    }

    #[expect(clippy::needless_pass_by_value, reason = "the macro wants it so")]
    fn set_position(&self, track_id: OwnedObjectPath, position: i64) {
        let length = self.told.now.piece.length;
        let place = u64::try_from(position).ok().map(Duration::from_micros);
        // The specification says to ignore places that the film does not have.
        let place = place.filter(|place| length.is_none_or(|length| *place <= length));
        if let Some(place) = place.filter(|_| track_id.as_str() == self.track()) {
            self.want(Wish::GoTo(place));
        }
    }

    fn open_uri(&self, uri: &str) -> fdo::Result<()> {
        let _ = uri;
        Err(fdo::Error::NotSupported(
            "Onyx opens files from its own window".into(),
        ))
    }

    #[zbus(signal)]
    pub(super) async fn seeked(to: &SignalEmitter<'_>, position: i64) -> zbus::Result<()>;

    #[zbus(property)]
    fn playback_status(&self) -> &'static str {
        match self.told.now.motion {
            Motion::Playing => "Playing",
            Motion::Paused => "Paused",
            Motion::Ended => "Stopped",
        }
    }

    /// Going on with the next file does not begin again at the first, so it is no loop.
    #[zbus(property)]
    fn loop_status(&self) -> &'static str {
        match self.told.now.at_end {
            AtEnd::Repeat => "Track",
            AtEnd::Stop | AtEnd::Next => "None",
        }
    }

    /// What Onyx cannot do is left as it is, and the controls see that.
    #[zbus(property)]
    fn set_loop_status(&self, status: &str) {
        match status {
            "Track" => self.want(Wish::AtEnd(AtEnd::Repeat)),
            "None" if self.told.now.at_end == AtEnd::Repeat => {
                self.want(Wish::AtEnd(AtEnd::Stop));
            }
            _ => {}
        }
    }

    #[zbus(property)]
    fn rate(&self) -> f64 {
        self.told.now.speed
    }

    #[zbus(property)]
    fn set_rate(&self, rate: f64) {
        // The specification says that nothing at all means to stand still.
        self.want(if rate > 0.0 {
            Wish::Speed(rate)
        } else {
            Wish::Pause
        });
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn minimum_rate(&self) -> f64 {
        0.25
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn maximum_rate(&self) -> f64 {
        2.0
    }

    #[zbus(property)]
    fn metadata(&self) -> HashMap<&'static str, Variant<'static>> {
        let piece = &self.told.now.piece;
        let mut all = HashMap::from([
            ("xesam:title", Variant::from(piece.title.clone())),
            ("xesam:url", Variant::from(uri(piece.path.as_path()))),
        ]);
        if let Ok(track) = ObjectPath::try_from(self.track()) {
            all.insert("mpris:trackid", Variant::from(track));
        }
        if let Some(length) = piece.length {
            all.insert("mpris:length", Variant::from(micros(length)));
        }
        if let Some(artist) = &piece.artist {
            all.insert("xesam:artist", Variant::from(vec![artist.clone()]));
        }
        if let Some(album) = &piece.album {
            all.insert("xesam:album", Variant::from(album.clone()));
        }
        if let Some(picture) = &self.picture {
            all.insert("mpris:artUrl", Variant::from(uri(picture)));
        }
        all
    }

    #[zbus(property)]
    fn volume(&self) -> f64 {
        self.told.now.volume
    }

    #[zbus(property)]
    fn set_volume(&self, volume: f64) {
        self.want(Wish::Volume(volume.clamp(0.0, 1.0)));
    }

    /// Whoever shows it counts on, and hears [`Self::seeked`] after a jump.
    #[zbus(property(emits_changed_signal = "false"))]
    fn position(&self) -> i64 {
        self.place()
    }

    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        self.told.now.has_next
    }

    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        self.told.now.has_previous
    }

    #[zbus(property)]
    fn can_play(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_pause(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_seek(&self) -> bool {
        self.told.now.piece.length.is_some()
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn can_control(&self) -> bool {
        true
    }
}

fn micros(time: Duration) -> i64 {
    i64::try_from(time.as_micros()).unwrap_or(i64::MAX)
}

fn uri(path: &Path) -> String {
    format!("file://{}", percent_encode(path))
}
