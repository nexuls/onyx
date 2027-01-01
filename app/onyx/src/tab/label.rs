//! What a tab says about its content.

use gpui_kit::SharedString;
use gpui_kit::assets::IconName;
use onyx_core::{AbsPath, Category};
use onyx_git::DiffOf;
use onyx_ui::Logo;
use onyx_workbench_ui::{TabLabel, TabState};

/// The name of the folder. The home folder has one of its own.
pub(super) fn of_folder(folder: &AbsPath, home: Option<&AbsPath>) -> TabLabel {
    let is_home = home == Some(folder);
    let (title, icon) = if is_home {
        ("Home".into(), IconName::House)
    } else {
        (name(folder), IconName::Folder)
    };
    TabLabel {
        title,
        icon: icon.into(),
        folder: Some(folder.clone()),
        state: TabState::Idle,
    }
}

/// The name of the file.
pub(super) fn of_file(file: &AbsPath, state: TabState) -> TabLabel {
    TabLabel {
        title: name(file),
        icon: IconName::FileText.into(),
        folder: None,
        state,
    }
}

/// The name of a file that is looked at.
pub(super) fn of_viewed(file: &AbsPath, category: Category, state: TabState) -> TabLabel {
    let label = of_file(file, state);
    if category != Category::Image {
        return label;
    }
    TabLabel {
        icon: IconName::Image.into(),
        ..label
    }
}

/// The name of a document that is presented. Closing it would end the talk.
pub(super) fn of_talk(file: &AbsPath) -> TabLabel {
    TabLabel {
        icon: IconName::Presentation.into(),
        ..of_file(file, TabState::Running)
    }
}

/// The talk of somebody else. Closing it ends the visit without a question, since nothing is
/// lost with that.
pub(super) fn of_visit(title: SharedString) -> TabLabel {
    TabLabel {
        title,
        icon: IconName::Presentation.into(),
        folder: None,
        state: TabState::Idle,
    }
}

/// The name of a film or a song.
pub(super) fn of_film(file: &AbsPath, is_song: bool, state: TabState) -> TabLabel {
    let icon = if is_song {
        IconName::Music
    } else {
        IconName::Film
    };
    TabLabel {
        icon: icon.into(),
        ..of_file(file, state)
    }
}

/// The name of an archive.
pub(super) fn of_archive(file: &AbsPath, state: TabState) -> TabLabel {
    TabLabel {
        icon: IconName::FileArchive.into(),
        ..of_file(file, state)
    }
}

/// What the page calls itself.
pub(super) fn of_page(title: SharedString, state: TabState) -> TabLabel {
    TabLabel {
        title,
        icon: IconName::Globe.into(),
        folder: None,
        state,
    }
}

/// The name of the program that runs, or else of the folder. Closing would end
/// the program.
pub(super) fn of_terminal(
    folder: &AbsPath,
    home: Option<&AbsPath>,
    running: Option<&str>,
) -> TabLabel {
    let (title, state) = match running {
        Some(program) => (program.to_owned().into(), TabState::Running),
        None => (of_folder(folder, home).title, TabState::Idle),
    };
    TabLabel {
        title,
        icon: IconName::SquareTerminal.into(),
        folder: None,
        state,
    }
}

/// Where nothing is open yet.
pub(super) fn of_start() -> TabLabel {
    TabLabel {
        title: "Start".into(),
        icon: Logo::Geode.into(),
        folder: None,
        state: TabState::Idle,
    }
}

/// The folder, with the sign for a repository.
pub(super) fn of_repository(folder: &AbsPath) -> TabLabel {
    TabLabel {
        title: name(folder),
        icon: IconName::GitBranch.into(),
        folder: None,
        state: TabState::Idle,
    }
}

/// The folder, with the sign for numbers about it.
pub(super) fn of_insight(folder: &AbsPath) -> TabLabel {
    TabLabel {
        icon: IconName::ChartNoAxesCombined.into(),
        ..of_repository(folder)
    }
}

/// What is analysed, if it is something.
pub(super) fn of_usage(title: SharedString) -> TabLabel {
    TabLabel {
        title,
        icon: IconName::ChartPie.into(),
        folder: None,
        state: TabState::Idle,
    }
}

/// The file or folder, with the sign for what was before.
pub(super) fn of_history(path: &AbsPath) -> TabLabel {
    TabLabel {
        title: name(path),
        icon: IconName::RotateCcwClock.into(),
        folder: None,
        state: TabState::Idle,
    }
}

/// A commit, or what is not committed.
pub(super) fn of_changes(title: SharedString, of: &DiffOf, state: TabState) -> TabLabel {
    let icon = match of {
        DiffOf::Current => IconName::FileDiff,
        DiffOf::Commit(_) => IconName::GitCommitHorizontal,
    };
    TabLabel {
        title,
        icon: icon.into(),
        folder: None,
        state,
    }
}

/// The last part of a path, or all of it for the root of a drive.
pub(crate) fn name(path: &AbsPath) -> SharedString {
    match path.name() {
        Some(name) => name.display().to_string().into(),
        None => path.as_path().display().to_string().into(),
    }
}
