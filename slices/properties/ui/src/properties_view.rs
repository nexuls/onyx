//! [`PropertiesView`]: reads what is known of files, and holds what the user changes.

use std::sync::Arc;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, ScrollHandle, SharedString,
    Subscription, Task, Window,
};
use onyx_core::{AbsPath, AccessEdit, EntryKind, LinkTarget, NonEmpty, Permissions};
use onyx_properties::{AppService, Draft, Facts};

use self::checksums::Checksums;
use self::details::ContentDetails;
use self::fields::{Numbers, Target};
use self::folder_size::FolderSize;

mod buttons;
mod checksums;
mod details;
mod fields;
mod folder_size;
mod general;
mod grid;
mod line;
mod permissions;
mod render;
mod tabs;
#[cfg(test)]
mod tests;

/// What the user wants. The app does it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PropertiesEvent {
    /// Change who may use these files. The dialog closes.
    AccessWanted {
        /// The files.
        items: NonEmpty<AbsPath>,
        /// The change.
        edit: AccessEdit,
    },
    /// Choose another usual app for files like these.
    AppWanted(NonEmpty<AbsPath>),
    /// The user is done.
    Closed,
}

/// The parts of the dialog.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    /// Kind, size, dates and place.
    #[default]
    General,
    /// Who may use the files.
    Permissions,
    /// Whether the content is what it should be.
    Checksums,
    /// What a file says about its content.
    Details,
}

/// What there is to show.
enum State {
    /// The drive has not answered yet.
    Asked,
    There(Box<Facts>),
    /// The reason in words.
    Unknown(SharedString),
}

/// The dialog, as long as it is open.
pub struct PropertiesView {
    items: NonEmpty<AbsPath>,
    apps: Arc<dyn AppService>,
    state: State,
    page: Page,
    draft: Draft,
    numbers: Numbers,
    size: Option<Entity<FolderSize>>,
    checksums: Option<Entity<Checksums>>,
    details: Option<Entity<ContentDetails>>,
    scroll: ScrollHandle,
    /// All of the dialog, which keeps the keys from what lies behind it.
    focus: FocusHandle,
    #[allow(dead_code, reason = "kept because dropping it ends the task")]
    reading: Task<()>,
    _typing: Vec<Subscription>,
}

impl EventEmitter<PropertiesEvent> for PropertiesView {}

impl Focusable for PropertiesView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl PropertiesView {
    /// Begins to read about these files.
    #[must_use]
    pub fn new(
        items: NonEmpty<AbsPath>,
        page: Page,
        apps: Arc<dyn AppService>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let numbers = Numbers::new(window, cx);
        let typing = Target::ALL.map(|target| {
            let field = numbers.field(target);
            cx.subscribe(field, move |view, field, event, cx| match event {
                InputEvent::Change => view.type_number(target, &field, cx),
                InputEvent::PressEnter { .. } => view.finish(cx),
                InputEvent::Focus | InputEvent::Blur => {}
            })
        });
        Self {
            reading: Self::read(items.clone(), apps.clone(), window, cx),
            items,
            apps,
            state: State::Asked,
            page,
            draft: Draft::default(),
            numbers,
            size: None,
            checksums: None,
            details: None,
            scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
            _typing: typing.into(),
        }
    }

    /// A thread of its own does it, because a drive that is gone may never answer.
    fn read(
        items: NonEmpty<AbsPath>,
        apps: Arc<dyn AppService>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        let (sender, answer) = async_channel::bounded(1);
        let thread = std::thread::Builder::new().name("properties".into());
        let reading = thread.spawn(move || {
            // Nobody listens any more if the dialog was closed.
            let _ = sender.send_blocking(Facts::read(&items, &*apps));
        });
        if let Err(error) = reading {
            log::warn!("nobody reads properties: {error}");
        }
        cx.spawn_in(window, async move |view, cx| {
            let state = match answer.recv().await {
                Ok(Ok(facts)) => State::There(Box::new(facts)),
                Ok(Err(error)) => State::Unknown(format!("Nothing can be shown: {error}.").into()),
                Err(_) => State::Unknown("Nothing can be shown.".into()),
            };
            // Fails when the dialog was closed.
            let _ = view.update_in(cx, |view, window, cx| view.show(state, window, cx));
        })
    }

