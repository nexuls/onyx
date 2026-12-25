//! Files that are dragged to a tab (TRN-08). They can be dropped on it, and
//! resting there brings the tab on screen, on the way to a folder inside.

use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{Context, DragMoveEvent, EntityId, ExternalPaths, Window};
use onyx_core::AbsPath;
use onyx_ui::{CarriedFiles, FileTarget as _};

use super::{Content, WorkspaceEvent, WorkspaceView};

/// Long enough to pass over a tab, or to drop something on it.
const PAUSE: Duration = Duration::from_millis(600);

impl<V: Content> WorkspaceView<V> {
    /// Lets a tab take files, if its view has a folder for them.
    pub(super) fn with_files<E: InteractiveElement>(
        tab: E,
        view: EntityId,
        folder: Option<AbsPath>,
        cx: &mut Context<Self>,
    ) -> E {
        let Some(into) = folder else {
            return tab;
        };
        let (target, this) = (into.clone(), cx.weak_entity());
        tab.on_drag_move(cx.listener(
            move |this, event: &DragMoveEvent<CarriedFiles>, window, cx| {
                this.linger(
                    view,
                    event.bounds.contains(&event.event.position),
                    window,
                    cx,
                );
            },
        ))
        .on_drag_move(cx.listener(
            move |this, event: &DragMoveEvent<ExternalPaths>, window, cx| {
                this.linger(
                    view,
                    event.bounds.contains(&event.event.position),
                    window,
                    cx,
                );
            },
        ))
        .take_files(
            move |held, wish| held.fits(&target, wish),
            move |files, _, cx| {
                let into = into.clone();
                // Fails only while the window closes.
                let _ = this.update(cx, |this, cx| {
                    this.lingering = None;
                    cx.emit(WorkspaceEvent::FilesDropped { files, into });
                });
            },
        )
    }

    /// Waits while files are above a tab, and then selects it.
    fn linger(&mut self, tab: EntityId, above: bool, window: &Window, cx: &mut Context<Self>) {
        let waits = self.lingering.as_ref().is_some_and(|(id, _)| *id == tab);
        if waits && !above {
            self.lingering = None;
        }
        if waits || !above {
            return;
        }
        let task = cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            // Fails only while the window closes.
            let _ = this.update_in(cx, |this, window, cx| {
                // Tabs may have moved, and the files may be gone.
                let spot = this.workspace.find(|view| view.entity_id() == tab);
                if let Some(spot) = spot.filter(|_| cx.has_active_drag()) {
                    this.select(spot, window, cx);
                }
            });
        });
        self.lingering = Some((tab, task));
    }
}
