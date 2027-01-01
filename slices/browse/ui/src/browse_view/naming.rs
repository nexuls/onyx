//! Renames an entry where it lies: its name turns into a text field (TRN-04).
//!
//! What was typed is parsed here, while the user can still correct it. The
//! renaming itself is work for the rest of the app.

use std::ops::Range;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, MouseButton, Role, SharedString, Subscription, Window, div};
use onyx_browse::Row;
use onyx_core::{EntryName, NameRules, NewName};
use onyx_ui::tokens::{RowSizes as _, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::{Arrangement, BrowseView};
use crate::BrowseEvent;

/// The entry that gets a new name, and the field for it.
pub(crate) struct Naming {
    entry: EntryName,
    input: Entity<InputState>,
    /// Why the name in the field cannot be used.
    problem: Option<SharedString>,
    _events: Subscription,
}

impl BrowseView {
    /// Turns the name of the chosen entry into a text field.
    pub fn rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cursor = self.selection.cursor();
        let row = cursor.filter(|row| self.selection.contains(&row.name));
        // The name is still being changed.
        let Some(row) = row
            .cloned()
            .filter(|_| self.naming.is_none() && !self.only_picks())
        else {
            return;
        };
        let text = row.name.display().to_string();
        let stem = stem(&text, &row);
        let input = cx.new(|cx| InputState::new(window, cx).default_value(text));
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.set_selected_range(stem, cx);
        });
        let events = cx.subscribe_in(&input, window, |view, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } => {
                if view.accept_name(cx) {
                    window.focus(&view.focus, cx);
                }
            }
            // As in other file managers, a click elsewhere accepts the name. One
            // that cannot be used is dropped, since nobody is there to fix it.
            InputEvent::Blur => {
                view.accept_name(cx);
                view.naming = None;
                cx.notify();
            }
            InputEvent::Change => {
                if let Some(naming) = &mut view.naming {
                    naming.problem = None;
                }
                cx.notify();
            }
            InputEvent::Focus => {}
        });
        self.naming = Some(Naming {
            entry: row.name.clone(),
            input,
            problem: None,
            _events: events,
        });
        cx.notify();
    }

    /// Whether the user is typing a new name.
    #[must_use]
    pub const fn is_naming(&self) -> bool {
        self.naming.is_some()
    }

    /// Chooses an entry as soon as it is there, and lets the user name it.
    pub fn rename_when_there(&mut self, name: EntryName, cx: &mut Context<Self>) {
        self.naming_next = Some(name.clone());
        self.choose([name], cx);
    }

    /// Begins with the name that was waited for.
    pub(super) fn rename_awaited(&mut self, cx: &mut Context<Self>) {
        let cursor = self.selection.cursor().map(|row| &row.name);
        if self.naming_next.is_none() || cursor != self.naming_next.as_ref() {
            return;
        }
        self.naming_next = None;
        let (view, window) = (cx.weak_entity(), self.window);
        // A field needs the window, which is not at hand while rows arrive.
        cx.defer(move |cx| {
            // Fails only while the window closes.
            let _ = window.update(cx, |_, window, cx| {
                view.update(cx, |view, cx| view.rename(window, cx))
            });
        });
    }

    /// Gives up the new name. Returns whether there was one.
    pub(super) fn cancel_naming(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let was_naming = self.naming.take().is_some();
        if was_naming {
            window.focus(&self.focus, cx);
            cx.notify();
        }
        was_naming
    }

    /// Why the name in the field cannot be used.
    pub(super) fn name_problem(&self) -> Option<SharedString> {
        self.naming.as_ref()?.problem.clone()
    }

    /// Says so below the list.
    pub(super) fn problem_line(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let problem = self.name_problem()?;
        let line = div()
            .id("name-problem")
            .role(Role::Alert)
            .aria_label(problem.clone())
            .test_support()
            .flex_none()
            .px(space::MEDIUM)
            .py(space::TIGHT)
            .text_size(text::SMALL)
            .text_color(cx.strata().palette().danger.hsla())
            .child(problem);
        Some(line)
    }

    /// Takes the name from the field. Returns `false` if it cannot be used.
    fn accept_name(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(naming) = &self.naming else {
            return true;
        };
        let entry = naming.entry.clone();
        let text = naming.input.read(cx).value();
        // Also keeps a name that cannot be shown exactly.
        if *text == *entry.display().to_string() {
            self.naming = None;
            cx.notify();
            return true;
        }
        let parsed = NewName::parse(&text, NameRules::of_this_system());
        let problem = match parsed {
            Err(problem) => problem.to_string(),
            Ok(name) if self.has(name.as_entry_name()) => {
                format!("“{text}” is already here")
            }
            Ok(name) => {
                self.naming = None;
                let item = self.folder().join(&entry);
                self.choose([name.as_entry_name().clone()], cx);
                cx.emit(BrowseEvent::RenameWanted { item, name });
                return true;
            }
        };
        if let Some(naming) = &mut self.naming {
            naming.problem = Some(problem.into());
        }
        cx.notify();
        false
    }

    fn has(&self, name: &EntryName) -> bool {
        self.rows()
            .is_some_and(|rows| rows.position(name).is_some())
    }

    /// The field, if this entry gets a new name.
    pub(crate) fn name_field(
        &self,
        row: &Row,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let naming = self
            .naming
            .as_ref()
            .filter(|naming| naming.entry == row.name)?;
        let strata = cx.strata();
        let palette = strata.palette();
        let frame = if naming.problem.is_some() {
            palette.danger
        } else {
            palette.accent
        };
        let input = Input::new(&naming.input)
            .aria_label("New name")
            // The usual ring around a field would touch the icon.
            .focus_bordered(false)
            .border_color(frame.hsla())
            .px(space::TIGHT)
            // The letters are as large as those of the name.
            .map(|input| match self.arrangement {
                Arrangement::List => input.small().h(strata.density.row_height() - space::TIGHT),
                Arrangement::Grid(_) => input.xsmall(),
            });
        // The mouse works in the text, not on the entry below it.
        let field = div()
            .w_full()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(input);
        Some(field)
    }
}

/// The part of a name that is likely to change: without the extension.
fn stem(name: &str, row: &Row) -> Range<usize> {
    let dot = name.rfind('.').filter(|at| *at > 0);
    match dot {
        Some(dot) if !row.kind.opens_as_folder() => 0..dot,
        _ => 0..name.len(),
    }
}
