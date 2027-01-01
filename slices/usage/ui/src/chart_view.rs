//! [`ChartView`]: what is in a folder as rings or as tiles.
//!
//! It is a view of its own, so that the pointer on it redraws nothing else. A click says what
//! was hit, and the page decides what to show.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{Context, EventEmitter, MouseMoveEvent, Pixels, Point, SharedString};
use onyx_usage::{NodeId, UsageTree};

use crate::words;

mod laid;
mod render;
mod wheel;

use laid::Laid;

/// The user wants to see this part of the tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Chosen(pub(crate) NodeId);

/// How the chart looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Form {
    /// Levels lie around the folder.
    #[default]
    Rings,
    /// Levels lie in each other.
    Tiles,
}

/// What the pointer is on.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pointed {
    node: NodeId,
    at: Point<Pixels>,
}

/// See the module's description.
pub(crate) struct ChartView {
    tree: Arc<UsageTree>,
    /// The folder that is laid out.
    top: NodeId,
    /// Something in it, or the folder itself.
    chosen: NodeId,
    form: Form,
    pointed: Option<Pointed>,
    /// To lay it out takes longer than to draw it, and only changes with what is shown and
    /// with the room for it.
    laid: Rc<RefCell<Option<Laid>>>,
}

impl EventEmitter<Chosen> for ChartView {}

impl ChartView {
    pub(crate) fn new(tree: Arc<UsageTree>, form: Form) -> Self {
        Self {
            tree,
            top: UsageTree::ROOT,
            chosen: UsageTree::ROOT,
            form,
            pointed: None,
            laid: Rc::default(),
        }
    }

    /// Shows a folder, or the one around a file.
    pub(crate) fn show(&mut self, node: NodeId, cx: &mut Context<Self>) {
        let top = self.tree.folder_of(node);
        if top != self.top {
            self.top = top;
            self.forget();
        }
        self.chosen = node;
        cx.notify();
    }

    pub(crate) fn set_form(&mut self, form: Form, cx: &mut Context<Self>) {
        self.form = form;
        self.forget();
        cx.notify();
    }

    fn forget(&mut self) {
        self.laid.replace(None);
        self.pointed = None;
    }

    fn hit(&self, at: Point<Pixels>) -> Option<NodeId> {
        let laid = self.laid.borrow();
        laid.as_ref()?.at(at, self.tree.node(self.top).parent)
    }

    fn hover(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let node = self.hit(event.position);
        let pointed = node.map(|node| Pointed {
            node,
            at: event.position,
        });
        if self.pointed != pointed {
            self.pointed = pointed;
            cx.notify();
        }
    }

    fn leave(&mut self, cx: &mut Context<Self>) {
        if self.pointed.take().is_some() {
            cx.notify();
        }
    }

    fn press(&self, at: Point<Pixels>, cx: &mut Context<Self>) {
        if let Some(node) = self.hit(at) {
            cx.emit(Chosen(node));
        }
    }

    /// The chart in one sentence, for those who cannot see it. The list says the rest.
    pub(crate) fn summary(&self) -> SharedString {
        let (tree, top) = (&self.tree, self.top);
        let largest = tree.children(top).iter().take(3).map(|id| {
            let share = words::percent(tree.share(*id, top));
            format!("{} {share}", words::name(tree.node(*id)))
        });
        let largest = largest.collect::<Vec<_>>().join(", ");
        let name = words::name(tree.node(top));
        if largest.is_empty() {
            format!("{name} is empty").into()
        } else {
            format!("{name}: {largest}").into()
        }
    }
}
