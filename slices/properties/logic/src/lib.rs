//! Everything about chosen files, and who may do what with them.
//!
//! [`Facts`] are read once, when the dialog opens. A [`Draft`] holds what the user has
//! changed since, for many files at once, and becomes an edit when it is applied. The
//! edit is not carried out here: it is a job with undo, which another slice does.
//! [`measure`], [`metadata`] and [`sums`] take long and run beside the dialog.

mod checksum;
mod draft;
mod facts;
mod grid;
mod measure;
mod metadata;
mod shared;

pub use checksum::{Comparison, Sum, SumJob, SumProgress, Sums, compare, sums};
pub use draft::{Draft, Warning};
pub use facts::{Editable, Facts, Kinds};
pub use grid::{Grid, Mark};
pub use measure::{MeasureJob, measure};
pub use metadata::helper::{MetadataError, MetadataJob, is_helper, metadata, serve};
pub use metadata::{Content, Detail};
/// What the interface needs to know of files and jobs.
pub use onyx_fs::{Details, Inode, Measured};
pub use onyx_jobs::{Control, Event};
pub use onyx_platform::accounts::Accounts;
pub use onyx_platform::apps::{App, AppService, FileKind, NoApps};
pub use shared::Shared;
