//! Films and music on screen, with controls and keys like those of `YouTube` (PLY-01 to
//! PLY-11).
//!
//! A [`PlayerView`] fills whatever room it gets: a tab, a card or the sidebar. When it shall
//! be larger than that, it asks the app, which alone knows the window.

mod actions;
mod habits;
mod languages;
mod player_view;
mod pointer;
mod time;

pub use actions::{CONTEXT, init, shortcuts};
pub use habits::{follow_playing, playing};
pub use onyx_player::Way;
pub use player_view::{Extent, PlayerEvent, PlayerTool, PlayerView, SeenFilms, Start, let_go_of};
