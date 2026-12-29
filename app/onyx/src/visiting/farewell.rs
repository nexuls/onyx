//! Has speakers hear of the end of a visit, also when its tab or all of Onyx is closed.

use gpui_kit::{App, Entity, Global, Task, WeakEntity};
use onyx_guests_ui::Visiting;

/// All visits that go on, and the last words of others that are on their way.
#[derive(Default)]
struct Visits {
    open: Vec<WeakEntity<Visiting>>,
    ending: Vec<Task<()>>,
}

impl Global for Visits {}

/// Call once at the start.
pub(super) fn init(cx: &mut App) {
    cx.set_global(Visits::default());
    cx.on_app_quit(|cx| {
        let Visits { open, mut ending } = std::mem::take(cx.global_mut::<Visits>());
        for visiting in open.into_iter().filter_map(|it| it.upgrade()) {
            ending.push(visiting.update(cx, Visiting::leave));
        }
        async move {
            for task in ending {
                task.await;
            }
        }
    })
    .detach();
}

/// Has this one say goodbye if Onyx is closed.
pub(super) fn note(visiting: &Entity<Visiting>, cx: &mut App) {
    let visits = cx.default_global::<Visits>();
    visits.open.retain(|it| it.upgrade().is_some());
    visits.open.push(visiting.downgrade());
}

/// Its tab is closed.
pub(super) fn end(visiting: &Entity<Visiting>, cx: &mut App) {
    let ending = visiting.update(cx, Visiting::leave);
    let visits = cx.default_global::<Visits>();
    visits.ending.retain(|it| !it.is_ready());
    visits.ending.push(ending);
}
