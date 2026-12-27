//! The tabs at the top of the dialog.
//!
//! They look like the choice in the sidebar of Geode: a line, on which a mark slides to
//! the one in front. Here is room for words beside the icons.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::base::motion::transition;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, ElementId, Pixels, Role, Window, div, px, relative, transparent_black};
use onyx_properties::Facts;
use onyx_ui::tokens::{Palette, button, motion, radius, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::{Page, PropertiesView};

/// How thick the mark is on the line.
const MARK: Pixels = px(2.0);

#[derive(Clone, Copy)]
struct Tab {
    page: Page,
    title: &'static str,
    icon: IconName,
}

const fn tab(page: Page) -> Tab {
    let (title, icon) = match page {
        Page::General => ("General", IconName::Info),
        Page::Permissions => ("Permissions", IconName::KeyRound),
        Page::Checksums => ("Checksums", IconName::Hash),
        Page::Details => ("Details", IconName::Tags),
    };
    Tab { page, title, icon }
}

impl PropertiesView {
    /// The pages that have something to say about these files.
    fn there_are(&self, facts: &Facts) -> Vec<Tab> {
        let mut pages = vec![tab(Page::General), tab(Page::Permissions)];
        if self.file().is_some() {
            pages.push(tab(Page::Checksums));
        }
        // Many files have hardly ever the same camera or title.
        if facts.single().is_some() {
            pages.push(tab(Page::Details));
        }
        pages
    }

    pub(super) fn tabs(
        &self,
        facts: &Facts,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let tabs = self.there_are(facts);
        let place = tabs.iter().position(|tab| tab.page == self.page);
        #[expect(clippy::cast_precision_loss, reason = "there are four at most")]
        let share = |count: usize| count as f32 / tabs.len() as f32;
        let id = ElementId::from(("page-mark", cx.entity_id()));
        let target = share(place.unwrap_or_default());
        let at = transition(id, target, motion::slow(), window, cx);
        let mark = div()
            .absolute()
            .bottom_0()
            .left(relative(at))
            .w(relative(share(1)))
            .h(MARK)
            .bg(palette.accent.hsla());
        let items: Vec<_> = tabs
            .iter()
            .map(|tab| self.item(*tab, &palette, cx).into_any_element())
            .collect();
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

    fn item(&self, tab: Tab, palette: &Palette, cx: &Context<Self>) -> impl IntoElement + use<> {
        let Tab { page, title, icon } = tab;
        let is_front = self.page == page;
        let (text, accent) = (palette.text.hsla(), palette.accent.hsla());
        let hover = palette.hover.hsla();
        div()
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
            .on_click(cx.listener(move |view, _, window, cx| view.turn_to(page, window, cx)))
            .child(Icon::new(icon).with_size(px(16.0)).flex_none())
            .child(title)
            .test_support()
    }
}
