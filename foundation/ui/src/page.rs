//! What pages of text have in common, such as Markdown and the texts of office programs: the
//! colours, a column that is good to read, and empty space at the end.
//!
//! The text itself is a `TextView` of the Kit. Whoever shows one gives it the [`style`], the
//! text [`with_end`], a [`Space`] among its plugins, and puts it into a [`column`].

pub use column::column;
pub use look::{bright, style};
pub use space::{Space, with_end};

mod column;
mod look;
mod space;
