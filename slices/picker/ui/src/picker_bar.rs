//! [`PickerBar`]: what the program wants to know, and the buttons that answer it.

use std::ops::Range;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Entity, EventEmitter, FocusHandle, SharedString, Subscription, Task, Window,
};
use onyx_core::AbsPath;
use onyx_picker::{Chosen, Question, Wanted};
use onyx_ui::sentence;

use self::new_folder::NewFolder;

mod deciding;
mod new_folder;
mod render;

/// Something that is chosen among the files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    /// Where it is.
    pub path: AbsPath,
    /// Whether it opens as a folder.
    pub is_folder: bool,
}

/// What the bar cannot do on its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PickerEvent {
    /// The user has decided. This is the answer.
    Done(Chosen),
    /// The user wants nothing.
    Left,
    /// The user wants to go there.
    FolderWanted(AbsPath),
    /// The user wants to see other kinds of files. It is the position of the filter.
    FilterChosen(usize),
    /// The bar has given up the keys, which belong to the files then.
    FilesWanted,
}

/// How far the user is.
enum Stage {
    /// Nothing is decided.
    Choosing,
    /// The disk is being asked about it. Dropping it forgets the question.
    Looking(#[allow(dead_code, reason = "kept because dropping it ends the task")] Task<()>),
    /// There is a file already, and the program would replace it.
    Replacing(AbsPath),
    /// The user makes a folder.
    NewFolder(NewFolder),
}

/// The bar. It asks for a name as well if the program wants to save.
pub struct PickerBar {
    question: Question,
    folder: AbsPath,
    picks: Vec<Pick>,
    name: Entity<InputState>,
    filter: usize,
    /// What is chosen of [`Question::choices`], in their order.
    choices: Vec<String>,
    stage: Stage,
    problem: Option<SharedString>,
    /// Has the keys while the user is asked about a file that is there.
    focus: FocusHandle,
    _typing: Subscription,
}

impl EventEmitter<PickerEvent> for PickerBar {}

impl PickerBar {
    /// The bar for this question, beginning in `folder`.
    pub fn new(
        question: Question,
        folder: AbsPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let suggested = match &question.wanted {
            Wanted::NewFile(name) => name.clone(),
            Wanted::Files(_) | Wanted::Folders(_) | Wanted::PlaceFor(_) => String::new(),
        };
        let name = cx.new(|cx| InputState::new(window, cx).default_value(suggested));
        let typing = cx.subscribe_in(&name, window, |bar, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } => bar.accept(window, cx),
            InputEvent::Change => bar.begin_again(cx),
            InputEvent::Focus | InputEvent::Blur => {}
        });
        Self {
            filter: question.filter,
            choices: question.choices.iter().map(|it| it.now.clone()).collect(),
            question,
            folder,
            picks: Vec::new(),
            name,
            stage: Stage::Choosing,
            problem: None,
            focus: cx.focus_handle(),
            _typing: typing,
        }
    }

    /// Takes the keys if there is a name to type. Says whether there is.
    pub fn focus_name(&self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Wanted::NewFile(_) = self.question.wanted else {
            return false;
        };
        self.name.update(cx, |input, cx| {
            input.focus(window, cx);
            // The ending says what the file is, and mostly stays.
            let stem = stem(&input.value());
            input.set_selected_range(stem, cx);
        });
        true
    }

    /// The files show another folder now.
    pub fn set_folder(&mut self, folder: AbsPath, cx: &mut Context<Self>) {
        if self.folder != folder {
            self.folder = folder;
            self.picks.clear();
            self.begin_again(cx);
        }
    }

    /// Something else is chosen among the files.
    pub fn set_picks(&mut self, picks: Vec<Pick>, window: &mut Window, cx: &mut Context<Self>) {
        if self.picks == picks {
            return;
        }
        self.picks = picks;
        // A file that is there lends its name to the new one.
        if let Wanted::NewFile(_) = self.question.wanted
            && let [pick] = self.picks.as_slice()
            && !pick.is_folder
            && let Some(name) = pick.path.name()
        {
            let name = name.display().to_string();
            self.name
                .update(cx, |input, cx| input.set_value(name, window, cx));
        }
        self.begin_again(cx);
    }

    /// Whatever was asked belongs to another choice.
    fn begin_again(&mut self, cx: &mut Context<Self>) {
        self.problem = None;
        if !matches!(self.stage, Stage::NewFolder(_)) {
            self.stage = Stage::Choosing;
        }
        cx.notify();
    }

    /// Takes one step back, and leaves the dialog if there is none.
    pub fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.problem = None;
        match std::mem::replace(&mut self.stage, Stage::Choosing) {
            Stage::Choosing | Stage::Looking(_) => cx.emit(PickerEvent::Left),
            Stage::Replacing(_) => {
                self.focus_name(window, cx);
            }
            Stage::NewFolder(_) => cx.emit(PickerEvent::FilesWanted),
        }
        cx.notify();
    }

    /// Says why something did not work, until the user does something else.
    pub fn refuse(&mut self, problem: &str, cx: &mut Context<Self>) {
        self.problem = Some(sentence(problem));
        cx.notify();
    }

    fn choose_filter(&mut self, position: usize, cx: &mut Context<Self>) {
        self.filter = position;
        cx.emit(PickerEvent::FilterChosen(position));
        cx.notify();
    }

    fn choose(&mut self, choice: usize, value: String, cx: &mut Context<Self>) {
        if let Some(chosen) = self.choices.get_mut(choice) {
            *chosen = value;
            cx.notify();
        }
    }
}

/// The part of a name before its ending.
fn stem(name: &str) -> Range<usize> {
    let dot = name.rfind('.').filter(|at| *at > 0);
    0..dot.unwrap_or(name.len())
}
