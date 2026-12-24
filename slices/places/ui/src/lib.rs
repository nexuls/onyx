//! The sidebar: folders and volumes to go to.
//!
//! [`PlacesView`] follows the places by itself. The app tells it which folder is
//! on screen, and hears a [`PlaceEvent`] when the user picks a place.

mod places_view;
mod wording;

pub use places_view::{PlaceEvent, PlacesView, init, shortcuts};
