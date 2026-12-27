//! What the user sets up: switches and numbers, until they are applied or forgotten.

use gpui_kit::component::input::InputState;
use gpui_kit::{App, Context, Entity, Window};
use onyx_core::Permissions;
use onyx_properties::{Draft, Facts};

use super::fields::Target;
use super::{Form, PropertiesEvent, PropertiesView};

impl PropertiesView {
    /// Changes what is set up. The fields follow.
    pub(super) fn edit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Draft),
    ) {
        self.handed_over = false;
        change(&mut self.draft);
        self.numbers.show(&self.draft, window, cx);
        cx.notify();
    }

    pub(super) fn type_number(
        &mut self,
        target: Target,
        field: &Entity<InputState>,
        cx: &mut Context<Self>,
    ) {
        let text = field.read(cx).value();
        if let Some(grid) = target.grid(&mut self.draft) {
            // Somebody may still be typing. The switches show what is meant so far.
            let _ = grid.write_octal(&text);
        }
        cx.notify();
    }

    /// Whether a number is not whole yet, so that nobody knows what it means.
    pub(super) fn is_typing(&self, cx: &App) -> bool {
        Target::ALL.into_iter().any(|target| {
            let text = self.numbers.field(target).read(cx).value();
            let is_shown = target.of(&self.draft).is_some();
            is_shown && !text.is_empty() && Permissions::parse_octal(&text).is_err()
        })
    }

    /// Hands over what was changed, and leaves. The app shows how the change goes.
    pub(super) fn finish(&mut self, cx: &mut Context<Self>) {
        if self.is_typing(cx) {
            return;
        }
        let items = self.facts().and_then(Facts::changeable);
        if let (Some(edit), Some(items)) = (self.draft.edit(), items) {
            cx.emit(PropertiesEvent::AccessWanted { items, edit });
        }
        match self.form {
            Form::Dialog => cx.emit(PropertiesEvent::Closed),
            Form::Sidebar => {
                self.handed_over = true;
                cx.notify();
            }
        }
    }

    /// Forgets what was set up.
    pub(super) fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.draft = self.facts().map_or_default(Draft::new);
        self.numbers.show(&self.draft, window, cx);
        cx.notify();
    }
}
