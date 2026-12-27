//! [`LockedView`]: asks for the password of a document (PRV-06). Nobody keeps it: it is
//! known only to the view that shows the document.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, FocusHandle, Focusable as _, Role, SharedString, Subscription, Task,
    WeakEntity, Window, div, px,
};
use onyx_core::AbsPath;
use onyx_preview::{Document, PreviewError, Unreadable};
use onyx_ui::components::{Available as _, Room, word_button};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::GlanceView;
use crate::glance_view::sentence;

pub(crate) struct LockedView {
    path: AbsPath,
    glance: WeakEntity<GlanceView>,
    /// Made when it is drawn first, since it needs the window.
    field: Option<(Entity<InputState>, Subscription)>,
    progress: Progress,
}

enum Progress {
    Asking,
    /// Dropping it gives it up.
    Trying {
        _opening: Task<()>,
    },
    Refused(SharedString),
}

impl LockedView {
    pub(crate) const fn new(path: AbsPath, glance: WeakEntity<GlanceView>) -> Self {
        Self {
            path,
            glance,
            field: None,
            progress: Progress::Asking,
        }
    }

    pub(crate) const fn path(&self) -> &AbsPath {
        &self.path
    }

    /// Where the password is typed.
    pub(crate) fn focus(&self, cx: &App) -> Option<FocusHandle> {
        self.field.as_ref().map(|(input, _)| input.focus_handle(cx))
    }

    fn password(&self, cx: &App) -> String {
        let field = self.field.as_ref();
        field.map_or_else(String::new, |(input, _)| input.read(cx).value().to_string())
    }

    fn unlock(&mut self, cx: &mut Context<Self>) {
        let password = self.password(cx);
        if password.is_empty() || matches!(self.progress, Progress::Trying { .. }) {
            return;
        }
        let answer = Document::open(self.path.clone(), password.clone());
        let opening = cx.spawn(async move |view, cx| {
            let refused = match answer.recv().await {
                Ok(Ok(document)) => {
                    let Ok((path, glance)) = view.read_with(cx, |view: &Self, _| {
                        (view.path.clone(), view.glance.clone())
                    }) else {
                        return;
                    };
                    let _ = glance.update(cx, |glance, cx| {
                        glance.show_document(path, password, document, cx);
                    });
                    return;
                }
                Ok(Err(PreviewError::Unreadable(Unreadable::Locked))) => {
                    "This is not the password.".into()
                }
                Ok(Err(error)) => sentence(&error.to_string()),
                Err(_) => "The document did not open.".into(),
            };
            let _ = view.update(cx, |view, cx| {
                view.progress = Progress::Refused(refused);
                cx.notify();
            });
        });
        self.progress = Progress::Trying { _opening: opening };
        cx.notify();
    }

    fn field(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some((input, _)) = &self.field {
            return input.clone();
        }
        let input = cx.new(|cx| {
            let input = InputState::new(window, cx).masked(true);
            input.placeholder("Password")
        });
        let events = cx.subscribe(&input, |view, _, event, cx| match event {
            InputEvent::PressEnter { .. } => view.unlock(cx),
            InputEvent::Change => {
                if matches!(view.progress, Progress::Refused(_)) {
                    view.progress = Progress::Asking;
                }
                // The button follows whether there is anything to try.
                cx.notify();
            }
            InputEvent::Focus | InputEvent::Blur => {}
        });
        self.field = Some((input.clone(), events));
        input
    }
}

impl Render for LockedView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let input = self.field(window, cx);
        let palette = cx.strata().palette();
        let (is_busy, refused) = match &self.progress {
            Progress::Asking => (false, None),
            Progress::Trying { .. } => (true, None),
            Progress::Refused(reason) => (false, Some(reason.clone())),
        };
        let (line, color, role) = match refused {
            Some(reason) => (reason, palette.danger, Role::Alert),
            None => (
                "This document needs a password.".into(),
                palette.muted,
                Role::Label,
            ),
        };
        let can_try = !is_busy && !self.password(cx).is_empty();
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(space::MEDIUM)
            .child(
                Icon::new(IconName::Lock)
                    .with_size(px(40.0))
                    .text_color(palette.muted.hsla()),
            )
            .child(
                div()
                    .id("locked")
                    .role(role)
                    .aria_label(line.clone())
                    .test_support()
                    .text_size(text::SMALL)
                    .text_color(color.hsla())
                    .child(line),
            )
            .child(
                div()
                    .w_full()
                    .max_w(px(320.0))
                    .flex()
                    .gap(space::SMALL)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&input).mask_toggle().aria_label("Password")),
                    )
                    .child(
                        word_button("unlock", "Open", Room::Open)
                            .primary()
                            .available(can_try)
                            .on_click(cx.listener(|view, _, _, cx| view.unlock(cx))),
                    ),
            )
    }
}
