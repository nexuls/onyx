//! The field on the card of the speaker, for the name that all guests see.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::input::{Escape, Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Entity, FocusHandle, MouseButton, Subscription, Window, div};
use onyx_guests::{HostName, Settings};
use onyx_ui::{ActiveSettings as _, change_settings};

use crate::GuestsPanel;

/// While the speaker types.
pub(crate) struct Naming {
    input: Entity<InputState>,
    /// What had the keys before, and gets them again.
    before: Option<FocusHandle>,
    _events: Subscription,
}

impl GuestsPanel {
    pub(crate) fn rename(window: &mut Window, cx: &mut Context<Self>) {
        let panel = cx.weak_entity();
        // The talk takes the keys back after each click in here, and that comes first.
        window.defer(cx, move |window, cx| {
            // Fails only when the talk has just ended.
            let _ = panel.update(cx, |panel, cx| panel.begin_name(window, cx));
        });
    }

    fn begin_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = cx.settings::<Settings>().name.clone();
        let name = name.chosen().unwrap_or_default().to_owned();
        let whole = 0..name.len();
        let input = cx.new(|cx| {
            let hint = HostName::default();
            InputState::new(window, cx)
                .placeholder(hint.as_str().to_owned())
                .default_value(name)
        });
        let before = window.focused(cx);
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.set_selected_range(whole, cx);
        });
        let events = cx.subscribe_in(&input, window, |panel, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } => {
                panel.keep_name(cx);
                panel.end_name(window, cx);
            }
            // The user went on with something else, which has the keys already.
            InputEvent::Blur => {
                panel.keep_name(cx);
                panel.naming = None;
                cx.notify();
            }
            InputEvent::Change | InputEvent::Focus => {}
        });
        self.naming = Some(Naming {
            input,
            before,
            _events: events,
        });
        cx.notify();
    }

    fn keep_name(&self, cx: &mut Context<Self>) {
        if let Some(naming) = &self.naming {
            let name = HostName::typed(&naming.input.read(cx).value());
            change_settings::<Settings>(cx, |it| it.name = name);
        }
    }

    fn end_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let before = self.naming.take().and_then(|it| it.before);
        if let Some(before) = before {
            window.focus(&before, cx);
        }
        cx.notify();
    }

    /// The field, while there is one.
    pub(crate) fn name_field(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let naming = self.naming.as_ref()?;
        let field = div()
            .id("host-name")
            .test_support()
            .min_w_0()
            .flex()
            .items_center()
            // Otherwise the talk would take the keys away after a click into the field.
            .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_action(cx.listener(|panel, _: &Escape, window, cx| panel.end_name(window, cx)))
            .child(Input::new(&naming.input).small().aria_label("Your name"));
        Some(field.into_any_element())
    }
}
