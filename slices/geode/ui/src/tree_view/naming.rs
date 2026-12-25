//! Gives a file or folder another name, right in the tree.

use gpui_kit::component::Sizable as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, MouseButton, SharedString, Subscription, Window, div};
use onyx_core::{AbsPath, NameRules, NewName};
use onyx_geode::Fold;
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::{TreeEvent, TreeView};

/// What gets a new name, and the field for it.
pub(super) struct Naming {
    item: AbsPath,
    input: Entity<InputState>,
    /// Why the name in the field cannot be used.
    pub(super) problem: Option<SharedString>,
    _events: Subscription,
}

impl TreeView {
    /// Whether the user is typing a new name.
    #[must_use]
    pub const fn is_naming(&self) -> bool {
        self.naming.is_some()
    }

    /// Turns the name of the chosen line into a field.
    pub(super) fn rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let line = self.line().filter(|_| self.naming.is_none()).cloned();
        let Some(line) = line else {
            return;
        };
        let text = line.entry.name.display().to_string();
        // The ending of a file mostly stays as it is.
        let dot = text.rfind('.').filter(|at| *at > 0);
        let stem = dot.filter(|_| matches!(line.fold, Fold::Leaf));
        let stem = 0..stem.unwrap_or(text.len());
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
            // A click elsewhere accepts the name. One that cannot be used is
            // dropped, since nobody is there to fix it.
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
            item: line.path,
            input,
            problem: None,
            _events: events,
        });
        cx.notify();
    }

    /// Begins with the name of something new, once it is in the tree.
    pub(super) fn name_awaited(&mut self, cx: &mut Context<Self>) {
        let next = self.naming_next.as_ref();
        if next.is_none_or(|path| self.tree.position(path).is_none()) {
            return;
        }
        self.chosen = self.naming_next.take();
        let (view, window) = (cx.weak_entity(), self.window);
        // A field needs the window, which is not at hand while news arrive.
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

    /// Takes the name from the field. Returns `false` if it cannot be used.
    fn accept_name(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(Naming { item, input, .. }) = &self.naming else {
            return true;
        };
        let (item, text) = (item.clone(), input.read(cx).value());
        // Also keeps a name that cannot be shown exactly.
        if item
            .name()
            .is_some_and(|name| *text == *name.display().to_string())
        {
            self.naming = None;
            cx.notify();
            return true;
        }
        let taken = |name: &NewName| {
            let folder = item.parent();
            folder.is_some_and(|folder| self.tree.has(&folder, name.as_entry_name()))
        };
        let problem = match NewName::parse(&text, NameRules::of_this_system()) {
            Err(problem) => problem.to_string(),
            Ok(name) if taken(&name) => format!("“{text}” is already here"),
            Ok(name) => {
                self.naming = None;
                cx.emit(TreeEvent::RenameWanted { item, name });
                cx.notify();
                return true;
            }
        };
        if let Some(naming) = &mut self.naming {
            naming.problem = Some(problem.into());
        }
        cx.notify();
        false
    }

    /// The field, if this gets a new name.
    pub(super) fn name_field(
        &self,
        path: &AbsPath,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let naming = self.naming.as_ref().filter(|naming| naming.item == *path)?;
        let palette = cx.strata().palette();
        let frame = if naming.problem.is_some() {
            palette.danger
        } else {
            palette.accent
        };
        let input = Input::new(&naming.input)
            .xsmall()
            .aria_label("New name")
            .focus_bordered(false)
            .border_color(frame.hsla())
            .px(space::TIGHT);
        // The mouse works in the text, not on the line below it.
        let field = div().flex_1().min_w_0();
        let field = field.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        Some(field.child(input))
    }
}
