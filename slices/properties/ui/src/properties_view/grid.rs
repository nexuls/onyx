//! One grid of switches: who may do what.

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::{Disableable as _, Sizable as _, Size};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Pixels, SharedString, div, px};
use onyx_core::{PermissionBit, Right, Who};
use onyx_properties::{Grid, Mark};
use onyx_ui::tokens::{Palette, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::fields::Target;
use super::{Form, PropertiesView};

const CELL: Pixels = px(84.0);
/// Beside the files. "Everyone else" still has room at its left.
const CELL_BESIDE: Pixels = px(54.0);

/// What a right means depends on what it is for.
const fn right(right: Right, folders: bool) -> &'static str {
    match (right, folders) {
        (Right::Read, false) => "Read",
        (Right::Write, _) => "Change",
        (Right::Execute, false) => "Run",
        (Right::Read, true) => "List",
        (Right::Execute, true) => "Enter",
    }
}

const fn who(who: Who) -> &'static str {
    match who {
        Who::Owner => "Owner",
        Who::Group => "Group",
        Who::Others => "Everyone else",
    }
}

/// The rare ones, with words for files and for folders.
const SPECIAL: [(PermissionBit, &str, &str); 3] = [
    (
        PermissionBit::RunAsOwner,
        "Runs as its owner",
        "Owner bit (no effect here)",
    ),
    (
        PermissionBit::RunAsGroup,
        "Runs as its group",
        "New files get the group of the folder",
    ),
    (
        PermissionBit::KeepNames,
        "Sticky bit (no effect here)",
        "Only owners delete and rename their files",
    ),
];

impl PropertiesView {
    pub(super) fn grid(
        &self,
        target: Target,
        grid: &Grid,
        enabled: bool,
        cx: &Context<Self>,
    ) -> Div {
        let palette = cx.strata().palette();
        let folders = target.is_folders();
        let cell = match self.form {
            Form::Dialog => CELL,
            Form::Sidebar => CELL_BESIDE,
        };
        let head = Right::ALL.map(|which| {
            let head = div().w(cell).text_size(text::SMALL);
            head.text_color(palette.muted.hsla())
                .child(right(which, folders))
        });
        let rows = Who::ALL.map(|whom| {
            let cells = Right::ALL.map(|which| {
                let label = format!("{}: {} can {}", target.title(), who(whom), {
                    right(which, folders).to_lowercase()
                });
                let bit = PermissionBit::Allow(whom, which);
                div()
                    .w(cell)
                    .child(Self::switch(target, grid, bit, label, enabled, cx))
            });
            div()
                .h(px(28.0))
                .flex()
                .items_center()
                .child(div().flex_1().min_w_0().truncate().child(who(whom)))
                .children(cells)
        });
        div()
            .flex()
            .flex_col()
            .text_sm()
            .child(self.grid_title(target, enabled, &palette))
            .child(div().flex().child(div().flex_1()).children(head))
            .children(rows)
            .children(Self::special(target, grid, enabled, cx))
    }

    /// The name, and all of it as a number.
    fn grid_title(&self, target: Target, enabled: bool, palette: &Palette) -> Div {
        let label = format!("{} as a number", target.title());
        let is_single = self.facts().is_some_and(|facts| facts.single().is_some());
        let title = match target {
            Target::Files if is_single => "This file",
            Target::Folders if is_single => "This folder",
            Target::Files | Target::Folders | Target::FilesInside | Target::FoldersInside => {
                target.title()
            }
        };
        let field = Input::new(self.numbers.field(target))
            .with_size(Size::Small)
            .disabled(!enabled)
            .aria_label(label);
        div()
            .pb(space::SMALL)
            .flex()
            .items_center()
            .gap(space::SMALL)
            .child(div().flex_1().text_color(palette.muted.hsla()).child(title))
            .child(
                div()
                    .text_size(text::SMALL)
                    .text_color(palette.muted.hsla())
                    .child("As a number"),
            )
            .child(div().w(px(76.0)).child(field))
    }

    fn switch(
        target: Target,
        grid: &Grid,
        bit: PermissionBit,
        label: String,
        enabled: bool,
        cx: &Context<Self>,
    ) -> Checkbox {
        let mark = grid.mark(bit);
        let label = SharedString::from(label);
        Checkbox::new(label.clone())
            .accessibility_label(label)
            .checked(mark == Mark::On)
            .indeterminate(mark == Mark::Left)
            .disabled(!enabled)
            .when(enabled, Checkbox::cursor_pointer)
            .on_click(cx.listener(move |view, _, window, cx| {
                view.edit(window, cx, |draft| {
                    if let Some(grid) = target.grid(draft) {
                        grid.press(bit);
                    }
                });
            }))
    }

    /// Shown only where one of them is set. Whoever needs one knows its number.
    fn special(target: Target, grid: &Grid, enabled: bool, cx: &Context<Self>) -> Option<Div> {
        let is_inside = matches!(target, Target::FilesInside | Target::FoldersInside);
        let usual = if is_inside { Mark::Left } else { Mark::Off };
        if SPECIAL.iter().all(|(bit, ..)| grid.mark(*bit) == usual) {
            return None;
        }
        let rows = SPECIAL.map(|(bit, for_files, for_folders)| {
            let words = if target.is_folders() {
                for_folders
            } else {
                for_files
            };
            let label = format!("{}: {words}", target.title());
            div()
                .h(px(28.0))
                .flex()
                .items_center()
                .gap(space::SMALL)
                .child(Self::switch(target, grid, bit, label, enabled, cx))
                .child(words)
        });
        Some(div().flex().flex_col().children(rows))
    }
}
