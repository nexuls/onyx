//! What Onyx is asked to show, by its command line, by the desktop and by later starts.
//!
//! Only one Onyx runs. A later start hands over what it was started for and ends, so
//! everything opens in the window that is there.

use std::env;

use async_channel::Receiver;
use gpui_kit::{AnyWindowHandle, App, Entity};
use onyx_core::Destination;
use onyx_platform::file_manager;
use onyx_platform::together::{Arrival, Heard, Meeting, meet};

use crate::shell::Shell;

/// What this start is for. `None` if a program had a wish, but has given it up.
pub(crate) fn asked() -> Option<Arrival> {
    let mut arguments = env::args_os().skip(1).peekable();
    if arguments
        .peek()
        .is_some_and(|first| first == file_manager::ARGUMENT)
    {
        return file_manager::called();
    }
    let working = env::current_dir().unwrap_or_default();
    let places = arguments.filter_map(|argument| {
        Destination::parse(&argument, &working)
            .inspect_err(|error| log::warn!("cannot show {}: {error}", argument.display()))
            .ok()
    });
    Some(Arrival {
        places: places.collect(),
        // GPUI uses it up for the first window, if there will be one.
        token: env::var("XDG_ACTIVATION_TOKEN").ok(),
    })
}

/// Looks for the Onyx that runs. One that a script drives is on its own, or it would act on
/// the one of the developer.
pub(crate) fn look_around(arrival: &Arrival) -> Meeting {
    if cfg!(feature = "driver") && env::var_os("ONYX_JOIN").is_none() {
        return Meeting::Alone;
    }
    meet(arrival)
}

/// Completes the first window, which has only one folder so far.
pub(crate) fn begin(
    arrival: Arrival,
    window: AnyWindowHandle,
    shell: &Entity<Shell>,
    cx: &mut App,
) {
    if arrival.places.is_empty() {
        return;
    }
    let shown = window.update(cx, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.arrive(arrival, window, cx));
    });
    if let Err(error) = shown {
        log::warn!("the window has gone again: {error:#}");
    }
}

/// Shows whatever arrives while the window is open. What comes later is refused, and the
/// start that brought it opens a window of its own.
pub(crate) fn follow(
    arrivals: Option<Receiver<Heard>>,
    window: AnyWindowHandle,
    shell: Entity<Shell>,
    cx: &App,
) {
    let Some(arrivals) = arrivals else {
        return;
    };
    cx.spawn(async move |cx| {
        while let Ok(heard) = arrivals.recv().await {
            let shown = window.update(cx, |_, window, cx| {
                let arrival = heard.take();
                shell.update(cx, |shell, cx| shell.arrive(arrival, window, cx));
            });
            if shown.is_err() {
                return;
            }
        }
    })
    .detach();
}
