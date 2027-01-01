//! Onyx as the one that asks for files when another program opens or saves one (APP-23).
//!
//! The desktop starts this as a program of its own, which has only the dialogs. It uses the
//! settings and pinned folders of Onyx, but never writes them: the window of Onyx may be
//! open as well, and would not know of it.

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{AppContext as _, AsyncApp, Entity, QuitMode, Task};
use onyx_appearance_ui::AppearanceModel;
use onyx_browse::ViewSettings;
use onyx_core::AbsPath;
use onyx_picker::{Asked, Chooser, KnownTypes};
use onyx_places::{DriveService, Pins};

use crate::memory::Memory;
use crate::{in_effect, keys, thumbnails};

mod window;

#[cfg(test)]
mod tests;

/// Programs often ask again soon, and starting takes longer than waiting costs.
const LINGER: Duration = Duration::from_secs(30);

/// What a dialog begins with.
pub(crate) struct Beginning {
    pub(crate) folder: AbsPath,
    pub(crate) home: Option<AbsPath>,
    pub(crate) view: ViewSettings,
    pub(crate) pins: Pins,
    pub(crate) drives: Arc<dyn DriveService>,
    pub(crate) types: Arc<KnownTypes>,
}

/// Shows dialogs until nobody has asked for some time.
pub(crate) fn serve() {
    let chooser = match Chooser::start() {
        Ok(chooser) => chooser,
        Err(error) => return log::error!("nobody can ask for files: {error}"),
    };
    gpui_kit::application()
        .with_assets(onyx_ui::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            onyx_ui::init(cx);
            keys::init(cx);
            // Between two dialogs there is no window.
            cx.set_quit_mode(QuitMode::Explicit);
            let settings = onyx_platform::settings_folder();
            let memory = cx.background_spawn(async move { Memory::read(settings.as_ref()) });
            let service = onyx_platform::themes::service().into();
            let appearance = AppearanceModel::start(service, onyx_platform::settings_folder(), cx);
            cx.spawn(async move |cx| {
                let (appearance, mut memory) = (appearance.await, memory.await);
                cx.update(|cx| {
                    memory.share(cx);
                    in_effect::init(cx);
                    thumbnails::init(cx);
                });
                listen(&chooser, &appearance, cx).await;
                // Gives the name back, so the next question starts another one.
                drop(chooser);
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
}

async fn listen(chooser: &Chooser, appearance: &Entity<AppearanceModel>, cx: &mut AsyncApp) {
    let questions = chooser.questions();
    let types = cx.background_spawn(async { Arc::new(KnownTypes::read()) });
    let types = types.await;
    loop {
        let timer = cx.background_executor().timer(LINGER);
        let next = async { questions.recv().await.ok() };
        let asked = futures_lite::future::or(async { Some(next.await) }, async {
            timer.await;
            None
        });
        match asked.await {
            Some(Some(asked)) => {
                let begun = begin(&asked, Arc::clone(&types), cx).await;
                let Some(beginning) = begun else {
                    log::error!("there is no folder to begin in");
                    continue;
                };
                let appearance = appearance.clone();
                let opening = cx.update(|cx| window::open(asked, beginning, appearance, cx));
                if let Err(error) = opening.await {
                    log::error!("could not open the dialog: {error:#}");
                }
            }
            // The bus is gone, and with it everybody who could ask.
            Some(None) => return,
            None if cx.update(|cx| cx.windows().is_empty()) => return,
            None => {}
        }
    }
}

/// Reads what may have changed since the last dialog.
fn begin(asked: &Asked, types: Arc<KnownTypes>, cx: &AsyncApp) -> Task<Option<Beginning>> {
    let wanted = asked.question.folder.clone();
    cx.background_spawn(async move {
        let memory = Memory::read(onyx_platform::settings_folder().as_ref());
        let home = onyx_platform::home_folder();
        let places = [wanted, home.clone(), AbsPath::parse("/").ok()];
        let folder = places.into_iter().flatten().find_map(|it| nearest(&it))?;
        Some(Beginning {
            view: memory.view(),
            pins: memory.pins().clone(),
            drives: onyx_places::drives(),
            folder,
            home,
            types,
        })
    })
}

/// The folder itself, or the next one around it that is there.
fn nearest(folder: &AbsPath) -> Option<AbsPath> {
    let mut folder = folder.clone();
    while !folder.as_path().is_dir() {
        folder = folder.parent()?;
    }
    Some(folder)
}
