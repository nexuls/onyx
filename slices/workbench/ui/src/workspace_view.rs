//! [`WorkspaceView`]: the panes of a window, their tabs, and moving them.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Bounds, Context, Entity, EntityId, EventEmitter, Focusable, Pixels, Render,
    Task, Window, canvas, div,
};
use onyx_core::AbsPath;
use onyx_ui::{FileDrop, Glide};
use onyx_workbench::{Closing, PaneId, Spot, Workspace};

use self::dragging::Drag;
use self::overlay::Overlay;
use self::stage::Place;
use self::strip::StripMotion;
use crate::TabLabel;
use crate::dragged::{DraggedDivider, DraggedTab};

mod dragging;
mod files;
mod overlay;
mod pane;
mod scrolling;
mod stage;
mod strip;
mod strip_tab;
#[cfg(test)]
mod tests;

/// What can be shown in a tab.
pub trait Content: Render + Focusable {}
impl<V: Render + Focusable> Content for V {}

/// What the app draws around the tabs and the views of the panes.
///
/// There is no title bar, so the window buttons and the button for a hidden
/// sidebar need a place in the headers at the top of the window.
#[derive(Clone)]
pub struct Chrome {
    /// Before the tabs of the pane at the top left.
    pub leading: Slot,
    /// After the tabs of the pane at the top right.
    pub trailing: Slot,
    /// Below the view of every pane: something about it. Without anything there is no line either.
    pub footer: PaneSlot,
    /// After that, only in the pane at the bottom right: something about the window.
    pub corner: Slot,
}

/// Draws a piece of the frame. It must not read the workspace view, which is
/// busy while it draws.
type Slot = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// The same for one pane.
type PaneSlot = Rc<dyn Fn(PaneId, &mut Window, &mut App) -> Option<AnyElement>>;

type Describe<V> = Rc<dyn Fn(&V, &App) -> TabLabel>;

/// What the app has to do or to know.
#[derive(Clone, Debug)]
pub enum WorkspaceEvent<V> {
    /// Open another tab in the focused pane.
    NewTabWanted,
    /// A tab was closed. This was its place.
    Closed(Spot, Entity<V>),
    /// The user pressed a tab twice.
    PressedTwice(Entity<V>),
    /// Files were dropped on the tab of a view.
    FilesDropped {
        /// What was dropped.
        files: FileDrop,
        /// The folder of that tab.
        into: AbsPath,
    },
    /// The user wants to close a tab that would take something with it. It is
    /// still open. Ask, and then call [`WorkspaceView::close_anyway`].
    CloseDoubted(Entity<V>),
    /// The user closed the only tab there is. It is still open.
    LastTabCloseWanted,
}

/// The panes of a window.
pub struct WorkspaceView<V> {
    workspace: Workspace<Entity<V>>,
    describe: Describe<V>,
    chrome: Chrome,
    drag: Option<Drag>,
    /// Shared with the tab under the pointer, which hides inside a strip.
    in_strip: Rc<Cell<bool>>,
    /// The tab that files are held above, and what brings it on screen soon.
    lingering: Option<(EntityId, Task<()>)>,
    /// A border follows the pointer, so panes must not lag behind it.
    resizing: bool,

    // What was drawn last, to find out what is under the pointer.
    bounds: Bounds<Pixels>,
    cards: Vec<(PaneId, Bounds<Pixels>)>,
    strips: HashMap<PaneId, Bounds<Pixels>>,

    // What is on its way to its place.
    areas: HashMap<PaneId, Place>,
    strip_motion: HashMap<PaneId, StripMotion>,
    /// The tab each pane shows, and how visible it is already.
    arrivals: HashMap<PaneId, (EntityId, Glide<f32>)>,
    overlay: Overlay,
}

impl<V: Content> EventEmitter<WorkspaceEvent<V>> for WorkspaceView<V> {}

