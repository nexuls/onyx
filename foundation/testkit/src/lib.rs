//! Fixtures for tests. Only ever a dev-dependency.
//!
//! Everything here panics when it fails, because a test that cannot be set up
//! has failed.

mod repo;
mod tree;

pub use repo::Repo;
pub use tree::Tree;
