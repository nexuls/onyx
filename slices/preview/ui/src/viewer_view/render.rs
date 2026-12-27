//! Draws the row of buttons and the file below it, and connects the keys.

use gpui_kit::assets::IconName;
use gpui_kit::base::{FocusTrapElement as _, TestSupportExt as _};
use gpui_kit::component::button::Button;
use gpui_kit::prelude::*;
use gpui_kit::{Action, AnyElement, Context, Pixels, Role, SharedString, Window, div, px};
use onyx_preview::{Turn, Way};
use onyx_ui::components::{Available as _, Room, icon_button};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::{Place, Step, ViewerEvent, ViewerView};
use crate::actions::{
    CloseQuickPreview, FileAbove, FileBelow, NextFile, OpenShown, PreviousFile, QUICK,
    ShowRealSize, ShowWhole, TYPING, TurnLeft, TurnRight, VIEWER, ZoomIn, ZoomOut,
};
use crate::picture_view::PictureView;

/// As high as the title of any other card.
const HEADER: Pixels = px(40.0);

impl Render for ViewerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The bar of a picture says more once that is there.
        let content = div().flex_1().min_h_0();
        let content = match &self.place {
            Place::Tab { .. } => content.p(space::MEDIUM).child(self.glance.clone()),
            Place::Card(body) => content.child(body.view.clone()),
        };
        let view = div()
            .id("viewer")
            .role(match self.place {
                Place::Tab { .. } => Role::Group,
                Place::Card(_) => Role::Dialog,
            })
            .aria_label(match self.place {
                Place::Tab { .. } => "Viewer",
                Place::Card(_) => "Quick preview",
            })
            .key_context(match self.place {
                Place::Tab { .. } => VIEWER,
                // Letters are letters there, and not commands.
                Place::Card(ref body) if (body.is_typing)(window, cx) => TYPING,
                Place::Card(_) => QUICK,
            })
            .test_support()
            .size_full()
            .flex()
            .flex_col()
            .child(self.header(cx))
            .child(content);
        let view = Self::with_commands(view, cx);
        match self.place {
            Place::Tab { .. } => view.track_focus(&self.focus).into_any_element(),
            // Nothing behind the card can be reached with Tab.
            Place::Card(_) => view
                .focus_trap("quick-preview", &self.focus)
                .into_any_element(),
        }
    }
}

impl ViewerView {
    fn with_commands<E: InteractiveElement>(view: E, cx: &mut Context<Self>) -> E {
        /// Commands that act on the picture, if there is one.
        macro_rules! pictures {
            ($view:expr, $($action:ident => $change:expr;)*) => {
                $view$(.on_action(cx.listener(|view, _: &$action, _, cx| {
                    view.with_picture(cx, $change);
                })))*
            };
        }
        /// Commands that go to another file.
        macro_rules! steps {
            ($view:expr, $($action:ident => $step:ident;)*) => {
                $view$(.on_action(cx.listener(|view, _: &$action, _, cx| {
                    view.step(Step::$step, cx);
                })))*
            };
        }
        let view = pictures!(view,
            ZoomIn => PictureView::zoom_in;
            ZoomOut => PictureView::zoom_out;
            ShowWhole => PictureView::show_whole;
            ShowRealSize => PictureView::show_real_size;
            TurnRight => |picture, cx| picture.turn(Turn::to_the_right, cx);
            TurnLeft => |picture, cx| picture.turn(Turn::to_the_left, cx);
        );
        let view = steps!(view,
            NextFile => Next;
            PreviousFile => Previous;
            FileBelow => Down;
            FileAbove => Up;
        );
        view.on_action(cx.listener(|_, _: &OpenShown, _, cx| cx.emit(ViewerEvent::OpenWanted)))
            .on_action(cx.listener(|_, _: &CloseQuickPreview, _, cx| cx.emit(ViewerEvent::Closed)))
    }

    fn with_picture(
        &self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut PictureView, &mut Context<PictureView>),
    ) {
        if let Some(picture) = self.glance.read(cx).picture().cloned() {
            picture.update(cx, change);
        }
    }

    /// Next and previous, the name, and what can be done with the file.
    fn header(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let name = match self.path().name() {
            Some(name) => name.display().to_string(),
            None => self.path().as_path().display().to_string(),
        };
        let name = SharedString::from(name);
        let is_card = matches!(self.place, Place::Card(_));
        let has_picture = self.glance.read(cx).picture().is_some();
        let turn = has_picture.then(|| {
            Self::button(
                "turn",
                IconName::RotateCw,
                "Turn to the right",
                TurnRight,
                cx,
            )
        });
        let tools = self.tools.iter().enumerate().map(|(position, tool)| {
            let action = tool.action.boxed_clone();
            icon_button(("viewer-tool", position), tool.icon, Room::Row)
                .accessibility_label(tool.words)
                .tooltip(tool.words)
                .on_click(cx.listener(move |view, _, window, cx| {
                    window.focus(&view.focus, cx);
                    window.dispatch_action(action.boxed_clone(), cx);
                }))
        });
        let tools: Vec<_> = tools.collect();
        let card = is_card.then(|| {
            let open = IconName::SquareArrowOutUpRight;
            div()
                .flex_none()
                .flex()
                .gap(space::TIGHT)
                .child(Self::button("open", open, "Open", OpenShown, cx))
                .child(Self::button(
                    "close",
                    IconName::X,
                    "Close",
                    CloseQuickPreview,
                    cx,
                ))
        });
        let count: Option<AnyElement> = self.count().map(|count| {
            div()
                .flex_none()
                .text_size(text::SMALL)
                .text_color(palette.muted.hsla())
                .child(count)
                .into_any_element()
        });
        let (back, on) = (IconName::ChevronLeft, IconName::ChevronRight);
        div()
            .id("viewer-tools")
            .role(Role::Toolbar)
            .aria_label("Viewer tools")
            .test_support()
            .flex_none()
            .h(HEADER)
            .px(space::SMALL)
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .border_b_1()
            .border_color(palette.hairline.hsla())
            .child(
                Self::button("previous", back, "Previous file", PreviousFile, cx)
                    .available(self.can_go(Way::Back)),
            )
            .child(
                Self::button("next", on, "Next file", NextFile, cx).available(self.can_go(Way::On)),
            )
            .child(div().min_w_0().px(space::SMALL).truncate().child(name))
            .children(count)
            .child(div().flex_1())
            .children(turn)
            .children(tools)
            .children(card)
    }

    fn button(
        id: &'static str,
        icon: IconName,
        words: &'static str,
        command: impl Action + Clone,
        cx: &Context<Self>,
    ) -> Button {
        icon_button(id, icon, Room::Row)
            .accessibility_label(words)
            .tooltip_with_action(words, &command, Some(VIEWER))
            .on_click(cx.listener(move |view, _, window, cx| {
                window.focus(&view.focus, cx);
                window.dispatch_action(command.boxed_clone(), cx);
            }))
    }
}
