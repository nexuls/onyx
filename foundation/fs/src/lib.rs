//! Reads and writes the file system without losing data.
//!
//! Every change Onyx makes to a disk goes through this crate, so the rules in
//! `.agents/architecture/data-safety.md` are kept in one place. Other crates are
//! stopped by clippy when they call the write functions of `std::fs`.

mod category;
mod change;
mod count;
mod details;
mod fields;
mod measure;
pub mod own_file;
pub mod own_folder;
pub mod own_program;
mod read;
mod settings_file;
mod stored_path;
mod trash;
mod watch;
mod watch_many;
mod watch_paths;
mod weigh;
mod wording;

pub use category::category_by_name;
pub use change::{
    AccessChange, AccessReport, ChangeError, ConfirmedDelete, Copied, Copying, Deleted,
    FileContent, NewFile, Original, ReadFileError, RewriteError, Seen, Staging, Stamp, WebMark,
    change_access, copy_file, copy_link, create_file, create_folder, create_link, delete,
    finish_folder, finish_new_folder, is_inside, is_on_volume_of, open_file, read_file,
    remove_empty_folder, rename, restore_access, rewrite, second_name, write_link, write_new,
};
pub use count::count_children;
pub use details::{Details, Inode, read_details};
pub use fields::{Field, Fields};
pub use measure::{Measured, measure};
pub use read::{FolderError, read_entry, read_folder};
pub use settings_file::{SettingsFile, SettingsProblem, Stored};
pub use stored_path::{path_from_text, path_to_text};
pub use trash::{ConfirmedErase, Trash, TrashEntry, TrashFolder, TrashedItem, erase};
pub use watch::{FolderWatch, Hint, WatchError};
pub use watch_many::FoldersWatch;
pub use watch_paths::{Change, PathsWatch, Reach};
pub use weigh::{Weighed, WeighedKind, volume_id, weigh_folder};

/// The JSON of settings files, for the macros of this crate.
#[doc(hidden)]
pub use serde_json::Value as Json;
