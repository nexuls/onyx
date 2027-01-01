//! The bar below the files with which another program is answered.
//!
//! [`PickerBar`] knows what the program wants, and turns what is chosen into an answer. The
//! files themselves are drawn by another slice. The app tells the bar what is chosen there,
//! and hears a [`PickerEvent`] when the user is done.

mod actions;
mod picker_bar;

pub use actions::{Accept, CONTEXT, Leave, init, shortcuts};
pub use picker_bar::{Pick, PickerBar, PickerEvent};
