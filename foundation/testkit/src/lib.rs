//! Fixtures for tests. Only ever a dev-dependency.
//!
//! Everything here panics when it fails, because a test that cannot be set up
//! has failed.

mod tree;

pub use tree::Tree;
