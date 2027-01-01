//! [`Passage`]: the way from the explorer to Geode, from one folder in Geode to
//! another, and back.
//!
//! What was on screen is drawn a little longer beside what takes its place: the tabs
//! fade out and in. The two sidebars slide, the explorer always on the left, and the
//! one that leaves gets smaller and fades, while the other one does the opposite. The
//! change itself has happened before the first frame, so keys and clicks never wait.

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Div, ElementId, Entity, Window, div, relative};
use onyx_ui::Glide;
use onyx_ui::tokens::motion;

use super::Shell;
use super::geode_folder::Geode;
use super::shrunk::shrunk;
use crate::files::Files;

pub(super) struct Passage {
    way: Glide<f32>,
    /// How far it is in this frame, from 0 to 1.
    at: f32,
    /// What leaves the screen, until it is gone.
    leaving: Option<Leaving>,
}

struct Leaving {
    files: Entity<Files>,
    /// `None` for the explorer.
    geode: Option<Geode>,
}

impl Passage {
    /// Nothing moves.
    pub(super) fn over(window: &mut Window, cx: &mut App) -> Self {
        Self {
            way: Glide::from(1.0, window, cx),
            at: 1.0,
            leaving: None,
        }
    }

    /// `files` and `geode` leave the screen, and `next` comes. If that was just
    /// leaving, it turns round where it is.
    pub(super) fn start(
        &mut self,
        files: Entity<Files>,
        geode: Option<Geode>,
        next: &Entity<Files>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let back = self
            .leaving
            .as_ref()
            .is_some_and(|left| left.files == *next);
        self.at = if back { 1.0 - self.at } else { 0.0 };
        self.way = Glide::from(self.at, window, cx);
        self.leaving = Some(Leaving { files, geode });
    }
}

/// How small a sidebar is when it is out of sight.
const SMALLEST: f32 = 0.85;

/// How much is seen of what comes. There is a moment in the middle where a trace of
/// both can be seen, so the window is never empty.
fn arriving(at: f32) -> f32 {
    const BEGINS: f32 = 0.4;
    ((at - BEGINS) / (1.0 - BEGINS)).clamp(0.0, 1.0)
}

/// The same for what leaves. Turning round changes nothing in either.
fn leaving(at: f32) -> f32 {
    arriving(1.0 - at)
}

impl Shell {
    /// Goes on by one frame. Call once in each, before anything else is drawn.
    pub(super) fn pass(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.passage.at = self.passage.way.to(1.0, motion::slow(), window, cx);
        if self.passage.at >= 1.0 && self.passage.leaving.take().is_some() {
            self.bars.forget_left();
        }
    }

    /// Whether something still leaves the screen.
    #[cfg(test)]
    pub(super) const fn is_passing(&self) -> bool {
        self.passage.leaving.is_some()
    }

    /// Whether the sidebars of the explorer and of Geode change places.
    fn slides(&self) -> bool {
        let left = self.passage.leaving.as_ref();
        left.is_some_and(|left| left.geode.is_some() != self.geode.is_some())
    }

    /// How much is seen of what belongs only to the explorer or to Geode.
    pub(super) fn arrived(&self) -> f32 {
        if self.slides() {
            arriving(self.passage.at)
        } else {
            1.0
        }
    }

    /// The tabs, and those that they replace.
    pub(super) fn passing_tabs(&self, cx: &App) -> impl IntoElement + use<> {
        let at = self.passage.at;
        let left = self.passage.leaving.as_ref().map(|left| {
            let tabs = left.files.read(cx).workspace().clone();
            let layer = div().opacity(leaving(at)).child(tabs);
            out_of_reach(layer)
        });
        let tabs = self.files.read(cx).workspace().clone();
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .children(left)
            .child(layer().opacity(arriving(at)).child(tabs))
    }

    /// The inside of the sidebar, and that which it replaces.
    pub(super) fn passing_pages(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (at, slides) = (self.passage.at, self.slides());
        // The explorer lies on the left of Geode.
        let side = if self.geode.is_some() { 1.0 } else { -1.0 };
        // `there` is 1 for a page in its place, and 0 for one that is out of sight.
        let place = |page: AnyElement, from: f32, there: f32, seen: f32| {
            if slides {
                let page = shrunk(page, SMALLEST + (1.0 - SMALLEST) * there);
                let off = relative(from * side * (1.0 - there));
                // Seen for all of the way, or nobody would notice that it slides.
                layer().left(off).opacity(there).child(page)
            } else {
                layer().opacity(seen).child(shrunk(page, 1.0))
            }
        };
        let left = self.passage.leaving.as_ref().map(|left| left.geode.clone());
        let left = left.map(|geode| {
            let page = self.page(geode.as_ref(), window, cx);
            out_of_reach(place(page, -1.0, 1.0 - at, leaving(at)))
        });
        let page = self.page(self.geode.as_ref(), window, cx);
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .children(left)
            .child(place(page, 1.0, at, arriving(at)))
    }

    /// What the sidebar shows for the explorer, or for a folder in Geode.
    fn page(
        &self,
        geode: Option<&Geode>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // Both can be there at once, and must not share what they remember.
        let (id, page) = match geode {
            Some(geode) => (
                ElementId::from(("geode-page", geode.tree.entity_id())),
                self.geode_sidebar(geode, window, cx),
            ),
            None => ("explorer-page".into(), self.explorer_sidebar(cx)),
        };
        div().id(id).size_full().child(page).into_any_element()
    }
}

/// Takes all of the room, above or below another one.
fn layer() -> Div {
    div().absolute().top_0().left_0().size_full()
}

/// A layer that can be seen, but no longer pressed.
fn out_of_reach(content: Div) -> Div {
    layer().child(content.size_full()).child(layer().occlude())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_goes_before_the_other_comes_and_the_window_is_never_empty() {
        assert_eq!((leaving(0.0), arriving(0.0)), (1.0, 0.0));
        assert_eq!((leaving(1.0), arriving(1.0)), (0.0, 1.0));
        for step in 0..=20_u8 {
            let at = f32::from(step) / 20.0;
            let seen = leaving(at) + arriving(at);
            assert!(seen > 0.3 && seen <= 1.0, "{seen} at {at}");
        }
    }
}
