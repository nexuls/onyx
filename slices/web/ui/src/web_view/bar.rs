//! What stands above the page: the ways back and forward, the address, and the ways out.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::Input;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Action, Context, Role, Window, div, px};
use onyx_ui::components::{Available as _, Room, icon_button};
use onyx_ui::tokens::{bar, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};
use onyx_web::{Order, Target, readable};

use super::WebView;
use crate::actions::{BROWSER, EditSource, GoBack, GoForward, LoadAgain, OpenOutside};

impl WebView {
    pub(super) fn bar(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let has_page = self.target.is_some();
        let (back, forward) = self.can_go;
        let load = if self.is_busy && self.is_open {
            icon_button("stop", IconName::X, Room::Bar)
                .accessibility_label("Stop loading")
                .tooltip("Stop loading")
                .on_click(cx.listener(|view, _, _, cx| view.send(Order::Stop, cx)))
        } else {
            self.button(IconName::RotateCw, "Load again", &LoadAgain)
                .available(has_page)
        };
        let source = self
            .file()
            .map(|_| self.button(IconName::Code, "Edit the source", &EditSource));
        let outside = self
            .button(
                IconName::ExternalLink,
                "Open in the default browser",
                &OpenOutside,
            )
            .available(has_page);
        let (icon, about, color) = match &self.target {
            None => (IconName::Search, "", palette.muted),
            Some(Target::Page(_)) => (IconName::File, "From this computer", palette.muted),
            Some(Target::Web(address)) if address.starts_with("https:") => {
                (IconName::Lock, "The connection is encrypted", palette.muted)
            }
            Some(Target::Web(_)) => (
                IconName::LockOpen,
                "The connection is not encrypted",
                palette.danger,
            ),
        };
        let sign = div()
            .id("connection")
            .role(Role::Image)
            .aria_label(about)
            .test_support()
            .child(Icon::new(icon).with_size(px(13.0)).text_color(color.hsla()));
        let address = Input::new(&self.address)
            .small()
            .aria_label("Address")
            .prefix(sign);
        div()
            .id("browser-bar")
            .role(Role::Toolbar)
            .aria_label("Browser")
            .flex_none()
            .h(bar::HEADER)
            .px(space::SMALL)
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .border_b_1()
            .border_color(palette.hairline.hsla())
            .child(
                self.button(IconName::ArrowLeft, "Back", &GoBack)
                    .available(back),
            )
            .child(
                self.button(IconName::ArrowRight, "Forward", &GoForward)
                    .available(forward),
            )
            .child(load)
            .child(div().flex_1().min_w_0().px(space::TIGHT).child(address))
            .children(source)
            .child(outside)
    }

    /// Sends a command to this view, which may not have the keys.
    fn button(
        &self,
        icon: IconName,
        words: &'static str,
        command: &(impl Action + Clone),
    ) -> Button {
        let (sent, view) = (command.clone(), self.focus.clone());
        icon_button(words, icon, Room::Bar)
            .accessibility_label(words)
            .tooltip_with_action(words, command, Some(BROWSER))
            .on_click(move |_, window, cx| view.dispatch_action(&sent, window, cx))
    }

    /// Shows where the page is, unless the user is writing there.
    pub(super) fn show_address(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_writing =
            gpui_kit::Focusable::focus_handle(self.address.read(cx), cx).is_focused(window);
        if is_writing || !std::mem::take(&mut self.is_address_old) {
            return;
        }
        let words = match &self.sought {
            Some((file, _)) => file.as_path().display().to_string(),
            None => self.target.as_ref().map_or_default(readable),
        };
        self.address
            .update(cx, |address, cx| address.set_value(words, window, cx));
    }
}
