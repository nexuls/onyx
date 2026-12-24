//! Work that takes long: copying, deleting, and later archives and searches.
//!
//! Each job has a thread of its own, because it spends its time waiting for a
//! disk. It can be paused and cancelled, tells how far it is, and may ask the
//! user something. This crate knows nothing about what the work is.

mod control;
mod job;

pub use control::{Control, State};
pub use job::{Event, Job, Question, Worker};
