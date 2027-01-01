//! What an analysis found: a header, the tree beside the chart, and what is chosen.

use gpui_kit::assets::IconName;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, FontWeight, Pixels, Role, div, px, relative};
use jiff::ZonedDateTime;
use onyx_ui::components::{Room, Segments, icon_button, word_button};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _, date_in_words};
use onyx_usage::{NodeKind, UsageTree};

use super::{Analysed, UsageView, wanted};
use crate::chart_view::Form;
use crate::words;

/// With less room there is only the tree, which says the same.
const ROOM_FOR_CHART: Pixels = px(720.0);
/// How much of the width the tree has beside the chart.
const LIST_PART: f32 = 0.56;
/// With less room the header says only the most important.
const ROOM_FOR_DETAILS: Pixels = px(620.0);

impl UsageView {
    fn has_chart(&self) -> bool {
        self.width >= ROOM_FOR_CHART
    }

    /// How wide the tree is.
    pub(super) fn list_width(&self) -> Pixels {
        if self.has_chart() {
            self.width * LIST_PART
        } else {
            self.width
        }
    }

    pub(super) fn results(
        &self,
        result: &Analysed,
        is_focused: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let line = cx.strata().palette().hairline.hsla();
        let chart = self.has_chart().then(|| {
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .p(space::MEDIUM)
                .border_l_1()
                .border_color(line)
                .child(result.chart.clone())
        });
        let list = div()
            .h_full()
            .min_w_0()
            .map(|list| {
                if chart.is_some() {
                    list.flex_none().w(relative(LIST_PART))
                } else {
                    list.flex_1()
                }
            })
            .child(self.list(result, is_focused, cx));
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.header(result, cx).border_b_1().border_color(line))
            .child(div().flex_1().min_h_0().flex().child(list).children(chart))
            .child(Self::foot(result, cx).border_t_1().border_color(line))
            .into_any_element()
    }

    fn header(&self, result: &Analysed, cx: &Context<Self>) -> Div {
        let muted = cx.strata().palette().muted.hsla();
        let root = result.tree.node(UsageTree::ROOT);
        let sums = format!("{} in {}", root.size, words::items(root.items));
        let when = date_in_words(result.at, &ZonedDateTime::now());
        let back = icon_button("usage-back", IconName::ArrowLeft, Room::Bar)
            .tooltip("Back to the drives (Esc)")
            .on_click(cx.listener(|view, _, window, cx| {
                view.take_focus(window, cx);
                view.back(cx);
            }));
        let again = icon_button("usage-again", IconName::RefreshCw, Room::Bar)
            .tooltip("Analyse again (F5)")
            .on_click(cx.listener(|view, _, window, cx| {
                view.take_focus(window, cx);
                view.again(cx);
            }));
        let this = cx.weak_entity();
        let forms = self.has_chart().then(|| {
            let options = [(Form::Rings, "Rings"), (Form::Tiles, "Treemap")];
            Segments::new("Kind of chart", self.form, options, move |form, _, cx| {
                // Fails only while the tab closes.
                let _ = this.update(cx, |view, cx| view.set_form(form, cx));
            })
            .small()
        });
        div()
            .flex_none()
            .h(px(44.0))
            .px(space::SMALL)
            .flex()
            .items_center()
            .gap(space::SMALL)
            .child(back)
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(result.target.name.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .text_color(muted)
                    .child(sums),
            )
            .when(self.width >= ROOM_FOR_DETAILS, |header| {
                let when = div().flex_none().text_size(text::SMALL).child(when);
                header.child(when.text_color(muted))
            })
            .children(forms)
            .child(again)
    }

    /// Where the chosen part is, and the way to it.
    fn foot(result: &Analysed, cx: &Context<Self>) -> Div {
        let muted = cx.strata().palette().muted.hsla();
        let chosen = result.outline.chosen();
        let path = result.tree.path(chosen).as_path().display().to_string();
        let label = match result.tree.node(chosen).kind {
            NodeKind::Folder(_) | NodeKind::Rest { .. } => "Open folder",
            NodeKind::File => "Show in folder",
        };
        let event = wanted(&result.tree, chosen);
        let open = word_button("usage-open", label, Room::Bar)
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(event.clone())));
        let note = words::left_out(&result.tree).map(|note| {
            div()
                .id("usage-note")
                .role(Role::Note)
                .aria_label(note.clone())
                .truncate()
                .text_color(muted)
                .child(note)
        });
        div()
            .flex_none()
            .min_h(px(44.0))
            .py(space::TIGHT)
            .pl(space::MEDIUM)
            .pr(space::SMALL)
            .flex()
            .items_center()
            .gap(space::MEDIUM)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(text::SMALL)
                    .child(div().truncate().child(path))
                    .children(note),
            )
            .child(open)
    }
}
