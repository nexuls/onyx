//! What of a tab may have a history in a repository.

use gpui_kit::App;
use onyx_core::AbsPath;
use onyx_git_ui::Subject;

use super::TabView;

impl TabView {
    /// What it offers a history of: what is chosen in it, or else its folder,
    /// or the file that is open. Nothing if several are chosen.
    pub(crate) fn subject(&self, cx: &App) -> Option<Subject> {
        let file = |path: &AbsPath| Some(Subject::File(path.clone()));
        match self {
            Self::Folder(view) => {
                let view = view.read(cx);
                let one = view.chosen_file().map(Subject::File);
                let one = one.or_else(|| view.chosen_folder().map(Subject::Folder));
                let around = || Subject::Folder(view.folder().clone());
                one.or_else(|| view.chosen().is_none().then(around))
            }
            Self::File { view, .. } => file(view.read(cx).path()),
            Self::Viewer { view, .. } => file(view.read(cx).path()),
            Self::Player { view, .. } => file(view.read(cx).path()),
            Self::Archive { view, .. } => file(view.read(cx).path()),
            Self::Web { view, .. } => view.read(cx).file().as_ref().and_then(file),
            Self::Terminal(_)
            | Self::Start(_)
            | Self::Visit(_)
            | Self::Repository(_)
            | Self::Insight(_)
            | Self::Usage { .. }
            | Self::History(_)
            | Self::Changes { .. } => None,
        }
    }
}
