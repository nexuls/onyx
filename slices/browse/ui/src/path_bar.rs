//! [`PathBar`]: where the user is, as steps to click or as text to edit
//! (BRW-05).

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, EventEmitter, Role, SharedString, Subscription, Window, div, px};
use onyx_browse::parse_path_input;
use onyx_core::AbsPath;
use onyx_ui::tokens::{radius, space};
use onyx_ui::{ActiveStrata as _, FileDrop, FileTarget as _, ToHsla as _};

/// More steps than this do not fit most windows. The first and the last matter
/// most, so the middle is left out.
const MOST_STEPS: usize = 5;

/// The path bar of one folder view.
pub(crate) struct PathBar {
    folder: AbsPath,
    home: Option<AbsPath>,
    editing: Option<Editing>,
}

struct Editing {
    input: Entity<InputState>,
    /// The text cannot be a path.
    refused: bool,
    _events: Subscription,
}

/// What the user did with the bar.
pub(crate) enum PathBarEvent {
    /// A folder was clicked or typed.
    Chosen(AbsPath),
    /// Files were dropped on a folder.
    FilesDropped {
        /// What was dropped.
        files: FileDrop,
        /// The folder that takes them.
        into: AbsPath,
    },
    /// Editing ended without a choice.
    Closed,
}

impl EventEmitter<PathBarEvent> for PathBar {}

/// One folder on the way to the current one.
struct Crumb {
    label: SharedString,
    folder: AbsPath,
}

impl PathBar {
    pub(crate) fn new(folder: AbsPath, home: Option<AbsPath>) -> Self {
        Self {
            folder,
            home,
            editing: None,
        }
    }

    pub(crate) fn show(&mut self, folder: AbsPath, cx: &mut Context<Self>) {
        self.folder = folder;
        self.editing = None;
        cx.notify();
    }

    /// Turns the steps into a text field.
    pub(crate) fn edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.folder.as_path().display().to_string();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(text));
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        let events = cx.subscribe(&input, |bar, input, event, cx| match event {
            InputEvent::PressEnter { .. } => bar.accept(&input.read(cx).value(), cx),
            InputEvent::Blur => bar.close(cx),
            InputEvent::Change => {
                if let Some(editing) = &mut bar.editing {
                    editing.refused = false;
                }
            }
            InputEvent::Focus => {}
        });
        self.editing = Some(Editing {
            input,
            refused: false,
            _events: events,
        });
        cx.notify();
    }

    fn accept(&mut self, text: &str, cx: &mut Context<Self>) {
        match parse_path_input(text, &self.folder, self.home.as_ref()) {
            Ok(folder) => {
                self.editing = None;
                cx.emit(PathBarEvent::Chosen(folder));
            }
            Err(_) => {
                if let Some(editing) = &mut self.editing {
                    editing.refused = true;
                }
            }
        }
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        if self.editing.take().is_some() {
            cx.emit(PathBarEvent::Closed);
            cx.notify();
        }
    }

    /// The steps from the root, or from the home folder if inside it.
    fn crumbs(&self) -> Vec<Crumb> {
        let mut crumbs = Vec::new();
        let mut next = Some(self.folder.clone());
        while let Some(folder) = next {
            if self.home.as_ref() == Some(&folder) {
                let label = "Home".into();
                crumbs.push(Crumb { label, folder });
                break;
            }
            next = folder.parent();
            let label = match folder.name() {
                Some(name) => name.display().to_string().into(),
                None => folder.as_path().display().to_string().into(),
            };
            crumbs.push(Crumb { label, folder });
        }
        crumbs.reverse();
        crumbs
    }
}

impl Render for PathBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        if let Some(editing) = &self.editing {
            return Input::new(&editing.input)
                .small()
                .aria_label("Path")
                .when(editing.refused, |input| {
                    input.border_color(palette.danger.hsla())
                })
                .into_any_element();
        }
        let crumbs = self.crumbs();
        let last = crumbs.len() - 1;
        let left_out = crumbs.len().saturating_sub(MOST_STEPS);
        let steps = crumbs.into_iter().enumerate().filter(|(index, _)| {
            // The first, then those at the end.
            *index == 0 || *index > left_out
        });
        let steps: Vec<_> = steps
            .map(|(index, crumb)| {
                let (hover, text) = (palette.hover.hsla(), palette.text.hsla());
                let folder = crumb.folder;
                let (target, into, this) = (folder.clone(), folder.clone(), cx.weak_entity());
                let gap = left_out > 0 && index == left_out + 1;
                let step = div()
                    .id(("step", index))
                    .role(Role::Link)
                    .aria_label(crumb.label.clone())
                    .test_support()
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(radius::CONTROL)
                    .min_w_0()
                    .truncate()
                    .cursor_pointer()
                    .hover(|step| step.bg(hover).text_color(text))
                    .when(index == last, |step| step.text_color(text))
                    .take_files(
                        move |held, wish| held.fits(&target, wish),
                        move |files, _, cx| {
                            let into = into.clone();
                            let event = PathBarEvent::FilesDropped { files, into };
                            // Fails only while the tab closes.
                            let _ = this.update(cx, |_, cx| cx.emit(event));
                        },
                    )
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.stop_propagation();
                        cx.emit(PathBarEvent::Chosen(folder.clone()));
                    }))
                    .child(crumb.label);
                let arrow = || Icon::new(IconName::ChevronRight).with_size(px(12.0));
                div()
                    .flex()
                    .items_center()
                    .min_w_0()
                    .when(index > 0, |part| part.child(arrow()))
                    .when(gap, |part| part.child("…").child(arrow()))
                    .child(step)
            })
            .collect();
        div()
            .id("path")
            .h(px(28.0))
            .px(space::TIGHT)
            .flex()
            .items_center()
            .overflow_hidden()
            .rounded(radius::CONTROL)
            .bg(palette.raised.hsla())
            .text_sm()
            .text_color(palette.muted.hsla())
            // The free space beside the steps, as in a web browser.
            .on_click(cx.listener(|bar, _, window, cx| bar.edit(window, cx)))
            .children(steps)
            .into_any_element()
    }
}
