//! The page with who may use the files, and the buttons that apply a change.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, SharedString, div, px};
use onyx_properties::{Draft, Editable, Facts, Shared};
use onyx_ui::components::{Available as _, Room, word_button};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, MenuCommands, ToHsla as _, menu_row};

use super::PropertiesView;
use super::fields::Target;
use super::general::line;
use crate::words;

/// Who a file may be given to, by name, and what to do then.
type Choices<T> = Vec<(T, String)>;

const fn may_edit(editable: Editable) -> bool {
    match editable {
        Editable::Yes | Editable::Partly => true,
        Editable::OnlyLinks | Editable::NotOwner | Editable::NotHere => false,
    }
}

impl PropertiesView {
    pub(super) fn permissions(&self, facts: &Facts, cx: &Context<Self>) -> Div {
        let palette = cx.strata().palette();
        let editable = facts.editable();
        let enabled = may_edit(editable) && !self.applying;
        let accounts = &facts.accounts;
        let note = words::editable(editable).map(|words| {
            let icon = Icon::new(IconName::Info).with_size(px(16.0));
            div()
                .flex()
                .gap(space::SMALL)
                .text_sm()
                .text_color(palette.muted.hsla())
                .child(icon.flex_none())
                .child(div().flex_1().min_w_0().child(words))
        });
        let users = Self::owner(
            "Owner",
            facts.owner(),
            self.draft.user.map(|user| accounts.user(user)),
            if enabled {
                accounts.new_users()
            } else {
                Vec::new()
            },
            |draft, user| draft.user = Some(user),
            cx,
        );
        let groups = Self::owner(
            "Group",
            facts.group(),
            self.draft.group.map(|group| accounts.group(group)),
            if enabled {
                accounts.new_groups()
            } else {
                Vec::new()
            },
            |draft, group| draft.group = Some(group),
            cx,
        );
        let grids = |targets: [Target; 2]| {
            let there = targets.map(|target| Some((target, target.of(&self.draft)?)));
            let grids = there.into_iter().flatten();
            let grids = grids.map(|(target, grid)| self.grid(target, grid, enabled, cx));
            grids.collect::<Vec<_>>()
        };
        div()
            .flex()
            .flex_col()
            .gap(space::MEDIUM)
            .children(note)
            .child(div().children([users, groups].into_iter().flatten()))
            .children(grids([Target::Files, Target::Folders]))
            .when(self.draft.folders.is_some() && enabled, |page| {
                page.child(self.go_inside(cx))
            })
            .children(grids([Target::FilesInside, Target::FoldersInside]))
    }

    /// Whose the files are, and to whom they can go. `None` if that is not known.
    fn owner<T: Copy + 'static>(
        label: &'static str,
        now: Shared<String>,
        new: Option<String>,
        choices: Choices<T>,
        choose: fn(&mut Draft, T),
        cx: &Context<Self>,
    ) -> Option<Div> {
        let palette = cx.strata().palette();
        let shown = match (new, now) {
            (Some(new), _) => new,
            (None, Shared::Same(now)) => now,
            (None, Shared::Mixed) => "Different ones".into(),
            (None, Shared::Nothing) => return None,
        };
        let control: AnyElement = if choices.len() < 2 {
            div().child(shown).into_any_element()
        } else {
            let view = cx.weak_entity();
            let current = shown.clone();
            word_button(label, shown, Room::Row)
                .accessibility_label(SharedString::from(format!("{label}: {current}")))
                .dropdown_caret(true)
                .dropdown_menu(move |menu, _, _| {
                    let rows = choices.iter().map(|(id, name)| {
                        let (id, view) = (*id, view.clone());
                        menu_row(name.clone(), IconName::User)
                            .checked(*name == current)
                            .on_click(move |_, window, cx| {
                                // Fails when the dialog was closed.
                                let _ = view.update(cx, |view, cx| {
                                    view.edit(window, cx, |draft| choose(draft, id));
                                });
                            })
                    });
                    rows.fold(menu.scrollable(true), MenuCommands::row)
                })
                .into_any_element()
        };
        Some(line(label, &palette).items_center().child(control))
    }

    fn go_inside(&self, cx: &Context<Self>) -> Div {
        const LABEL: &str = "Change what is inside as well";
        let palette = cx.strata().palette();
        let on = self.draft.inside.is_some();
        let switch = Switch::new("go-inside")
            .checked(on)
            .accessibility_label(LABEL)
            .cursor_pointer()
            .on_click(cx.listener(|view, on: &bool, window, cx| {
                let on = *on;
                view.edit(window, cx, |draft| draft.go_inside(on));
            }));
        let about = "Files and folders have their own switches. A line means: leave as it is.";
        div()
            .pt(space::MEDIUM)
            .border_t_1()
            .border_color(palette.hairline.hsla())
            .flex()
            .items_center()
            .gap(space::MEDIUM)
            .text_sm()
            .child(div().flex_1().min_w_0().child(LABEL).when(on, |words| {
                words.child(
                    div()
                        .text_size(text::SMALL)
                        .text_color(palette.muted.hsla())
                        .child(about),
                )
            }))
            .child(switch)
    }

    /// What to know before applying, and the buttons. Only where there is something to
    /// change.
    pub(super) fn permission_buttons(&self, cx: &Context<Self>) -> Option<Div> {
        let facts = self.facts()?;
        if !may_edit(facts.editable()) {
            return None;
        }
        let palette = cx.strata().palette();
        let changed = self.draft.edit().is_some();
        let warnings = self.draft.warnings().into_iter().map(|warning| {
            let icon = Icon::new(IconName::TriangleAlert).with_size(px(16.0));
            div()
                .flex()
                .items_center()
                .gap(space::SMALL)
                .text_sm()
                .child(icon.flex_none().text_color(palette.danger.hsla()))
                .child(words::warning(warning))
        });
        let ready = changed && !self.applying;
        let reset = word_button("reset", "Reset", Room::Open)
            .available(ready)
            .on_click(cx.listener(|view, _, window, cx| {
                if let Some(facts) = view.facts() {
                    let draft = Draft::new(facts);
                    view.edit(window, cx, |old| *old = draft);
                }
            }));
        let label = if self.applying {
            "Applying…"
        } else {
            "Apply"
        };
        let apply = word_button("apply", label, Room::Open)
            .primary()
            .available(ready)
            .on_click(cx.listener(|view, _, _, cx| view.apply(cx)));
        Some(
            div()
                .flex_none()
                .p(space::MEDIUM)
                .border_t_1()
                .border_color(palette.hairline.hsla())
                .flex()
                .flex_col()
                .gap(space::SMALL)
                .children(warnings)
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(space::SMALL)
                        .child(reset)
                        .child(apply),
                ),
        )
    }
}
