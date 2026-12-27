//! What a player is told, and what it tells the app.

use gpui_kit::Action;
use gpui_kit::assets::IconName;

/// Whether a film begins by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    /// The user has opened it.
    AtOnce,
    /// It only shows its first picture. The user looks through files, or Onyx has just
    /// started with the tabs of the last time.
    WhenAsked,
}

/// How much room a player has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extent {
    /// The tab, card or sidebar that it is in.
    Inside,
    /// All of the window.
    Theatre,
    /// All of the screen.
    Full,
    /// A card in a corner of the window, while the user does something else.
    Small,
}

/// What the app has to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerEvent {
    /// Give it more room, or less. It is told with [`super::PlayerView::set_extent`].
    ExtentWanted(Extent),
    /// Take the keys back. The user is done with it for now, but it goes on.
    KeysLeft,
}

/// A button that the app adds. It sends a command, which the app hears.
pub struct PlayerTool {
    /// How it looks.
    pub icon: IconName,
    /// What it does, in words.
    pub words: &'static str,
    /// The command.
    pub action: Box<dyn Action>,
}
