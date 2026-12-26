//! [`CommitBox`]: writes the message of the next commit, and makes it.
//!
//! The message belongs to the repository. It is the same in every view of it, and is
//! still there at the next start.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Role, SharedString, Subscription, Window, div, px};
use onyx_git::{Action, Message};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::actions::MESSAGE;
use crate::repositories::RepositoriesEvent;
use crate::repository_model::RepositoryModel;
use crate::{Ground, Repositories, actions, words};

pub(crate) struct CommitBox {
    repositories: Entity<Repositories>,
    model: Option<(Entity<RepositoryModel>, Subscription)>,
    pub(crate) message: Entity<TextareaState>,
    ground: Ground,
    _subscriptions: [Subscription; 2],
}

impl CommitBox {
    pub(crate) fn new(
        repositories: Entity<Repositories>,
        ground: Ground,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let message =
            cx.new(|cx| TextareaState::new(window, cx).placeholder("Message of the commit"));
        Self {
            _subscriptions: [
                cx.subscribe(&message, |view, _, event, cx| match event {
                    InputEvent::Change => view.remember(cx),
                    InputEvent::PressEnter { .. } | InputEvent::Focus | InputEvent::Blur => {}
                }),
                cx.subscribe_in(&repositories, window, |view, _, event, window, cx| {
                    if *event == RepositoriesEvent::KnownChanged {
                        view.recall(window, cx);
                    }
                }),
            ],
            repositories,
            model: None,
            message,
            ground,
        }
    }

    /// Writes for this repository from now on.
    pub(crate) fn set_model(
        &mut self,
        model: Entity<RepositoryModel>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.model.as_ref().is_none_or(|(known, _)| *known != model) {
            let changes = cx.observe(&model, |_, _, cx| cx.notify());
            self.model = Some((model, changes));
            self.recall(window, cx);
            cx.notify();
        }
    }

    fn remember(&self, cx: &mut Context<Self>) {
        let Some((model, _)) = &self.model else {
            return;
        };
        let root = model.read(cx).repository().root().clone();
        let message = self.message.read(cx).value();
        self.repositories.update(cx, |repositories, cx| {
            repositories.set_message(&root, &message, cx);
        });
        cx.notify();
    }

    /// Takes over what was written somewhere else.
    fn recall(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((model, _)) = &self.model else {
            return;
        };
        let root = model.read(cx).repository().root();
        let known = self.repositories.read(cx).known().message(root).to_owned();
        if self.message.read(cx).value() != known {
            self.message
                .update(cx, |message, cx| message.set_value(known, window, cx));
            cx.notify();
        }
    }

    /// How many files would be in it. `None` while it cannot be made.
    fn ready(&self, cx: &Context<Self>) -> Option<Message> {
        let model = self.model.as_ref()?.0.read(cx);
        let staged = model.state()?.status.staged();
        let message = Message::parse(&self.message.read(cx).value())?;
        (staged > 0 && !model.is_committing()).then_some(message)
    }

    pub(crate) fn commit(&self, cx: &mut Context<Self>) {
        if let (Some(message), Some((model, _))) = (self.ready(cx), &self.model) {
            model.update(cx, |model, cx| model.act(Action::Commit(message), cx));
        }
    }

    /// What git or a hook has said against the last commit.
    fn refusal(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let words = self.model.as_ref()?.0.read(cx).refused()?.clone();
        let palette = cx.strata().palette();
        let ground = self.ground.color(&palette);
        let text = div()
            .id("refusal")
            .role(Role::Alert)
            .aria_label(format!("Could not commit: {words}"))
            .test_support()
            .max_h(px(140.0))
            .overflow_y_scrollbar()
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(text::SMALL)
            .text_color(palette.readable_on(palette.danger, ground).hsla())
            .child(words);
        Some(text)
    }
}

impl Render for CommitBox {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let model = self.model.as_ref().map(|(model, _)| model.read(cx));
        let state = model.and_then(RepositoryModel::state);
        let committing = model.is_some_and(RepositoryModel::is_committing);
        let label: SharedString = state.map_or_else(
            || "Commit".into(),
            |state| words::commit(&state.status, committing).into(),
        );
        let ready = self.ready(cx).is_some();
        let compact = self.ground == Ground::Base;
        let button = Button::new("commit")
            .primary()
            .label(label)
            .disabled(!ready)
            .map(|button| {
                if compact {
                    button.xsmall()
                } else {
                    button.small()
                }
            })
            .w_full()
            .on_click(cx.listener(|view, _, _, cx| view.commit(cx)));
        let message = Textarea::new(&self.message)
            .h(px(if compact { 56.0 } else { 80.0 }))
            .disabled(committing)
            .aria_label("Message of the commit")
            .map(|field| self.ground.text(field));
        div()
            .id("commit-box")
            .key_context(MESSAGE)
            .on_action(cx.listener(|view, _: &actions::Commit, _, cx| view.commit(cx)))
            .flex_none()
            .p(space::SMALL)
            .flex()
            .flex_col()
            .gap(space::SMALL)
            .border_t_1()
            .border_color(palette.hairline.hsla())
            .children(self.refusal(cx))
            .child(message)
            .child(button)
    }
}
