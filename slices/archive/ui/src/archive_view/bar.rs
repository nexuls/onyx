//! What stands above the list: the way to the folder, and what can be done.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::{Icon, Selectable as _, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Action, Anchor, AnyElement, Context, Div, Role, SharedString, div, px};
use onyx_archive::{Encoding, Id, Tree};
use onyx_ui::components::{Available as _, Room, icon_button, word_button};
use onyx_ui::tokens::{bar, radius, space, text};
use onyx_ui::{ActiveStrata as _, MenuCommands as _, ToHsla as _, menu_row};

use super::{ArchiveView, Around, State};
use crate::actions::{ARCHIVE, ExtractHere, FindInArchive, INSIDE, LeaveFolder};

/// More steps than this do not fit. The first and the last matter most.
const MOST_STEPS: usize = 4;

impl ArchiveView {
    pub(super) fn bar(&self, cx: &Context<Self>) -> Div {
        let is_ready = !matches!(self.state, State::Failed(_) | State::Locked);
        let is_free = is_ready && self.locked.is_none();
        let up = self
            .button(
                IconName::ArrowUp,
                "Go to the folder around",
                &LeaveFolder,
                INSIDE,
            )
            .available(is_free && self.folder != Tree::TOP);
        let find = self
            .button(IconName::Search, "Find by name", &FindInArchive, ARCHIVE)
            .selected(self.find.is_some())
            .available(is_free);
        let encodings = self.about.and_then(|about| about.encoding);
        let encodings = encodings.map(|encoding| Self::encodings(encoding, cx));
        let count = self.chosen.count();
        let words = match count {
            0 => "Extract all".into(),
            1 => "Extract 1 item".into(),
            count => format!("Extract {count} items"),
        };
        let extract = (self.around == Around::Tab).then(|| {
            word_button("extract", words, Room::Row)
                .primary()
                .flex_none()
                .icon(IconName::PackageOpen)
                .available(is_free && self.about.is_some())
                .tooltip_with_action("Extract beside the archive", &ExtractHere, Some(ARCHIVE))
                .on_click(cx.listener(|view, _, _, cx| view.extract(cx)))
        });
        Self::row(cx)
            .border_b_1()
            .child(up)
            .child(self.steps(cx))
            .child(find)
            .children(encodings)
            .children(extract)
    }

    pub(super) fn row(cx: &Context<Self>) -> Div {
        let palette = cx.strata().palette();
        div()
            .flex_none()
            .h(bar::HEADER)
            .px(space::SMALL)
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .border_color(palette.hairline.hsla())
            .text_size(text::SMALL)
            .text_color(palette.muted.hsla())
    }

    /// Sends a command to this view, which may not have the keys.
    fn button(
        &self,
        icon: IconName,
        words: &'static str,
        command: &(impl Action + Clone),
        context: &'static str,
    ) -> Button {
        let (sent, view) = (command.clone(), self.focus.clone());
        icon_button(words, icon, Room::Row)
            .accessibility_label(words)
            .tooltip_with_action(words, command, Some(context))
            .on_click(move |_, window, cx| view.dispatch_action(&sent, window, cx))
    }

    /// The folders on the way, to go back to one of them.
    fn steps(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let name = self.archive.name();
        let name = name.map_or_else(String::new, |name| name.display().to_string());
        let mut steps: Vec<(Id, SharedString)> = vec![(Tree::TOP, name.into())];
        for id in self.tree.way(self.folder) {
            let name = self.tree.get(id).name();
            let name = name.map_or_else(String::new, |name| name.display().to_string());
            steps.push((id, name.into()));
        }
        let last = steps.len() - 1;
        let left_out = steps.len().saturating_sub(MOST_STEPS);
        let steps = steps.into_iter().enumerate();
        // The first, then those at the end.
        let steps = steps.filter(|(place, _)| *place == 0 || *place > left_out);
        let steps: Vec<_> = steps
            .map(|(place, (id, label))| {
                let has_gap = left_out > 0 && place == left_out + 1;
                Self::step_to(id, label, place, place == last, has_gap, cx)
            })
            .collect();
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .overflow_hidden()
            .children(steps)
    }

    fn step_to(
        id: Id,
        label: SharedString,
        place: usize,
        is_last: bool,
        has_gap: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let palette = cx.strata().palette();
        let (hover, color) = (palette.hover.hsla(), palette.text.hsla());
        let arrow = || Icon::new(IconName::ChevronRight).with_size(px(12.0));
        let step = div()
            .id(("archive-step", place))
            .role(Role::Link)
            .aria_label(label.clone())
            .test_support()
            .px(px(6.0))
            .py(px(3.0))
            .rounded(radius::CONTROL)
            .min_w_0()
            .truncate()
            .cursor_pointer()
            .hover(|step| step.bg(hover).text_color(color))
            .when(is_last, |step| step.text_color(color))
            .on_click(cx.listener(move |view, _, _, cx| {
                if view.locked.is_none() {
                    view.enter(id, cx);
                }
            }))
            .child(label);
        div()
            .flex()
            .items_center()
            .min_w_0()
            .when(place > 0, |part| part.child(arrow()))
            .when(has_gap, |part| part.child("…").child(arrow()))
            .child(step)
            .into_any_element()
    }

    /// Names that look wrong can be read in another way. Only zips and old RARs need that.
    fn encodings(now: Encoding, cx: &Context<Self>) -> impl IntoElement + use<> {
        let view = cx.weak_entity();
        icon_button("encoding", IconName::Languages, Room::Row)
            .accessibility_label("How to read the names")
            .tooltip("How to read the names")
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                let choices = Encoding::COMMON.into_iter();
                choices.fold(menu, |menu, (label, words)| {
                    let view = view.clone();
                    let icon = if now.label() == label {
                        IconName::Check
                    } else {
                        IconName::Languages
                    };
                    menu.row(menu_row(words, icon).on_click(move |_, window, cx| {
                        // Fails when the view has closed.
                        let _ = view.update(cx, |view, cx| {
                            view.encoding = Encoding::parse(label);
                            view.read_again(window, cx);
                        });
                    }))
                })
            })
    }

    pub(super) fn find_row(&self, cx: &Context<Self>) -> Option<Div> {
        let find = self.find.as_ref()?;
        let input = Input::new(&find.input).small().aria_label("Find by name");
        let count = match self.rows.len() {
            _ if find.words.trim().is_empty() => String::new(),
            0 => "Not found".into(),
            1 => "1 found".into(),
            count => format!("{count} found"),
        };
        let words = div()
            .id("archive-found")
            .role(Role::Status)
            .aria_label(count.clone())
            .test_support()
            .flex_none()
            .pl(space::TIGHT)
            .child(count);
        let close = icon_button("close-find", IconName::X, Room::Row)
            .accessibility_label("Close")
            .tooltip("Close")
            .on_click(cx.listener(|view, _, window, cx| view.leave_field(window, cx)));
        let input = div().flex_1().min_w_0().max_w(px(320.0)).child(input);
        Some(
            Self::row(cx)
                .border_b_1()
                .child(input)
                .child(words)
                .child(close),
        )
    }
}