    fn show(&mut self, state: State, window: &mut Window, cx: &mut Context<Self>) {
        self.state = state;
        if let State::There(facts) = &self.state {
            self.draft = Draft::new(facts);
            if facts.kinds().folders > 0 && self.size.is_none() {
                let items = facts.paths();
                self.size = Some(cx.new(|cx| FolderSize::new(items, cx)));
            }
        }
        self.numbers.show(&self.draft, window, cx);
        self.turn_to(self.page, window, cx);
    }

    /// Gives the keys to the dialog.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    /// Reads everything again, because files were changed. What the user has set up and
    /// not applied stays, and then nothing is read.
    pub fn refresh(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.draft.edit().is_none() {
            let (items, apps) = (self.items.clone(), self.apps.clone());
            self.reading = Self::read(items, apps, window, cx);
        }
    }

    /// What it is about.
    #[must_use]
    pub const fn items(&self) -> &NonEmpty<AbsPath> {
        &self.items
    }

    /// Whether the drive has answered, and the file as well if its page is open.
    #[must_use]
    pub fn is_ready(&self, cx: &App) -> bool {
        let details = self.details.as_ref();
        !matches!(self.state, State::Asked)
            && details.is_none_or(|details| details.read(cx).is_done())
    }

    fn facts(&self) -> Option<&Facts> {
        match &self.state {
            State::There(facts) => Some(facts),
            State::Asked | State::Unknown(_) => None,
        }
    }

    /// The only file, if it has content that could be compared.
    fn file(&self) -> Option<&AbsPath> {
        let item = self.facts()?.single()?;
        let has_content = matches!(
            item.entry.kind,
            EntryKind::File { .. } | EntryKind::Link(LinkTarget::File { .. })
        );
        has_content.then_some(&item.path)
    }

    fn turn_to(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.page = page;
        // Reading a large file takes long, so it waits until somebody wants to know.
        if page == Page::Checksums && self.checksums.is_none() {
            let file = self.file().cloned();
            self.checksums = file.map(|file| cx.new(|cx| Checksums::new(file, window, cx)));
        }
        if page == Page::Details && self.details.is_none() {
            let content = self.facts().and_then(Facts::content);
            let file = self.file().cloned();
            self.details = file
                .zip(content)
                .map(|(file, content)| cx.new(|cx| ContentDetails::new(file, content, cx)));
        }
        cx.notify();
    }

    /// Changes what is set up. The fields follow.
    fn edit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Draft),
    ) {
        change(&mut self.draft);
        self.numbers.show(&self.draft, window, cx);
        cx.notify();
    }

    fn type_number(&mut self, target: Target, field: &Entity<InputState>, cx: &mut Context<Self>) {
        let text = field.read(cx).value();
        if let Some(grid) = target.grid(&mut self.draft) {
            // Somebody may still be typing. The switches show what is meant so far.
            let _ = grid.write_octal(&text);
        }
        cx.notify();
    }

    /// Whether a number is not whole yet, so that nobody knows what it means.
    fn is_typing(&self, cx: &App) -> bool {
        Target::ALL.into_iter().any(|target| {
            let text = self.numbers.field(target).read(cx).value();
            let is_shown = target.of(&self.draft).is_some();
            is_shown && !text.is_empty() && Permissions::parse_octal(&text).is_err()
        })
    }

    /// Hands over what was changed, and leaves. The app shows how the change goes.
    fn finish(&mut self, cx: &mut Context<Self>) {
        if self.is_typing(cx) {
            return;
        }
        let items = self.facts().and_then(Facts::changeable);
        if let (Some(edit), Some(items)) = (self.draft.edit(), items) {
            cx.emit(PropertiesEvent::AccessWanted { items, edit });
        }
        cx.emit(PropertiesEvent::Closed);
    }
}
