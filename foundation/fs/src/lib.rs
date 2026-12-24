//! Reads and writes the file system without losing data.
//!
//! Every change Onyx makes to a disk goes through this crate, so the rules in
//! `.agents/architecture/data-safety.md` are kept in one place. Other crates are
//! stopped by clippy when they call the write functions of `std::fs`.

pub mod own_file;
