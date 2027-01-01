//! Onyx: starts the app and opens its window.
//!
//! This crate is the composition root. It creates windows and connects slices to
//! each other. Rules about files belong in the slices, not here.

// Windows would open a console beside the window. Developers keep it, to read the log.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod arriving;
mod aside;
mod begun;
mod closing;
mod doubt;
mod files;
mod in_effect;
mod keys;
mod log_lines;
mod memory;
mod menu;
mod own_app;
mod picker;
mod reader;
mod settings;
mod sharing;
mod shell;
mod start;
mod tab;
mod talk_ink;
mod terminal;
mod thumbnails;
mod tools;
mod trust;
mod unlock;
mod updates;
mod usage;
mod versions;
mod visiting;
mod web;

use std::sync::Arc;

use gpui_kit::component::TitleBar;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Entity, Result, Task, WindowOptions, px, size,
};

use onyx_appearance_ui::AppearanceModel;
use onyx_git::Git;
use onyx_git_ui::Repositories;
use onyx_places_ui::PlacesView;
use onyx_platform::together::{Meeting, Reception};
use onyx_player_ui::SeenFilms;
use onyx_terminal::Program;
use onyx_transfer::FileClipboard;
use onyx_transfer_ui::TransferModel;
use onyx_trash::{Source, Trash};
use onyx_ui::ActiveSettings as _;
use onyx_workbench::{TabContent, WindowSize, Workspace};

use memory::Memory;
use shell::{Models, Shell};
use start::Start;

// The driver lets any program of the same user control the app, so a build meant
// for people must never contain it.
#[cfg(all(feature = "driver", not(debug_assertions)))]
compile_error!("the `driver` feature is only for debug builds");

fn main() {
    // Before all else, since a helper must have no other threads and needs no window.
    if onyx_preview::is_helper() {
        return onyx_preview::serve();
    }
    if onyx_properties::is_helper() {
        return onyx_properties::serve();
    }
    if onyx_archive::is_helper() {
        return onyx_archive::serve();
    }
    if onyx_web::is_helper() {
        return onyx_web::serve();
    }

    log_lines::init();

    // Another program, in the way it is started and in what it shows.
    if std::env::args_os()
        .nth(1)
        .is_some_and(|it| it == onyx_platform::file_chooser::ARGUMENT)
    {
        return picker::serve();
    }

    let Some(arrival) = arriving::asked() else {
        return;
    };
    let reception = match arriving::look_around(&arrival) {
        Meeting::First(reception) => Some(reception),
        Meeting::Alone => None,
        // The other one shows it.
        Meeting::PassedOn => return,
    };

    gpui_kit::application()
        .with_assets(onyx_ui::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            onyx_ui::init(cx);
            keys::init(cx);

            // One window for now, so closing it ends the app.
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();

            let service = onyx_platform::themes::service().into();
            let settings = onyx_platform::settings_folder();
            let Some(start) = Start::of(&arrival) else {
                log::error!("there is no home folder, and no other to show");
                return cx.quit();
            };
            let memory = cx.background_spawn({
                let settings = settings.clone();
                async move { Memory::read(settings.as_ref()) }
            });
            let appearance = AppearanceModel::start(service, settings, cx);
            let arrivals = reception.as_ref().map(Reception::arrivals);
            let mut reception = reception;
            cx.spawn(async move |cx| {
                let appearance = appearance.await;
                // Read before the window opens, so that it never jumps.
                let memory = memory.await;
                let window = cx.update(|cx| {
                    let mut memory = memory;
                    memory.share(cx);
                    in_effect::init(cx);
                    sharing::init(cx);
                    let tabs = start.tabs(&mut memory, &cx.settings());
                    let memory = cx.new(|_| memory);
                    let remembered = memory.clone();
                    cx.on_app_quit(move |cx| {
                        // Before a new version starts, which has to be the first one then.
                        drop(reception.take());
                        // Nobody would hear of it any more.
                        let seen = SeenFilms::now(cx);
                        let written = remembered.update(cx, |memory, cx| {
                            memory.remember_films(seen, cx);
                            memory.write_now(cx)
                        });
                        updates::end_after(written, cx);
                        Task::ready(())
                    })
                    .detach();
                    open_window(appearance, memory, tabs, cx)
                });
                match window.await {
                    Ok((window, shell)) => cx.update(|cx| {
                        arriving::begin(arrival, window, &shell, cx);
                        arriving::follow(arrivals, window, shell, cx);
                    }),
                    // Without a window the app would keep running with nothing to show.
                    Err(error) => {
                        log::error!("could not open a window: {error:#}");
                        cx.update(|cx| cx.quit());
                    }
                }
            })
            .detach();
        });
}

/// Films go on where they were left, also after the next start.
fn follow_films(memory: &Entity<Memory>, cx: &mut App) {
    cx.set_global(SeenFilms(memory.read(cx).films().clone()));
    let memory = memory.clone();
    cx.observe_global::<SeenFilms>(move |cx| {
        let seen = cx.global::<SeenFilms>().0.clone();
        memory.update(cx, |memory, cx| memory.remember_films(seen, cx));
    })
    .detach();
}

fn open_window(
    appearance: Entity<AppearanceModel>,
    memory: Entity<Memory>,
    tabs: Workspace<TabContent>,
    cx: &mut App,
) -> Task<Result<(AnyWindowHandle, Entity<Shell>)>> {
    let options = WindowOptions {
        window_bounds: Some(start::bounds(memory.read(cx).session().window, cx)),
        window_min_size: Some(size(px(WindowSize::LEAST.0), px(WindowSize::LEAST.1))),
        app_id: Some("onyx".into()),
        // Otherwise a film stutters while the user works in another window, or saves energy.
        // The rest of Onyx draws only when something changes.
        inactive_frame_interval: None,
        low_power_frame_interval: None,
        ..TitleBar::window_options()
    };
    gpui_kit::open_window(options, cx, move |window, cx| {
        appearance.update(cx, |model, cx| model.follow(window, cx));
        thumbnails::init(cx);
        thumbnails::show_faces(cx);
        follow_films(&memory, cx);
        let home = onyx_platform::home_folder();
        let places = cx.new(|cx| {
            let pins = memory.read(cx).pins().clone();
            let folder = tabs.focused().tabs.current().folder();
            let mut places = PlacesView::new(
                folder,
                pins,
                Trash::CAN_BE_LISTED,
                onyx_places::drives(),
                cx,
            );
            places.follow(cx);
            places
        });
        let trash = Source {
            trash: Trash::new(onyx_platform::trash_folder()),
            mounts: onyx_platform::volumes::mounts,
        };
        let clipboard = Arc::new(FileClipboard::default());
        let transfers = cx.new(|_| TransferModel::new(clipboard, trash.trash.clone()));
        let known = memory.read(cx).repositories().clone();
        let models = Models {
            repositories: cx.new(|_| Repositories::new(Arc::new(Git::find), known)),
            appearance,
            places,
            memory,
            transfers,
            trash,
            terminal: Arc::new(onyx_platform::open_terminal),
            shell: Program::UsersShell,
            apps: onyx_apps::service(),
            updates: updates::model(cx),
        };
        cx.new(|cx| Shell::new(models, &tabs, home, window, cx))
    })
}
