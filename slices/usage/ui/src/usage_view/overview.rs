//! The start of the page: the home folder and all drives, with how full they are.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Axis, Context, ElementId, FontWeight, Role, SharedString, div, px};
use jiff::ZonedDateTime;
use onyx_core::VolumeKind;
use onyx_ui::components::CapacityBar;
use onyx_ui::tokens::{radius, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _, date_in_words, scroll_fade};
use onyx_usage::UsageTree;

use super::UsageView;
use super::target::{Nature, Target};

impl UsageView {
    pub(super) fn overview(&self, is_focused: bool, cx: &Context<Self>) -> AnyElement {
        let palette = cx.strata().palette();
        let lines = self.targets().into_iter().enumerate();
        let lines = lines.map(|(at, target)| {
            let is_cursor = is_focused && self.cursor == at;
            self.target(target, is_cursor, cx)
        });
        let title = div()
            .pb(space::SMALL)
            .child(
                div()
                    .text_size(px(20.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Disk usage"),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(palette.muted.hsla())
                    .child("Choose a place to see what takes the room in it."),
            );
        let column = div()
            .w_full()
            .max_w(px(640.0))
            .flex()
            .flex_col()
            .gap(space::SMALL)
            .child(title)
            .children(lines);
        let scroll = &self.overview_scroll;
        div()
            .relative()
            .size_full()
            .child(
                div()
                    .id("usage-places")
                    .role(Role::List)
                    .aria_label("Places to analyse")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(scroll)
                    .p(space::LARGE)
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(column),
            )
            .child(scroll_fade(scroll, Axis::Vertical, palette.sheet.hsla()))
            .vertical_scrollbar(scroll)
            .into_any_element()
    }

    fn target(&self, target: Target, is_cursor: bool, cx: &Context<Self>) -> AnyElement {
        let palette = cx.strata().palette();
        let (muted, hover) = (palette.muted.hsla(), palette.hover.hsla());
        let color = palette.vein(target.vein).hsla();
        let path = target.folder.as_path().display().to_string();
        let field = div()
            .flex_none()
            .size(px(40.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(radius::CONTROL)
            .bg(color.opacity(0.14))
            .child(
                Icon::new(target.icon())
                    .with_size(px(20.0))
                    .text_color(color),
            );
        let heading = div()
            .flex()
            .items_baseline()
            .gap(space::SMALL)
            .child(div().flex_none().child(target.name.clone()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(text::SMALL)
                    .text_color(muted)
                    .child(path.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(text::SMALL)
                    .text_color(muted)
                    .child(room(&target)),
            );
        let bar = target.capacity.map(|capacity| {
            let label = format!("Space for {}", target.name);
            CapacityBar::new(label, capacity, target.vein)
        });
        let known = self.known(&target);
        div()
            .id(ElementId::from(SharedString::from(path)))
            .role(Role::Button)
            .aria_label(format!("Analyse {}", target.name))
            .test_support()
            .w_full()
            .min_h(px(64.0))
            .px(space::MEDIUM)
            .py(space::SMALL + space::TIGHT)
            .flex()
            .items_center()
            .gap(space::MEDIUM)
            .rounded(radius::PANEL)
            .border_1()
            .border_color(if is_cursor {
                palette.accent.hsla()
            } else {
                palette.hairline.hsla()
            })
            .cursor_pointer()
            .hover(|line| line.bg(hover))
            .on_click(cx.listener(move |view, _, window, cx| {
                view.take_focus(window, cx);
                view.choose(target.clone(), cx);
            }))
            .child(field)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(space::TIGHT + px(2.0))
                    .child(heading)
                    .children(bar)
                    .children(known.map(|known| {
                        let known = div().text_size(text::SMALL).child(known);
                        known.text_color(muted)
                    })),
            )
            .child(
                Icon::new(IconName::ChevronRight)
                    .with_size(px(16.0))
                    .text_color(muted),
            )
            .into_any_element()
    }

    /// What the last analysis found, if it was this place.
    fn known(&self, target: &Target) -> Option<String> {
        let result = self.kept.as_ref();
        let result = result.filter(|it| it.target.folder == target.folder)?;
        let size = result.tree.node(UsageTree::ROOT).size;
        let when = date_in_words(result.at, &ZonedDateTime::now());
        Some(format!("{size} found. {when}"))
    }
}

/// How much is free. The home folder has no limit of its own.
fn room(target: &Target) -> String {
    match (target.capacity, target.nature) {
        (Some(capacity), Nature::Home | Nature::Folder) => {
            format!("{} free on its drive", capacity.free())
        }
        (Some(capacity), Nature::Drive(_)) => {
            format!("{} free of {}", capacity.free(), capacity.total())
        }
        (None, Nature::Drive(VolumeKind::Network)) => "On the network".into(),
        (None, Nature::Drive(_)) => "Size not known".into(),
        (None, Nature::Home | Nature::Folder) => String::new(),
    }
}
