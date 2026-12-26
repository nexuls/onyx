//! Asks for the passphrase of an encrypted drive, and opens the drive with it.
//!
//! The passphrase goes to the service that unlocks, and is kept nowhere.

use std::sync::Arc;
use std::thread;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::FocusTrapElement as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, KeyBinding, Role, SharedString, Subscription,
    Window, actions, div,
};
use onyx_core::{AbsPath, DormantVolume};
use onyx_places::{DriveError, DriveService, Passphrase};
use onyx_ui::components::{Available as _, Room, word_button};
use onyx_ui::{ActiveStrata as _, Shortcut, ShortcutGroup, ToHsla as _};

use crate::question;

const CONTEXT: &str = "Unlock";

actions!(
    unlock,
    [
        /// Leaves the drive locked.
        LeaveLocked
    ]
);

/// Binds the key. Call once at the start.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", LeaveLocked, Some(CONTEXT))]);
}

/// The command in words.
pub(crate) fn shortcuts() -> ShortcutGroup {
    ShortcutGroup {
        title: "When a drive is locked",
        shortcuts: vec![Shortcut::new("Leave it locked", LeaveLocked)],
    }
}

/// How it ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum UnlockEvent {
    /// The user does not want it any more.
    Left,
    /// The files are here.
    Opened(AbsPath),
}

/// How far it is.
enum Progress {
    /// The user is typing.
    Asking,
    /// The drive takes a second on purpose, so that nobody can try many passphrases.
    Unlocking,
    /// It did not open, for this reason.
    Refused(SharedString),
}

/// Asks, and unlocks.
pub(crate) struct UnlockView {
    volume: DormantVolume,
    drives: Arc<dyn DriveService>,
    input: Entity<InputState>,
    progress: Progress,
    focus: FocusHandle,
    _typing: Subscription,
}

impl EventEmitter<UnlockEvent> for UnlockView {}

impl UnlockView {
    pub(crate) fn new(
        volume: DormantVolume,
        drives: Arc<dyn DriveService>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            let input = InputState::new(window, cx).masked(true);
            input.placeholder("Passphrase")
        });
        let typing = cx.subscribe(&input, |view, _, event, cx| match event {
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
        Self {
            volume,
            drives,
            input,
            progress: Progress::Asking,
            focus: cx.focus_handle(),
            _typing: typing,
        }
    }

    pub(crate) fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| input.focus(window, cx));
    }

    fn passphrase(&self, cx: &App) -> Option<Passphrase> {
        Passphrase::parse(self.input.read(cx).value().to_string())
    }

    /// On a thread of its own, because the system may ask the user something as well.
    fn unlock(&mut self, cx: &mut Context<Self>) {
        if matches!(self.progress, Progress::Unlocking) {
            return;
        }
        let Some(passphrase) = self.passphrase(cx) else {
            return;
        };
        let (sender, answer) = async_channel::bounded(1);
        let (drives, device) = (Arc::clone(&self.drives), self.volume.device.clone());
        let started = thread::Builder::new().name("unlock".into()).spawn(move || {
            // Nobody listens any more if the dialog was closed.
            let _ = sender.send_blocking(drives.unlock(&device, &passphrase));
        });
        if let Err(error) = started {
            self.progress = Progress::Refused(format!("{error}.").into());
            return cx.notify();
        }
        self.progress = Progress::Unlocking;
        cx.notify();
        cx.spawn(async move |view, cx| {
            let answer = answer.recv().await;
            // Fails when the dialog was closed.
            let _ = view.update(cx, |view, cx| {
                view.progress = match answer {
                    Ok(Ok(folder)) => {
                        cx.emit(UnlockEvent::Opened(folder));
                        Progress::Unlocking
                    }
                    // The user closed the question of the system, and can try again.
                    Ok(Err(DriveError::Cancelled)) => Progress::Asking,
                    Ok(Err(error)) => Progress::Refused(format!("{error}.").into()),
                    Err(_) => Progress::Refused("The drive did not answer.".into()),
                };
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for UnlockView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let title = SharedString::from(format!("Unlock “{}”", self.volume.name));
        let (busy, refused) = match &self.progress {
            Progress::Asking => (false, None),
            Progress::Unlocking => (true, None),
            Progress::Refused(reason) => (false, Some(reason.clone())),
        };
        let input = Input::new(&self.input)
            .mask_toggle()
            .aria_label("Passphrase")
            .when(refused.is_some(), |input| {
                input.border_color(palette.danger.hsla())
            });
        let hint = "Onyx does not keep the passphrase.";
        let (line, color, role) = match refused {
            Some(reason) => (reason, palette.danger, Role::Alert),
            None => (SharedString::from(hint), palette.muted, Role::Label),
        };
        let line = div()
            .id("unlock-line")
            .role(role)
            .aria_label(line.clone())
            .test_support()
            .text_color(color.hsla())
            .child(line);
        let leave = word_button("leave-locked", "Cancel", Room::Open)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(UnlockEvent::Left)));
        let label = if busy { "Unlocking…" } else { "Unlock" };
        let unlock = word_button("unlock", label, Room::Open)
            .primary()
            .available(!busy && self.passphrase(cx).is_some())
            .on_click(cx.listener(|view, _, _, cx| view.unlock(cx)));
        question::card("unlock", title)
            .test_support()
            .key_context(CONTEXT)
            .on_action(cx.listener(|_, _: &LeaveLocked, _, cx| cx.emit(UnlockEvent::Left)))
            .child(input)
            .child(line)
            .child(question::answers().child(leave).child(unlock))
            .focus_trap("unlock-trap", &self.focus)
    }
}
