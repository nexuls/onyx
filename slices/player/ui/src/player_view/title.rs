//! The title of the film, and the buttons that the app puts beside it.

use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, MouseButton, SharedString};
use onyx_ui::components::{Room, icon_button};

use super::controls::light;
use super::{Extent, PlayerView};

impl PlayerView {
    /// The card in the corner has a title of its own.
    pub(super) fn has_title(&self) -> bool {
        match self.extent {
            Extent::Inside => !self.tools.is_empty(),
            Extent::Theatre | Extent::Full => true,
            Extent::Small => false,
        }
    }

    /// What the file says, or else its name.
    #[must_use]
    pub fn title(&self) -> SharedString {
        let written = self.player().and_then(|player| player.film().title.clone());
        let name = || {
            let name = self.path().name();
            name.map_or_else(String::new, |name| name.display().to_string())
        };
        written.unwrap_or_else(name).into()
    }

    pub(super) fn tool_buttons(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let tools = self.tools.iter().enumerate().map(|(position, tool)| {
            let action = tool.action.boxed_clone();
            icon_button(("player-tool", position), tool.icon, Room::Bar)
                .custom(light(cx))
                .accessibility_label(tool.words)
                .tooltip(tool.words)
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .on_click(cx.listener(move |view, _, window, cx| {
                    view.focus(window, cx);
                    window.dispatch_action(action.boxed_clone(), cx);
                }))
                .into_any_element()
        });
        tools.collect()
    }
}
