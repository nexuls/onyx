//! The fields for permissions as a number, one for each grid of switches.

use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, SharedString, Window};
use onyx_properties::{Draft, Grid};

use super::PropertiesView;

/// Whose permissions a grid is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Target {
    Files,
    Folders,
    FilesInside,
    FoldersInside,
}

impl Target {
    pub(super) const ALL: [Self; 4] = [
        Self::Files,
        Self::Folders,
        Self::FilesInside,
        Self::FoldersInside,
    ];

    pub(super) const fn is_folders(self) -> bool {
        match self {
            Self::Folders | Self::FoldersInside => true,
            Self::Files | Self::FilesInside => false,
        }
    }

    pub(super) const fn title(self) -> &'static str {
        match self {
            Self::Files => "Files",
            Self::Folders => "Folders",
            Self::FilesInside => "Files inside",
            Self::FoldersInside => "Folders inside",
        }
    }

    /// Its switches, if there are any.
    pub(super) fn grid(self, draft: &mut Draft) -> Option<&mut Grid> {
        let inside = draft.inside.as_mut();
        match self {
            Self::Files => draft.files.as_mut(),
            Self::Folders => draft.folders.as_mut(),
            Self::FilesInside => inside.map(|(files, _)| files),
            Self::FoldersInside => inside.map(|(_, folders)| folders),
        }
    }

    pub(super) fn of(self, draft: &Draft) -> Option<&Grid> {
        let inside = draft.inside.as_ref();
        match self {
            Self::Files => draft.files.as_ref(),
            Self::Folders => draft.folders.as_ref(),
            Self::FilesInside => inside.map(|(files, _)| files),
            Self::FoldersInside => inside.map(|(_, folders)| folders),
        }
    }
}

/// One field for each of them.
pub(super) struct Numbers([Entity<InputState>; 4]);

impl Numbers {
    pub(super) fn new(window: &mut Window, cx: &mut Context<PropertiesView>) -> Self {
        // Empty means that some switches differ, or are left alone.
        let field = |target| {
            let empty = match target {
                Target::Files | Target::Folders => "mixed",
                Target::FilesInside | Target::FoldersInside => "as it is",
            };
            cx.new(|cx| InputState::new(window, cx).placeholder(empty))
        };
        Self(Target::ALL.map(field))
    }

    pub(super) const fn field(&self, target: Target) -> &Entity<InputState> {
        let [files, folders, files_inside, folders_inside] = &self.0;
        match target {
            Target::Files => files,
            Target::Folders => folders,
            Target::FilesInside => files_inside,
            Target::FoldersInside => folders_inside,
        }
    }

    /// Writes down how the switches stand.
    pub(super) fn show(&self, draft: &Draft, window: &mut Window, cx: &mut App) {
        for target in Target::ALL {
            let octal = target.of(draft).and_then(Grid::octal);
            let octal = SharedString::from(octal.unwrap_or_default());
            self.field(target).update(cx, |field, cx| {
                if field.value() != octal {
                    field.set_value(octal, window, cx);
                }
            });
        }
    }
}
