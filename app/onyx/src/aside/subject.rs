//! [`Subject`]: what the sidebar is about, and which tabs it has for that.

use std::time::SystemTime;

use onyx_browse_ui::BrowseView;
use onyx_core::{AbsPath, ByteSize, Category, EntryKind, LinkTarget, NonEmpty};
use onyx_properties::Kinds;
use onyx_properties_ui::Page;

/// Each of so many is looked at. With more, the drive would be busy at every choice.
const FEW: usize = 200;

/// Two that are equal need no second look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Subject {
    /// The only one that is chosen, in one state, if it has content.
    File {
        path: AbsPath,
        category: Category,
        modified: Option<SystemTime>,
    },
    /// The only one that is chosen, or the folder on screen if nothing is.
    Folder { path: AbsPath },
    /// The only one that is chosen, if it is a pipe, a broken link or the like.
    Strange { path: AbsPath },
    /// More than one.
    Several(NonEmpty<AbsPath>),
    /// So many that only that is said which is known already.
    Many {
        kinds: Kinds,
        size: Option<ByteSize>,
    },
}

/// What can be in front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tab {
    /// What the file looks like.
    Preview,
    /// What is known of it.
    Properties(Page),
}

impl Subject {
    pub(super) fn of(files: &BrowseView) -> Self {
        let folder = files.folder();
        let Some(rows) = files.chosen_rows() else {
            return Self::Folder {
                path: folder.clone(),
            };
        };
        if rows.count() == 1 {
            let row = rows.first();
            let path = folder.join(&row.name);
            return match row.kind {
                EntryKind::Folder | EntryKind::Link(LinkTarget::Folder) => Self::Folder { path },
                EntryKind::File { .. } | EntryKind::Link(LinkTarget::File { .. }) => Self::File {
                    path,
                    category: row.category,
                    modified: row.modified,
                },
                EntryKind::Link(LinkTarget::Special | LinkTarget::Broken)
                | EntryKind::Special
                | EntryKind::Unreadable => Self::Strange { path },
            };
        }
        if rows.count() <= FEW {
            return Self::Several(rows.map(|row| folder.join(&row.name)));
        }
        let mut kinds = Kinds::default();
        let mut size = 0_u64;
        for row in rows.iter() {
            match row.kind {
                EntryKind::Folder => kinds.folders += 1,
                EntryKind::Link(_) => kinds.links += 1,
                EntryKind::File { size: more } => {
                    kinds.files += 1;
                    size = size.saturating_add(more.bytes());
                }
                EntryKind::Special | EntryKind::Unreadable => kinds.files += 1,
            }
        }
        Self::Many {
            // The size of folders is unknown, so a mixture would show too little.
            size: (kinds.folders == 0).then(|| ByteSize::new(size)),
            kinds,
        }
    }

    /// Whether it is the same file, perhaps in another state.
    pub(super) fn is_about_the_same(&self, other: &Self) -> bool {
        match (self.items(), other.items()) {
            (Some(ours), Some(theirs)) => ours == theirs,
            _ => false,
        }
    }

    /// What the properties are about. `None` if there are too many.
    pub(super) fn items(&self) -> Option<NonEmpty<AbsPath>> {
        match self {
            Self::File { path, .. } | Self::Folder { path } | Self::Strange { path } => {
                Some(NonEmpty::one(path.clone()))
            }
            Self::Several(items) => Some(items.clone()),
            Self::Many { .. } => None,
        }
    }

    /// The tabs that have something to say, the most useful first.
    pub(super) const fn tabs(&self) -> &'static [Tab] {
        use Page::{Checksums, Details, General, Permissions};
        use Tab::{Preview, Properties};
        match self {
            Self::File { .. } => &[
                Preview,
                Properties(General),
                Properties(Permissions),
                Properties(Checksums),
                Properties(Details),
            ],
            Self::Folder { .. } | Self::Strange { .. } => &[
                Properties(General),
                Properties(Permissions),
                Properties(Details),
            ],
            Self::Several(_) => &[Properties(General), Properties(Permissions)],
            Self::Many { .. } => &[Properties(General)],
        }
    }

    /// The tab in front, if the user wants this one. A folder has no preview, and the next
    /// file has one again.
    pub(super) fn front(&self, wanted: Tab) -> Tab {
        let tabs = self.tabs();
        if tabs.contains(&wanted) {
            wanted
        } else {
            Tab::Properties(Page::General)
        }
    }
}
