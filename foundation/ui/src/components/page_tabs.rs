//! [`PageTabs`]: a choice between pages that say more about the same thing. They lie on a
//! line, on which a mark slides to the one in front.
//!
//! Where there is little room they are only icons, which name themselves below the pointer.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::base::motion::transition;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, ElementId, MouseButton, Pixels, Role, Window, div, px, relative, transparent_black,
};

use crate::tokens::{Palette, button, motion, radius, space};
use crate::{ActiveStrata as _, ToHsla as _};

/// How thick the mark is on the line.
const MARK: Pixels = px(2.0);

/// Runs with the page that was picked.
type Choose<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;

/// One page.
#[derive(Clone, Copy, Debug)]
pub struct PageTab<T> {
    /// What the view knows it by.
    pub page: T,
    /// What people know it by.
    pub title: &'static str,
    /// In front of the title, or instead of it.
    pub icon: IconName,
}

/// The tabs of a dialog or a sidebar.
#[derive(IntoElement)]
pub struct PageTabs<T: Copy + PartialEq + 'static> {
    id: ElementId,
    tabs: Vec<PageTab<T>>,
    front: T,
    choose: Choose<T>,
    words: Words,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Words {
    Beside,
    BelowThePointer,
}

impl<T: Copy + PartialEq + 'static> PageTabs<T> {
    /// `id` has to be another one for each view, since the mark moves by it. `choose` runs
    /// when the user picks a page.
    pub fn new(
        id: impl Into<ElementId>,
        front: T,
        tabs: Vec<PageTab<T>>,
        choose: impl Fn(T, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            tabs,
            front,
            choose: Rc::new(choose),
            words: Words::Beside,
        }
    }

    /// Without words, for narrow places.
    #[must_use]
    pub const fn only_icons(mut self) -> Self {
        self.words = Words::BelowThePointer;
        self
    }

    fn item(&self, tab: PageTab<T>, palette: &Palette) -> impl IntoElement + use<T> {
        let PageTab { page, title, icon } = tab;
        let is_front = self.front == page;
        let (text, accent) = (palette.text.hsla(), palette.accent.hsla());
        let hover = palette.hover.hsla();
        let choose = Rc::clone(&self.choose);
        let item = div()
            .id(title)
            .role(Role::Tab)
            .aria_label(title)
            .aria_selected(is_front)
            .tab_index(0)
            .flex_1()
            .h(button::OPEN)
            .flex()
            .items_center()
            .justify_center()
            .gap(space::SMALL)
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(transparent_black())
            .focus_visible(|item| item.border_color(accent))
            .text_sm()
            .text_color(if is_front { text } else { palette.muted.hsla() })
            .hover(|item| item.bg(hover).text_color(text))
            .cursor_pointer()
            // A click leaves the keys where they are, such as in a list of files.
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(move |_, window, cx| choose(page, window, cx))
            .child(Icon::new(icon).with_size(px(16.0)).flex_none());
        match self.words {
            Words::Beside => item.child(title),
            Words::BelowThePointer => {
                item.tooltip(move |window, cx| Tooltip::new(title).build(window, cx))
            }
        }
        .test_support()
    }
}

impl<T: Copy + PartialEq + 'static> RenderOnce for PageTabs<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = cx.strata().palette();
        let place = self.tabs.iter().position(|tab| tab.page == self.front);
        #[expect(clippy::cast_precision_loss, reason = "there are only a few")]
        let share = |count: usize| count as f32 / self.tabs.len().max(1) as f32;
        let (target, wide) = (share(place.unwrap_or_default()), share(1));
        let items: Vec<_> = self
            .tabs
            .iter()
            .map(|tab| self.item(*tab, &palette))
            .collect();
        let at = transition(self.id, target, motion::slow(), window, cx);
        let mark = div()
            .absolute()
            .bottom_0()
            .left(relative(at))
            .w(relative(wide))
            .h(MARK)
            .bg(palette.accent.hsla());
        div()
            .flex_none()
            .pt(space::SMALL)
            .px(space::SMALL)
            .border_b_1()
            .border_color(palette.hairline.hsla())
            .child(
                div()
                    .id("pages")
                    .role(Role::TabList)
                    .aria_label("Pages")
                    .relative()
                    .flex()
                    .pb(space::TIGHT + MARK)
                    .children(items)
                    .child(mark)
                    .test_support(),
            )
    }
}
