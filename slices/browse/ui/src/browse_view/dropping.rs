//! Files that are dragged out of the list, and files that are dropped on it
//! (TRN-08).
//!
//! Dragging a chosen entry carries all that are chosen. Dragging any other draws
//! a rubber band instead, which `band` does.
//!
//! The list is one single target and finds the folder below the pointer itself.
//! If each row were a target, a row that refuses files would keep them from the
//! folder around it.

use gpui_kit::prelude::*;
use gpui_kit::{App, Bounds, Context, DragMoveEvent, ExternalPaths, Pixels, Point, Window, div};
use onyx_core::{EntryName, NonEmpty};
use onyx_ui::tokens::{radius, space};
use onyx_ui::{ActiveStrata as _, CarriedFile, CarriedFiles, Held, ToHsla as _, Wish};

use super::BrowseView;
use super::band::LEAST;
use crate::BrowseEvent;

/// Files above the list, on their way.
pub(super) struct Aim {
    held: Held,
    wish: Wish,
    /// Where the pointer is, in the window.
    pub(super) pointer: Point<Pixels>,
    /// Where they would go. `None` if nothing here takes them.
    target: Option<Target>,
}

/// What takes the files.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Target {
    /// The folder on screen.
    Here,
    /// A folder in it.
    Folder(EntryName),
}

impl BrowseView {
    /// Lets files be dropped anywhere on the list.
    pub(super) fn with_drops<E: InteractiveElement>(list: E, cx: &mut Context<Self>) -> E {
        list.on_drag_move(
            cx.listener(|view, event: &DragMoveEvent<CarriedFiles>, window, cx| {
                let held = Held::from(event.drag(cx));
                view.aim(held, event.event.position, event.bounds, window, cx);
            }),
        )
        .on_drag_move(
            cx.listener(|view, event: &DragMoveEvent<ExternalPaths>, window, cx| {
                // Files of other apps have to be copied for asking, so those who
                // are far away do not ask.
                if event.bounds.contains(&event.event.position) {
                    let held = Held::from(event.drag(cx));
                    view.aim(held, event.event.position, event.bounds, window, cx);
                } else if view.aim.take().is_some() {
                    cx.notify();
                }
            }),
        )
        .on_drop(cx.listener(|view, files: &CarriedFiles, window, cx| {
            view.receive_files(&Held::from(files), window, cx);
        }))
        .on_drop(cx.listener(|view, files: &ExternalPaths, window, cx| {
            view.receive_files(&Held::from(files), window, cx);
        }))
        // A key can change what will happen while the mouse rests.
        .on_modifiers_changed(|_, window, cx| {
            if cx.has_active_drag() {
                window.refresh();
            }
        })
    }

    /// What is picked up when a chosen entry is dragged.
    pub(crate) fn pick_up(&self) -> Option<NonEmpty<CarriedFile>> {
        let rows = self.selection.rows(self.rows()?)?;
        let files = rows.iter().map(|row| CarriedFile {
            path: self.folder().join(&row.name),
            category: row.category,
        });
        NonEmpty::from_items(files)
    }

    /// Follows the pointer. Every list on screen hears about every movement.
    fn aim(
        &mut self,
        held: Held,
        pointer: Point<Pixels>,
        area: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let before = self.aim.take();
        self.strayed |= !self.is_near_press(pointer);
        if area.contains(&pointer) {
            let wish = Wish::held(window.modifiers());
            let target = self.target(&held, wish, pointer, cx);
            self.aim = Some(Aim {
                held,
                wish,
                pointer,
                target,
            });
            self.scroll_at_edge(window, cx);
        }
        let target = |aim: &Option<Aim>| aim.as_ref().and_then(|aim| aim.target.clone());
        if target(&before) != target(&self.aim) {
            cx.notify();
        }
    }

    /// The page moved below the pointer.
    pub(super) fn aim_again(&mut self, cx: &mut Context<Self>) {
        if let Some(mut aim) = self.aim.take() {
            aim.target = self.target(&aim.held, aim.wish, aim.pointer, cx);
            self.aim = Some(aim);
            cx.notify();
        }
    }

    /// The drag may end elsewhere, and nobody tells.
    pub(super) fn forget_old_aim(&mut self, cx: &App) {
        if !cx.has_active_drag() {
            self.aim = None;
        }
    }

    fn target(&self, held: &Held, wish: Wish, at: Point<Pixels>, cx: &App) -> Option<Target> {
        let rows = self.rows().filter(|_| !self.only_picks())?;
        let row = if rows.is_empty() || !self.list_area().contains(&at) {
            None
        } else {
            let position = self.lattice(cx).at(self.on_page(at));
            position.and_then(|position| rows.get(position))
        };
        // On a folder that cannot take them, they must not end up beside it.
        let (target, folder) = match row.filter(|row| row.kind.opens_as_folder()) {
            Some(row) => (
                Target::Folder(row.name.clone()),
                self.folder().join(&row.name),
            ),
            None => (Target::Here, self.folder().clone()),
        };
        held.fits(&folder, wish).then_some(target)
    }

    fn receive_files(&mut self, held: &Held, window: &mut Window, cx: &mut Context<Self>) {
        self.aim = None;
        cx.notify();
        let at = window.mouse_position();
        // A hand that trembled while it clicked. GPUI sends no click then.
        let from_here = held.folder() == Some(self.folder().as_path());
        if from_here && !self.strayed && self.is_near_press(at) {
            return self.click_where_pressed(cx);
        }
        let wish = Wish::held(window.modifiers());
        let into = match self.target(held, wish, at, cx) {
            Some(Target::Here) => self.folder().clone(),
            Some(Target::Folder(name)) => self.folder().join(&name),
            None => return,
        };
        if let Some(files) = held.dropped(wish) {
            cx.emit(BrowseEvent::FilesDropped { files, into });
        }
    }

    fn is_near_press(&self, at: Point<Pixels>) -> bool {
        let moved = at - self.pressed.position;
        moved.x.abs().max(moved.y.abs()) < LEAST
    }

    /// Whether files would go into this folder of the list.
    pub(crate) fn is_target(&self, name: &EntryName) -> bool {
        let target = self.aim.as_ref().and_then(|aim| aim.target.as_ref());
        matches!(target, Some(Target::Folder(target)) if target == name)
    }

    /// A frame around the list while it takes the files itself.
    pub(super) fn target_frame(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let target = self.aim.as_ref()?.target.as_ref()?;
        let accent = cx.strata().palette().accent.hsla();
        let frame = div()
            .absolute()
            .inset(space::TIGHT)
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(accent)
            .bg(accent.opacity(0.06));
        (*target == Target::Here).then_some(frame)
    }
}