impl<V: Content> WorkspaceView<V> {
    /// Shows these panes. `describe` says what is written on a tab.
    pub fn new(
        workspace: Workspace<Entity<V>>,
        describe: impl Fn(&V, &App) -> TabLabel + 'static,
        chrome: Chrome,
    ) -> Self {
        Self {
            workspace,
            describe: Rc::new(describe),
            chrome,
            drag: None,
            lingering: None,
            in_strip: Rc::default(),
            resizing: false,
            bounds: Bounds::default(),
            cards: Vec::new(),
            strips: HashMap::new(),
            areas: HashMap::new(),
            strip_motion: HashMap::new(),
            arrivals: HashMap::new(),
            overlay: Overlay::default(),
        }
    }

    /// The panes and tabs.
    #[must_use]
    pub fn workspace(&self) -> &Workspace<Entity<V>> {
        &self.workspace
    }

    /// The view that commands act on.
    #[must_use]
    pub fn current(&self) -> &Entity<V> {
        self.workspace.focused().tabs.current()
    }

    /// What is written on a tab.
    pub fn label(&self, view: &Entity<V>, cx: &App) -> TabLabel {
        (self.describe)(view.read(cx), cx)
    }

    /// Changes panes or tabs, and focuses the current view afterwards.
    pub fn change(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Workspace<Entity<V>>),
    ) {
        change(&mut self.workspace);
        self.focus(window, cx);
        cx.notify();
    }

    /// Gives the keyboard to the current view.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        let handle = self.current().focus_handle(cx);
        window.focus(&handle, cx);
    }

    /// Closes a tab, and its pane with the last one in it. If something would be
    /// lost with it, the app is told instead.
    pub fn close(&mut self, spot: Spot, window: &mut Window, cx: &mut Context<Self>) {
        let pane = self.workspace.pane(spot.pane);
        let view = pane.and_then(|pane| pane.tabs.iter().nth(spot.position));
        let several = self.workspace.count() > 1 || pane.is_some_and(|pane| pane.tabs.count() > 1);
        if let Some(view) = view.filter(|_| several).cloned()
            && self.label(&view, cx).state.is_precious()
        {
            cx.emit(WorkspaceEvent::CloseDoubted(view));
            return;
        }
        self.close_at(spot, window, cx);
    }

    /// Closes the tab of a view, whatever is lost with it.
    pub fn close_anyway(&mut self, view: EntityId, window: &mut Window, cx: &mut Context<Self>) {
        // It may have been closed while the user was thinking.
        if let Some(spot) = self.workspace.find(|found| found.entity_id() == view) {
            self.close_at(spot, window, cx);
        }
    }

    fn close_at(&mut self, spot: Spot, window: &mut Window, cx: &mut Context<Self>) {
        match self.workspace.close(spot) {
            Closing::Closed(view) => {
                self.focus(window, cx);
                cx.emit(WorkspaceEvent::Closed(spot, view));
                cx.notify();
            }
            Closing::OnlyTab => cx.emit(WorkspaceEvent::LastTabCloseWanted),
            Closing::NoSuchTab => {}
        }
    }
}

impl<V: Content> Render for WorkspaceView<V> {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !cx.has_active_drag() {
            // Also after a drop outside of the window, which nobody reports.
            self.drag = None;
            self.resizing = false;
        }
        let this = cx.entity();
        div()
            .id("workspace")
            .size_full()
            .on_drag_move::<DraggedTab>(cx.listener(Self::drag_tab))
            .on_drag_move::<DraggedDivider>(cx.listener(Self::drag_divider))
            .on_drop::<DraggedTab>(cx.listener(Self::drop_tab))
            // Everything inside is placed by hand, which needs the size first.
            .child(
                canvas(
                    move |bounds, window, cx| {
                        let mut stage = this.update(cx, |view, cx| view.stage(bounds, window, cx));
                        let size = bounds.size.map(Into::into);
                        stage.prepaint_as_root(bounds.origin, size, window, cx);
                        stage
                    },
                    |_, mut stage, window, cx| stage.paint(window, cx),
                )
                .size_full(),
            )
    }
}
