//! Films and music (PLY-01 to PLY-11): what is in a file, and playing it with sound and
//! picture together.
//!
//! The installed `ffmpeg` decodes, and a [`Player`] decides when each picture is due. What
//! the loudspeaker has played is its clock. The crate has no window: pictures are handed out
//! in whatever form the view wants them.

mod beside;
mod clock;
mod deck;
mod decoder;
mod dimmer;
mod film;
mod growing;
mod habits;
mod mixer;
mod player;
mod probe;
mod queue;
mod seen;
mod settings;
mod speaker;
mod still;
mod stream;
mod stretch;
mod subtitles;
#[cfg(any(test, feature = "test-support"))]
pub mod testing;

pub use beside::{Beside, Way};
pub use decoder::{Decoder, Opened, PlayError, Request, decoder, is_called_music, plays};
pub use film::{
    Chapter, Cover, Film, Rate, Script, Size, SoundTrack, SubtitleTrack, Turned, Vision,
};
pub use growing::Growing;
pub use habits::{AtEnd, Habits};
pub use player::{Look, Make, Player, State, Stats};
pub use seen::Seen;
pub use settings::{Loudness, Speed, Volume};
pub use speaker::Output;
pub use still::{Still, Stills, cover_of, still_at};
pub use subtitles::{Cue, Run, Side, Source, SubtitleFile, Subtitles, subtitles_beside};

/// Keeps the screen on, for whoever shows a film.
pub use onyx_platform::awake;

/// Tells the desktop what is played, for whoever plays it.
pub use onyx_platform::now_playing;
