//! Makes a folder on the way, to save into it.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Subscription, Window};
use onyx_core::{NameRules, NewName};
use onyx_picker::make_folder;

use super::{PickerBar, PickerEvent, Stage};

/// The field for its name.
pub(super) struct NewFolder {
    pub(super) input: Entity<InputState>,
    _typing: Subscription,
}

impl PickerBar {
    /// Asks for the name.
    pub(super) fn ask_for_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Name of the folder"));
        let typing = cx.subscribe_in(&input, window, |bar, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } => bar.make_folder(window, cx),
            InputEvent::Change => {
                bar.problem = None;
                cx.notify();
            }
            InputEvent::Focus | InputEvent::Blur => {}
        });
        input.update(cx, |input, cx| input.focus(window, cx));
        self.problem = None;
        self.stage = Stage::NewFolder(NewFolder {
            input,
            _typing: typing,
        });
        cx.notify();
    }

    /// Makes it, and goes there.
    pub(super) fn make_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Stage::NewFolder(new) = &self.stage else {
            return;
        };
        let text = new.input.read(cx).value();
        let name = match NewName::parse(text.trim(), NameRules::of_this_system()) {
            Ok(name) => name,
            Err(problem) => return self.refuse(&problem.to_string(), cx),
        };
        let around = self.folder.clone();
        let made = cx.background_spawn(async move { make_folder(&around, &name) });
        // Not kept in the bar: what was begun on the disk has to be told.
        cx.spawn_in(window, async move |bar, cx| {
            let made = made.await;
            let _ = bar.update_in(cx, |bar, window, cx| match made {
                Ok(folder) => {
                    bar.stage = Stage::Choosing;
                    bar.problem = None;
                    cx.emit(PickerEvent::FolderWanted(folder));
                    if !bar.focus_name(window, cx) {
                        cx.emit(PickerEvent::FilesWanted);
                    }
                    cx.notify();
                }
                Err(error) => bar.refuse(&error.to_string(), cx),
            });
        })
        .detach();
    }
}
