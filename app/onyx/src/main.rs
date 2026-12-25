//! Onyx: starts the app and opens its window.
//!
//! This crate is the composition root. It creates windows and connects slices to
//! each other. Rules about files belong in the slices, not here.

mod files;
mod memory;
mod menu;
mod settings;
mod shell;
mod start;
mod terminal;

use std::sync::Arc;

use gpui_kit::component::TitleBar;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Entity, Result, Task, WindowOptions, px, size,
};

use onyx_appearance_ui::AppearanceModel;
use onyx_core::AbsPath;
use onyx_places_ui::PlacesView;
use onyx_transfer::FileClipboard;
use onyx_transfer_ui::TransferModel;
use onyx_trash::{Source, Trash};
use onyx_workbench::{WindowSize, Workspace};

use memory::Memory;
use shell::{Models, Shell};
use start::Start;

// The driver lets any program of the same user control the app, so a build meant
// for people must never contain it.
#[cfg(all(feature = "driver", not(debug_assertions)))]
compile_error!("the `driver` feature is only for debug builds");

fn main() {
    // `ONYX_LOG=debug` shows more. Warnings are always worth seeing.
    env_logger::init_from_env(env_logger::Env::new().filter_or("ONYX_LOG", "warn"));

    gpui_kit::application()
        .with_assets(onyx_ui::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            onyx_ui::init(cx);
            onyx_browse_ui::init(cx);
            onyx_transfer_ui::init(onyx_browse_ui::LIST_KEYS, onyx_browse_ui::VIEW_KEYS, cx);
            onyx_places_ui::init(cx);
            onyx_apps_ui::init(onyx_browse_ui::LIST_KEYS, cx);
            onyx_trash_ui::init(cx);
            onyx_workbench_ui::init(cx);
            settings::init(cx);
            terminal::init(cx);

            // One window for now, so closing it ends the app.
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();

            let service = onyx_platform::themes::service().into();
            let settings = onyx_platform::settings_folder();
            let Some(start) = Start::read() else {
                log::error!("there is no home folder, and no other to show");
                return cx.quit();
            };
            let memory = cx.background_spawn({
                let settings = settings.clone();
                async move { Memory::read(settings.as_ref()) }
            });
            let appearance = AppearanceModel::start(service, settings, cx);
            cx.spawn(async move |cx| {
                let appearance = appearance.await;
                // Read before the window opens, so that it never jumps.
                let memory = memory.await;
                let window = cx.update(|cx| {
                    let mut memory = memory;
                    let folders = start.folders(&mut memory);
                    let memory = cx.new(|_| memory);
                    let remembered = memory.clone();
                    cx.on_app_quit(move |cx| remembered.read(cx).write_now(cx))
                        .detach();
                    open_window(appearance, memory, folders, cx)
                });
                // Without a window the app would keep running with nothing to show.
                if let Err(error) = window.await {
                    log::error!("could not open a window: {error:#}");
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
        });
}

fn open_window(
    appearance: Entity<AppearanceModel>,
    memory: Entity<Memory>,
    folders: Workspace<AbsPath>,
    cx: &mut App,
) -> Task<Result<(AnyWindowHandle, Entity<Shell>)>> {
    let options = WindowOptions {
        window_bounds: Some(start::bounds(memory.read(cx).session().window, cx)),
        window_min_size: Some(size(px(WindowSize::LEAST.0), px(WindowSize::LEAST.1))),
        app_id: Some("onyx".into()),
        ..TitleBar::window_options()
    };
    gpui_kit::open_window(options, cx, move |window, cx| {
        appearance.update(cx, |model, cx| model.follow(window, cx));
        let home = onyx_platform::home_folder();
        let places = cx.new(|cx| {
            let pins = memory.read(cx).pins().clone();
            let folder = folders.focused().tabs.current().clone();
            let mut places = PlacesView::new(folder, pins, Trash::CAN_BE_LISTED, cx);
            places.follow(cx);
            places
        });
        let trash = Source {
            trash: Trash::new(onyx_platform::trash_folder()),
            mounts: onyx_platform::volumes::mounts,
        };
        let clipboard = Arc::new(FileClipboard::default());
        let transfers = cx.new(|_| TransferModel::new(clipboard, trash.trash.clone()));
        let models = Models {
            appearance,
            places,
            memory,
            transfers,
            trash,
            terminal: Arc::new(onyx_platform::open_terminal),
            apps: onyx_apps::service(),
        };
        cx.new(|cx| Shell::new(models, &folders, home, window, cx))
    })
}
