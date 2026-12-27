//! Films let go of a drive that shall leave, since the system does not eject one that is in
//! use. A paused film in a tab behind the others would be enough to keep it.

use gpui_kit::{App, Context, Global};
use onyx_core::AbsPath;

use super::{PlayerView, Start};

/// The folder of the drive that leaves, or left last.
struct Leaving(AbsPath);

impl Global for Leaving {}

/// Closes all films below this folder. Each is opened again when it shall go on.
pub fn let_go_of(folder: &AbsPath, cx: &mut App) {
    cx.set_global(Leaving(folder.clone()));
}

impl PlayerView {
    /// Listens for as long as there is the view.
    pub(super) fn mind_drives(cx: &mut Context<Self>) {
        cx.observe_global::<Leaving>(|view, cx| {
            let folder = cx.global::<Leaving>().0.clone();
            if view.path.as_path().starts_with(folder.as_path()) {
                view.let_go_of_file(cx);
            }
        })
        .detach();
    }

    fn let_go_of_file(&mut self, cx: &mut Context<Self>) {
        self.start = Start::WhenAsked;
        self.close_words();
        self.act(cx, onyx_player::Player::let_go);
    }
}
