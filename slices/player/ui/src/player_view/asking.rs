//! What the app asks a player about its film.

use super::{Content, PlayerView};
use onyx_player::State;

impl PlayerView {
    /// How many times as wide as high the film is, once that is known. Songs have no shape.
    #[must_use]
    pub fn shape(&self) -> Option<f32> {
        let film = match &self.content {
            Content::Known(film) => film,
            Content::Playing(player) => player.film(),
            Content::Reading { .. } | Content::Failed(_) => return None,
        };
        let size = film.vision.as_ref()?.size;
        #[expect(clippy::cast_precision_loss, reason = "no film has millions of pixels")]
        let shape = size.width() as f32 / size.height() as f32;
        Some(shape)
    }

    /// Whether it has something on screen, or knows that there is nothing.
    #[must_use]
    pub fn is_settled(&self) -> bool {
        match &self.content {
            Content::Reading { .. } | Content::Known(_) => false,
            Content::Playing(player) => {
                player.picture().is_some() || player.film().vision.is_none()
            }
            Content::Failed(_) => true,
        }
    }

    /// Whether it goes on.
    #[must_use]
    pub fn is_playing(&self) -> bool {
        self.player()
            .is_some_and(|player| matches!(player.state(), State::Playing | State::Waiting))
    }

    /// Whether the user has stopped it on the way, and may let it go on.
    #[must_use]
    pub fn is_paused(&self) -> bool {
        self.player()
            .is_some_and(|player| player.state() == State::Paused)
    }

    /// Whether there is nothing to see. Until the file is read, its name tells.
    #[must_use]
    pub fn is_song(&self) -> bool {
        match &self.content {
            Content::Known(film) => film.vision.is_none(),
            Content::Playing(player) => player.film().vision.is_none(),
            Content::Reading { .. } | Content::Failed(_) => {
                onyx_player::is_called_music(&self.path)
            }
        }
    }
}
